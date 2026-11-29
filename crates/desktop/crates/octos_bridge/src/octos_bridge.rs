//! ewfuse × octos 桥接层（P2 / P2.5）。
//!
//! ## 架构
//!
//! ```text
//! ewfuse(zed)  ──ACP 5.4 client──▶  本模块内置 ACP 服务端（5.4）
//!                                        │ prompt → octos_agent::Agent::run_task
//!                                        │ ProgressEvent → SessionUpdate
//!                                        ▼
//!                                   octos 运行时线程（8 MiB 栈 + tokio runtime）
//! ```
//!
//! 为什么自带 ACP 服务端：octos 的 ACP crate 是 1.2.0，它精确 pin
//! `agent-client-protocol-schema = "=1.4.0"`，与 zed 的 5.4.0（schema 1.19）**不能共存**
//! （cargo 无解），详见 `patches/0026`。因此桥接层只在 port 侧（5.4）实现服务端，
//! 直接调用 octos 的原生 Agent API。

pub mod activity;
pub mod agent_session;
pub mod provider;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    AgentCapabilities, CancelNotification, Content, ContentBlock, ContentChunk, InitializeRequest,
    InitializeResponse, NewSessionRequest, NewSessionResponse, PromptRequest, PromptResponse,
    SessionConfigId, SessionConfigKind, SessionConfigOption, SessionConfigOptionValue,
    SessionConfigSelect, SessionConfigSelectOption, SessionConfigSelectOptions,
    SessionConfigValueId, SessionId, SessionNotification, SessionUpdate,
    SetSessionConfigOptionRequest, SetSessionConfigOptionResponse, StopReason, TextContent,
    ToolCall, ToolCallContent, ToolCallId, ToolCallStatus, ToolCallUpdate, ToolCallUpdateFields,
    ToolKind,
};
use agent_client_protocol::{Agent, Client};
use octos_agent::progress::ProgressEvent;
use octos_llm::LlmProvider;
use tokio::io::{DuplexStream, ReadHalf, WriteHalf};
use tokio_util::compat::{Compat, TokioAsyncReadCompatExt as _, TokioAsyncWriteCompatExt as _};

use crate::provider::ProviderSpec;

/// 宿主侧（zed 的 ACP 5.x 客户端）传输类型。
pub type HostTransport = agent_client_protocol::ByteStreams<
    Compat<WriteHalf<DuplexStream>>,
    Compat<ReadHalf<DuplexStream>>,
>;

/// octos 侧桥：持有运行时线程；drop 时等待退出。
pub struct OctosBridge {
    thread: Option<JoinHandle<()>>,
}

impl OctosBridge {
    pub fn join(&mut self, timeout: std::time::Duration) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        let deadline = std::time::Instant::now() + timeout;
        while !thread.is_finished() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if thread.is_finished() {
            let _ = thread.join();
        }
    }
}

/// 进程级桥注册表：按 agent_id 保留最近一次桥（重复连接会回收旧桥）。
///
/// `AcpConnection` 不持有额外数据，桥线程必须自己活到进程结束或下一次重连；
/// 用注册表而不是 `mem::forget`，避免每次重连泄漏一个线程 + runtime。
static BRIDGES: std::sync::Mutex<Option<std::collections::HashMap<String, OctosBridge>>> =
    std::sync::Mutex::new(None);

/// 把桥交给进程级注册表（同 agent_id 的旧桥会被 drop 并回收线程）。
pub fn keep_alive(agent_id: impl Into<String>, bridge: OctosBridge) {
    let mut guard = BRIDGES.lock().expect("bridge registry");
    let bridges = guard.get_or_insert_with(std::collections::HashMap::new);
    bridges.insert(agent_id.into(), bridge);
}

impl Drop for OctosBridge {
    fn drop(&mut self) {
        self.join(std::time::Duration::from_millis(500));
    }
}

/// Bridge 的默认工具集：只读文件检查工具。
///
/// 说明（DSML 事故）：octos 的系统提示词会无条件宣传 `read_file` / `list_dir` /
/// `grep` / `glob` / `view_image`，但此前 bridge 注册的是空 registry，导致请求里
/// 没有 `tools` 数组；DeepSeek V4 于是把原生 DSML 工具调用标记当正文输出。
/// 这里注册只读工具（写/执行类工具仍被 provider policy 挡在 specs 之外），
/// 让模型有真实的 tools 数组可用，同时不放开写盘和 shell。
fn read_only_tools(cwd: &std::path::Path) -> octos_agent::tools::ToolRegistry {
    use octos_agent::tools::{ToolPolicy, ToolRegistry};

    let mut registry = ToolRegistry::with_builtins(cwd);
    registry.set_provider_policy(ToolPolicy {
        allow: vec![
            "read_file".to_string(),
            "list_dir".to_string(),
            "glob".to_string(),
            "grep".to_string(),
            "view_image".to_string(),
        ],
        ..ToolPolicy::default()
    });
    registry
}

/// 启动桥：按 K2 规格构造 provider，octos 线程里跑 ACP 服务端。
pub fn start_bridge(spec: ProviderSpec) -> std::io::Result<(HostTransport, OctosBridge)> {
    let provider = provider::build_provider(&spec);
    let spec_for_serve = spec.clone();
    start_bridge_with_provider_and_tools(
        provider,
        spec.model.clone(),
        spec.available_models.clone(),
        Arc::new(read_only_tools),
        Some(spec_for_serve),
    )
}

/// 用现成的 provider 启动桥（测试/自定义 provider 用）。
pub fn start_bridge_with_provider(
    provider: Arc<dyn LlmProvider>,
    current_model: String,
    available_models: Vec<String>,
) -> std::io::Result<(HostTransport, OctosBridge)> {
    start_bridge_with_provider_and_tools(
        provider,
        current_model,
        available_models,
        Arc::new(read_only_tools),
        None,
    )
}

/// 同上，但允许注入工具注册表工厂（测试工具卡片用）。
pub fn start_bridge_with_provider_and_tools(
    provider: Arc<dyn LlmProvider>,
    current_model: String,
    available_models: Vec<String>,
    tools_factory: Arc<dyn Fn(&std::path::Path) -> octos_agent::tools::ToolRegistry + Send + Sync>,
    spec: Option<ProviderSpec>,
) -> std::io::Result<(HostTransport, OctosBridge)> {
    let (host_side, agent_side) = tokio::io::duplex(256 * 1024);
    let (agent_read, agent_write) = tokio::io::split(agent_side);
    let (host_read, host_write) = tokio::io::split(host_side);

    let thread = std::thread::Builder::new()
        .name("octos-acp".to_string())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
                .thread_stack_size(8 * 1024 * 1024)
                .enable_all()
                .build()
            else {
                log::error!("octos bridge: failed to build tokio runtime");
                return;
            };
            runtime.block_on(async move {
                let transport = agent_client_protocol::ByteStreams::new(
                    agent_write.compat_write(),
                    agent_read.compat(),
                );
                if let Err(error) = serve(
                    transport,
                    provider,
                    current_model,
                    available_models,
                    tools_factory,
                    spec,
                )
                .await
                {
                    log::debug!("octos bridge: agent loop ended: {error}");
                }
            });
        })?;

    let transport =
        agent_client_protocol::ByteStreams::new(host_write.compat_write(), host_read.compat());
    Ok((
        transport,
        OctosBridge {
            thread: Some(thread),
        },
    ))
}

/// ACP 服务端：会话表 + prompt→Agent 的事件桥。
pub async fn serve(
    transport: impl agent_client_protocol::ConnectTo<Agent> + 'static,
    provider: Arc<dyn LlmProvider>,
    current_model: String,
    available_models: Vec<String>,
    tools_factory: Arc<dyn Fn(&std::path::Path) -> octos_agent::tools::ToolRegistry + Send + Sync>,
    spec: Option<ProviderSpec>,
) -> Result<(), agent_client_protocol::Error> {
    let sessions: Arc<Mutex<HashMap<String, PathBuf>>> = Arc::new(Mutex::new(HashMap::new()));
    let new_session_map = sessions.clone();
    let prompt_map = sessions.clone();
    let running: Arc<Mutex<HashMap<String, tokio::task::AbortHandle>>> =
        Arc::new(Mutex::new(HashMap::new()));
    let running_cancel = running.clone();
    // 每个会话可单独切模型（session/set_config_option）。
    let session_providers: Arc<Mutex<HashMap<String, Arc<dyn LlmProvider>>>> =
        Arc::new(Mutex::new(HashMap::new()));
    let session_providers_prompt = session_providers.clone();
    let spec_for_config = spec.clone();
    let new_session_models = available_models.clone();
    let new_session_current = current_model.clone();

    Agent
        .v1()
        .name("octos")
        .on_receive_request(
            async move |request: InitializeRequest, responder, _cx| {
                responder.respond(
                    InitializeResponse::new(request.protocol_version)
                        .agent_capabilities(AgentCapabilities::new()),
                )
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: NewSessionRequest, responder, _cx| {
                let id = format!("octos-{}", uuid_like());
                let cwd = request.cwd.clone();
                new_session_map
                    .lock()
                    .expect("sessions")
                    .insert(id.clone(), cwd);
                let response = NewSessionResponse::new(SessionId::new(id));
                // 模型清单：让面板里能切模型（K2 的 available_models）
                let available_models = new_session_models.clone();
                let current_model = new_session_current.clone();
                let response = if available_models.is_empty() {
                    response
                } else {
                    let current = if current_model.is_empty() {
                        available_models[0].clone()
                    } else {
                        current_model.clone()
                    };
                    let options = available_models
                        .iter()
                        .map(|model| {
                            SessionConfigSelectOption::new(
                                SessionConfigValueId::new(model.clone()),
                                model.clone(),
                            )
                        })
                        .collect::<Vec<_>>();
                    response.config_options(vec![SessionConfigOption::new(
                        SessionConfigId::new("model"),
                        "Model",
                        SessionConfigKind::Select(SessionConfigSelect::new(
                            SessionConfigValueId::new(current),
                            SessionConfigSelectOptions::Ungrouped(options),
                        )),
                    )])
                };
                responder.respond(response)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: PromptRequest, responder, cx: ConnectionTo<Client>| {
                let session_id = request.session_id.0.to_string();
                let cwd = prompt_map
                    .lock()
                    .expect("sessions")
                    .get(&session_id)
                    .cloned()
                    .unwrap_or_else(std::env::temp_dir);

                let prompt = request
                    .prompt
                    .iter()
                    .filter_map(|block| match block {
                        ContentBlock::Text(text) => Some(text.text.clone()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("
");

                let tools = tools_factory(cwd.as_path());
                let session_provider = session_providers_prompt
                    .lock()
                    .expect("session providers")
                    .get(&session_id)
                    .cloned()
                    .unwrap_or_else(|| provider.clone());
                activity::record(activity::AgentActivityKind::TurnStarted);
                let mut run =
                    agent_session::spawn_run_with_tools(session_provider, prompt, cwd, tools);
                let octos_abort = run.task.abort_handle();
                let session_key = session_id.clone();
                let session_id = request.session_id.clone();
                let cx_task = cx.clone();
                let running_map = running.clone();

                let handle = tokio::spawn(async move {
                    let mut saw_stream = false;
                    let mut response_text = String::new();
                    let cancelled = loop {
                        tokio::select! {
                            event = run.events.recv() => {
                                match event {
                                    Some(ProgressEvent::StreamChunk { text, .. }) => {
                                        saw_stream = true;
                                        send_text(&cx_task, &session_id, text)?;
                                    }
                                    Some(ProgressEvent::ReasoningChunk { text, .. }) => {
                                        send_thought(&cx_task, &session_id, text)?;
                                    }
                                    Some(ProgressEvent::Response { content, .. }) => {
                                        response_text = content;
                                    }
                                    Some(ProgressEvent::ToolStarted { name, tool_id, arguments }) => {
                                        activity::record(activity::AgentActivityKind::ToolStarted {
                                            name: name.clone(),
                                        });
                                        cx_task.send_notification(SessionNotification::new(
                                            session_id.clone(),
                                            SessionUpdate::ToolCall(
                                                ToolCall::new(ToolCallId::new(tool_id), name)
                                                    .kind(ToolKind::Execute)
                                                    .status(ToolCallStatus::InProgress)
                                                    .raw_input(arguments),
                                            ),
                                        ))?;
                                    }
                                    Some(ProgressEvent::ToolProgress { tool_id, message, .. }) => {
                                        cx_task.send_notification(SessionNotification::new(
                                            session_id.clone(),
                                            SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
                                                ToolCallId::new(tool_id),
                                                ToolCallUpdateFields::new()
                                                    .status(ToolCallStatus::InProgress)
                                                    .content(vec![ToolCallContent::Content(Content::new(
                                                        ContentBlock::Text(TextContent::new(message)),
                                                    ))]),
                                            )),
                                        ))?;
                                    }
                                    Some(ProgressEvent::ToolCompleted {
                                        tool_id,
                                        success,
                                        output_preview,
                                        ..
                                    }) => {
                                        activity::record(activity::AgentActivityKind::ToolCompleted {
                                            name: tool_id.clone(),
                                            success,
                                        });
                                        cx_task.send_notification(SessionNotification::new(
                                            session_id.clone(),
                                            SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
                                                ToolCallId::new(tool_id),
                                                ToolCallUpdateFields::new()
                                                    .status(if success {
                                                        ToolCallStatus::Completed
                                                    } else {
                                                        ToolCallStatus::Failed
                                                    })
                                                    .content(vec![ToolCallContent::Content(Content::new(
                                                        ContentBlock::Text(TextContent::new(output_preview)),
                                                    ))]),
                                            )),
                                        ))?;
                                    }
                                    Some(_) => {}
                                    None => {}
                                }
                            }
                            result = &mut run.task => {
                                break match result {
                                    Ok(Ok(task_result)) => {
                                        if !saw_stream && !task_result.output.is_empty() {
                                            send_text(&cx_task, &session_id, task_result.output.clone())?;
                                        } else if !saw_stream && !response_text.is_empty() {
                                            send_text(&cx_task, &session_id, response_text.clone())?;
                                        }
                                        false
                                    }
                                    Ok(Err(message)) => {
                                        log::warn!("octos agent run failed: {message}");
                                        activity::record(activity::AgentActivityKind::Error {
                                            message: message.clone(),
                                        });
                                        let _ = send_text(
                                            &cx_task,
                                            &session_id,
                                            format!("⚠ octos 运行失败：{message}"),
                                        );
                                        false
                                    }
                                    Err(join_error) => {
                                        let cancelled = join_error.is_cancelled();
                                        log::debug!("octos agent task ended: cancelled={cancelled}");
                                        cancelled
                                    }
                                };
                            }
                        }
                    };

                    // 响应延迟到这里再发：让 dispatch 循环先腾出来处理 `session/cancel`。
                    activity::record(activity::AgentActivityKind::TurnFinished { cancelled });
                    let _ = responder.respond(PromptResponse::new(if cancelled {
                        StopReason::Cancelled
                    } else {
                        StopReason::EndTurn
                    }));
                    Ok::<(), agent_client_protocol::Error>(())
                });

                running_map
                    .lock()
                    .expect("running")
                    .insert(session_key.clone(), octos_abort);
                // 后台清理运行表（不阻塞 handler 返回，dispatch 循环立即可处理取消通知）。
                let cleanup_map = running_map.clone();
                let cleanup_key = session_key.clone();
                tokio::spawn(async move {
                    let _ = handle.await;
                    cleanup_map.lock().expect("running").remove(&cleanup_key);
                });
                // handler 立刻返回：prompt 响应由后台任务在 turn 结束时发送。
                return Ok(());
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: SetSessionConfigOptionRequest, responder, _cx| {
                let session_key = request.session_id.0.to_string();
                let mut response_options = Vec::new();
                if request.config_id.0.as_ref() == "model" {
                    if let SessionConfigOptionValue::ValueId { value } = request.value {
                        let model = value.0.to_string();
                        if let Some(spec) = spec_for_config.clone() {
                            let mut next = spec;
                            next.model = model.clone();
                            next.available_models = vec![model.clone()];
                            let provider = provider::build_provider(&next);
                            session_providers
                                .lock()
                                .expect("session providers")
                                .insert(session_key.clone(), provider);
                            response_options = vec![SessionConfigOption::new(
                                SessionConfigId::new("model"),
                                "Model",
                                SessionConfigKind::Select(SessionConfigSelect::new(
                                    SessionConfigValueId::new(model),
                                    SessionConfigSelectOptions::Ungrouped(Vec::new()),
                                )),
                            )];
                        }
                    }
                }
                responder.respond(SetSessionConfigOptionResponse::new(response_options))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_notification(
            async move |notification: CancelNotification, _cx| {
                if let Some(octos) = running_cancel
                    .lock()
                    .expect("running")
                    .remove(&notification.session_id.0.to_string())
                {
                    octos.abort();
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .connect_to(transport)
        .await
}

fn send_text(
    cx: &ConnectionTo<Client>,
    session_id: &SessionId,
    text: String,
) -> Result<(), agent_client_protocol::Error> {
    cx.send_notification(SessionNotification::new(
        session_id.clone(),
        SessionUpdate::AgentMessageChunk(ContentChunk::new(ContentBlock::Text(TextContent::new(
            text,
        )))),
    ))
}

fn send_thought(
    cx: &ConnectionTo<Client>,
    session_id: &SessionId,
    text: String,
) -> Result<(), agent_client_protocol::Error> {
    cx.send_notification(SessionNotification::new(
        session_id.clone(),
        SessionUpdate::AgentThoughtChunk(ContentChunk::new(ContentBlock::Text(TextContent::new(
            text,
        )))),
    ))
}

fn uuid_like() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    format!("{nanos:x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol::{on_receive_notification, schema::ProtocolVersion};
    use std::sync::{Arc, Mutex};

    /// 错误可见化：octos 运行失败时应以消息形式出现在会话里（而不是空回复）。
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn should_surface_agent_errors_to_client() {
        use provider::FailingStubProvider;

        let provider = Arc::new(FailingStubProvider);
        let (transport, bridge) =
            start_bridge_with_provider(provider, "failing-stub".to_string(), Vec::new())
                .expect("bridge should start");
        let texts: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = texts.clone();

        let result = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            Client
                .v1()
                .name("ewfuse-error-test")
                .on_receive_notification(
                    async move |notification: SessionNotification, _cx| {
                        if let SessionUpdate::AgentMessageChunk(chunk) = notification.update {
                            if let ContentBlock::Text(text) = chunk.content {
                                sink.lock().expect("lock").push(text.text);
                            }
                        }
                        Ok(())
                    },
                    on_receive_notification!(),
                )
                .connect_with(transport, |connection: ConnectionTo<Agent>| async move {
                    let _initialize = connection
                        .send_request(InitializeRequest::new(ProtocolVersion::V1))
                        .block_task()
                        .await?;
                    let session = connection
                        .send_request(NewSessionRequest::new(std::env::temp_dir()))
                        .block_task()
                        .await?;
                    let _prompt = connection
                        .send_request(PromptRequest::new(
                            session.session_id.clone(),
                            vec![ContentBlock::Text(TextContent::new("hello"))],
                        ))
                        .block_task()
                        .await?;
                    Ok(())
                }),
        )
        .await
        .expect("error test should finish within 20s");

        result.expect("client should complete");
        let texts = texts.lock().expect("lock").clone();
        assert!(
            texts.iter().any(|text| text.contains("octos 运行失败")),
            "error should be surfaced to the client, got {texts:?}"
        );
        drop(bridge);
    }

    #[test]
    fn should_expose_only_read_only_tools() {
        let registry = read_only_tools(&std::env::temp_dir());
        let names: Vec<String> = registry.specs().iter().map(|s| s.name.clone()).collect();
        for expected in ["read_file", "list_dir", "glob", "grep"] {
            assert!(
                names.iter().any(|name| name == expected),
                "expected {expected} in {names:?}"
            );
        }
        assert!(
            !names.iter().any(|name| matches!(
                name.as_str(),
                "shell" | "exec_command" | "bash" | "write_file"
            )),
            "write/exec tools must not be exposed: {names:?}"
        );
    }

    /// 工具卡片：octos 的工具调用应转成 ACP `ToolCall` + `ToolCallUpdate(Completed)`。
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn should_emit_tool_cards_for_octos_tools() {
        use agent_client_protocol::v1::schema::ToolCallStatus;
        use provider::ToolCallingStubProvider;

        let provider = Arc::new(ToolCallingStubProvider::new());
        let (transport, bridge) = start_bridge_with_provider_and_tools(
            provider,
            "tool-stub".to_string(),
            Vec::new(),
            Arc::new(|_cwd| {
                let mut registry = octos_agent::tools::ToolRegistry::new();
                registry.register(agent_session::EchoTool);
                registry
            }),
            None,
        )
        .expect("bridge should start");

        let tool_calls: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let statuses: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let calls_sink = tool_calls.clone();
        let statuses_sink = statuses.clone();

        let result = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            Client
                .v1()
                .name("ewfuse-tool-card-test")
                .on_receive_notification(
                    async move |notification: SessionNotification, _cx| {
                        match notification.update {
                            SessionUpdate::ToolCall(call) => {
                                calls_sink
                                    .lock()
                                    .expect("lock")
                                    .push(call.tool_call_id.0.to_string());
                            }
                            SessionUpdate::ToolCallUpdate(update) => {
                                if let Some(status) = update.fields.status {
                                    let _ = ToolCallStatus::InProgress;
                                    statuses_sink
                                        .lock()
                                        .expect("lock")
                                        .push(format!("{status:?}"));
                                }
                            }
                            _ => {}
                        }
                        Ok(())
                    },
                    on_receive_notification!(),
                )
                .connect_with(transport, |connection: ConnectionTo<Agent>| async move {
                    let _initialize = connection
                        .send_request(InitializeRequest::new(ProtocolVersion::V1))
                        .block_task()
                        .await?;
                    let session = connection
                        .send_request(NewSessionRequest::new(std::env::temp_dir()))
                        .block_task()
                        .await?;
                    let _prompt = connection
                        .send_request(PromptRequest::new(
                            session.session_id.clone(),
                            vec![ContentBlock::Text(TextContent::new("use the tool"))],
                        ))
                        .block_task()
                        .await?;
                    Ok(())
                }),
        )
        .await
        .expect("tool card test should finish within 20s");

        result.expect("client should complete");
        let calls = tool_calls.lock().expect("lock").clone();
        let statuses = statuses.lock().expect("lock").clone();
        assert_eq!(calls, vec!["call-1".to_string()], "tool card should arrive");
        assert!(
            statuses.iter().any(|status| status == "Completed"),
            "tool completion update should arrive, got {statuses:?}"
        );
        drop(bridge);
    }

    /// 取消：`CancelNotification` 在 prompt 进行中到达时应中止 octos 任务并回 `Cancelled`。
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn should_cancel_running_prompt() {
        use agent_client_protocol::v1::schema::CancelNotification;
        use provider::StubProvider;

        let provider =
            Arc::new(StubProvider::new("late reply").with_delay(std::time::Duration::from_secs(5)));
        let (transport, bridge) =
            start_bridge_with_provider(provider, "stub".to_string(), Vec::new())
                .expect("bridge should start");
        let started = std::time::Instant::now();

        let result = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            Client.v1().name("ewfuse-cancel-test").connect_with(
                transport,
                |connection: ConnectionTo<Agent>| async move {
                    let _initialize = connection
                        .send_request(InitializeRequest::new(ProtocolVersion::V1))
                        .block_task()
                        .await?;
                    let session = connection
                        .send_request(NewSessionRequest::new(std::env::temp_dir()))
                        .block_task()
                        .await?;
                    let session_id = session.session_id.clone();

                    let prompt = connection
                        .send_request(PromptRequest::new(
                            session_id.clone(),
                            vec![ContentBlock::Text(TextContent::new("slow"))],
                        ))
                        .block_task();
                    let cancel_connection = connection.clone();
                    let canceller = async move {
                        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                        let _ = cancel_connection
                            .send_notification(CancelNotification::new(session_id));
                    };
                    let (response, _) = tokio::join!(prompt, canceller);
                    let response = response?;
                    assert_eq!(response.stop_reason, StopReason::Cancelled);
                    Ok(())
                },
            ),
        )
        .await
        .expect("cancel test should finish within 20s");

        result.expect("client should complete");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(4),
            "cancel should cut the run short, took {:?}",
            started.elapsed()
        );
        drop(bridge);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn should_expose_model_config_options_on_new_session() {
        let mut spec = ProviderSpec::default();
        spec.model = "model-a".to_string();
        spec.available_models = vec!["model-a".to_string(), "model-b".to_string()];
        let (transport, bridge) = start_bridge(spec).expect("bridge should start");
        let captured: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = captured.clone();

        let result = tokio::time::timeout(
            std::time::Duration::from_secs(15),
            Client.v1().name("ewfuse-model-list-test").connect_with(
                transport,
                |connection: ConnectionTo<Agent>| async move {
                    let _initialize = connection
                        .send_request(InitializeRequest::new(ProtocolVersion::V1))
                        .block_task()
                        .await?;
                    let session = connection
                        .send_request(NewSessionRequest::new(std::env::temp_dir()))
                        .block_task()
                        .await?;
                    if let Some(options) = session.config_options {
                        for option in options {
                            if let SessionConfigKind::Select(select) = option.kind {
                                if let SessionConfigSelectOptions::Ungrouped(values) =
                                    select.options
                                {
                                    for value in values {
                                        sink.lock().expect("lock").push(value.name);
                                    }
                                }
                            }
                        }
                    }
                    Ok(())
                },
            ),
        )
        .await
        .expect("new session should finish within 15s");

        result.expect("client should complete");
        let models = captured.lock().expect("lock").clone();
        assert_eq!(models, vec!["model-a".to_string(), "model-b".to_string()]);
        drop(bridge);
    }

    fn stub_spec() -> ProviderSpec {
        ProviderSpec::default()
    }

    /// 端到端（无 UI）：ACP 5.4 客户端 → 桥接层 → octos Agent(StubProvider) → 收到文本。
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn should_run_octos_agent_over_acp() {
        let (transport, bridge) = start_bridge(stub_spec()).expect("bridge should start");
        let received: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
        let sink = received.clone();

        let result = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            Client
                .v1()
                .name("ewfuse-bridge-test")
                .on_receive_notification(
                    async move |notification: SessionNotification, _cx| {
                        if let SessionUpdate::AgentMessageChunk(chunk) = notification.update {
                            if let ContentBlock::Text(text) = chunk.content {
                                sink.lock().expect("lock").push_str(&text.text);
                            }
                        }
                        Ok(())
                    },
                    on_receive_notification!(),
                )
                .connect_with(transport, |connection: ConnectionTo<Agent>| async move {
                    let _initialize = connection
                        .send_request(InitializeRequest::new(ProtocolVersion::V1))
                        .block_task()
                        .await?;
                    let session = connection
                        .send_request(NewSessionRequest::new(std::env::temp_dir()))
                        .block_task()
                        .await?;
                    let _prompt = connection
                        .send_request(PromptRequest::new(
                            session.session_id.clone(),
                            vec![ContentBlock::Text(TextContent::new("hello octos"))],
                        ))
                        .block_task()
                        .await?;
                    Ok(())
                }),
        )
        .await
        .expect("roundtrip should finish within 30s");

        result.expect("ACP client should complete");
        let text = received.lock().expect("lock").clone();
        assert!(
            !text.is_empty(),
            "octos agent output should arrive as agent message chunk"
        );
        drop(bridge);
    }
}
