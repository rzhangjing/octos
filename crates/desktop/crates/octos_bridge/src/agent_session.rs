//! 桥接层的 octos Agent 会话（P2.5 第二部分）。
//!
//! 职责：把一条 ACP `prompt` 变成一次 `octos_agent::Agent::run_task`，并把
//! `ProgressEvent` 通过 channel 交给 ACP 层转成 `SessionUpdate`（流式文本先落地，
//! 工具卡片/用量在后续提交里补）。
//!
//! 说明：
//! * provider 由 `provider::build_provider`（K2）注入；
//! * 记忆库用临时目录打开 `EpisodeStore`，会话结束后随目录清理，
//!   不影响已有的持久化历史。
//! * 工具注册表当前为空（工具启用属于 P3/P4 的权限设计）。

use std::path::PathBuf;
use std::sync::Arc;

use octos_agent::Agent;
use octos_agent::progress::{ProgressEvent, ProgressReporter};
use octos_core::{AgentId, Task, TaskContext, TaskKind};
use octos_llm::LlmProvider;
use octos_memory::EpisodeStore;
use tokio::sync::mpsc;

/// 把 octos 的进度事件转发到 tokio channel，供 ACP 层消费。
pub struct ChannelReporter {
    sender: mpsc::UnboundedSender<ProgressEvent>,
}

impl ProgressReporter for ChannelReporter {
    fn report(&self, event: ProgressEvent) {
        let _ = self.sender.send(event);
    }
}

/// 一次运行的句柄：任务 + 事件流。
pub struct AgentRun {
    pub task: tokio::task::JoinHandle<Result<octos_core::TaskResult, String>>,
    pub events: mpsc::UnboundedReceiver<ProgressEvent>,
}

/// 在 octos 运行时上启动一次 prompt。
pub fn spawn_run(provider: Arc<dyn LlmProvider>, prompt: String, working_dir: PathBuf) -> AgentRun {
    spawn_run_with_tools(
        provider,
        prompt,
        working_dir,
        octos_agent::tools::ToolRegistry::new(),
    )
}

/// 同 `spawn_run`，但允许注入工具注册表（测试 / 后续按设置启用工具）。
pub fn spawn_run_with_tools(
    provider: Arc<dyn LlmProvider>,
    prompt: String,
    working_dir: PathBuf,
    tools: octos_agent::tools::ToolRegistry,
) -> AgentRun {
    let (sender, events) = mpsc::unbounded_channel();
    let task = tokio::spawn(async move {
        let memory_dir = tempfile::tempdir().map_err(|error| format!("episode store: {error}"))?;
        let memory = Arc::new(
            EpisodeStore::open(memory_dir.path())
                .await
                .map_err(|error| format!("episode store: {error}"))?,
        );
        let agent = Agent::new(AgentId("ewfuse".to_string()), provider, tools, memory)
            .with_reporter(Arc::new(ChannelReporter { sender }));

        let mut context = TaskContext::default();
        context.working_dir = working_dir;
        let task = Task::new(
            TaskKind::Code {
                instruction: prompt,
                files: Vec::new(),
            },
            context,
        );
        agent
            .run_task(&task)
            .await
            .map_err(|error| format!("agent run: {error}"))
    });
    AgentRun { task, events }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ProviderSpec, build_provider};

    /// 用 StubProvider 跑一次完整 Agent 循环：验证 octos Agent 在本进程内可运行，
    /// 且 `ProgressEvent` 能通过 channel 送到 ACP 层。
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn should_run_agent_with_stub_provider() {
        let provider = build_provider(&ProviderSpec::default());
        let mut run = spawn_run(provider, "hello".to_string(), std::env::temp_dir());

        let mut saw_event = false;
        loop {
            tokio::select! {
                event = run.events.recv() => {
                    if event.is_some() { saw_event = true; }
                }
                result = &mut run.task => {
                    let result = result.expect("join").expect("agent run should succeed");
                    assert!(result.success, "stub run should succeed: {result:?}");
                    assert!(!result.output.is_empty(), "stub run should produce output");
                    break;
                }
            }
        }
        assert!(saw_event, "at least one ProgressEvent should be reported");
    }
}

/// 测试用玩具工具：把 `text` 原样返回。
pub struct EchoTool;

#[async_trait::async_trait]
impl octos_agent::tools::Tool for EchoTool {
    fn name(&self) -> &str {
        "echo"
    }

    fn description(&self) -> &str {
        "Echo the given text back."
    }

    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": { "text": { "type": "string" } },
            "required": ["text"]
        })
    }

    async fn execute(
        &self,
        args: &serde_json::Value,
    ) -> eyre::Result<octos_agent::tools::ToolResult> {
        let text = args
            .get("text")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        Ok(octos_agent::tools::ToolResult {
            output: text.to_string(),
            success: true,
            ..Default::default()
        })
    }
}
