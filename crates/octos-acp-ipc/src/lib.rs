//! 进程内 ACP 传输助手（S2 验证用；合并 workspace 后统一到 ACP 5.4）。
//!
//! * `serve_echo`：最小 ACP agent（initialize / session-new / prompt → 回 "pong"），接受任意
//!   `ConnectTo<Agent>` 传输；
//! * `serve_echo_bytes`：字节流版本（跨进程/跨 crate 版本时唯一共享的是字节流）；
//! * `roundtrip_echo`：客户端侧往返（测试与宿主可复用）。
//!
//! 说明：本 crate 最初用于验证 octos 侧 ACP 1.2 传输；合并 workspace 后 zed 侧为 ACP 5.4，
//! 二者 schema 精确 pin 冲突，因此这里统一升级到 5.4（仅作为传输层验证，不参与产品路径）。

use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    AgentCapabilities, ContentBlock, ContentChunk, InitializeRequest, InitializeResponse,
    NewSessionRequest, NewSessionResponse, PromptRequest, PromptResponse, SessionId,
    SessionNotification, SessionUpdate, StopReason, TextContent,
};
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::{Agent, Client, Error};

/// 启动最小 echo agent（服务端），消费给定传输端点，直到对端关闭。
pub async fn serve_echo(
    transport: impl agent_client_protocol::ConnectTo<Agent> + 'static,
) -> Result<(), Error> {
    Agent
        .v1()
        .name("octos-echo")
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
            async move |_request: NewSessionRequest, responder, _cx| {
                responder.respond(NewSessionResponse::new(SessionId::new("echo-session")))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: PromptRequest, responder, cx: ConnectionTo<Client>| {
                let update = SessionUpdate::AgentMessageChunk(ContentChunk::new(
                    ContentBlock::Text(TextContent::new("pong")),
                ));
                cx.send_notification(SessionNotification::new(request.session_id.clone(), update))?;
                responder.respond(PromptResponse::new(StopReason::EndTurn))?;
                Ok(())
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_to(transport)
        .await
}

/// 以字节流（tokio AsyncRead/AsyncWrite 对）启动 echo agent。
pub async fn serve_echo_bytes<W, R>(outgoing: W, incoming: R) -> Result<(), Error>
where
    W: tokio::io::AsyncWrite + Send + 'static,
    R: tokio::io::AsyncRead + Send + 'static,
{
    use tokio_util::compat::{TokioAsyncReadCompatExt as _, TokioAsyncWriteCompatExt as _};
    serve_echo(agent_client_protocol::ByteStreams::new(
        outgoing.compat_write(),
        incoming.compat(),
    ))
    .await
}

/// 客户端侧：连到给定传输，跑 initialize → session/new → prompt，返回收到的文本。
pub async fn roundtrip_echo(
    transport: impl agent_client_protocol::ConnectTo<Client> + 'static,
) -> Result<String, Error> {
    let received = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let sink = received.clone();

    Client
        .v1()
        .name("octos-ipc-test-client")
        .on_receive_notification(
            async move |notification: SessionNotification, _cx| {
                if let SessionUpdate::AgentMessageChunk(chunk) = notification.update {
                    if let ContentBlock::Text(text) = chunk.content {
                        sink.lock().expect("lock").push_str(&text.text);
                    }
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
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
                    vec![ContentBlock::Text(TextContent::new("ping"))],
                ))
                .block_task()
                .await?;
            Ok(())
        })
        .await?;

    let text = received.lock().expect("lock").clone();
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol::Channel;

    /// 两端都在本进程内，经 `Channel::duplex()` 完成一次完整往返。
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn should_roundtrip_over_in_process_channel() {
        let (client_end, agent_end) = Channel::duplex();
        let server = tokio::spawn(async move { serve_echo(agent_end).await });
        let text = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            roundtrip_echo(client_end),
        )
        .await
        .expect("roundtrip should finish within 10s")
        .expect("client roundtrip should succeed");
        assert_eq!(text, "pong", "agent message chunk should arrive");
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), server).await;
    }

    /// 字节流传输（跨 crate 版本时唯一共享的东西）也能跑通。
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn should_roundtrip_over_byte_streams() {
        use tokio_util::compat::{TokioAsyncReadCompatExt as _, TokioAsyncWriteCompatExt as _};
        let (host_side, agent_side) = tokio::io::duplex(64 * 1024);
        let (agent_read, agent_write) = tokio::io::split(agent_side);
        let (host_read, host_write) = tokio::io::split(host_side);

        let server = tokio::spawn(async move { serve_echo_bytes(agent_write, agent_read).await });
        let text = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            roundtrip_echo(agent_client_protocol::ByteStreams::new(
                host_write.compat_write(),
                host_read.compat(),
            )),
        )
        .await
        .expect("roundtrip should finish within 10s")
        .expect("client roundtrip should succeed");
        assert_eq!(text, "pong", "agent message chunk should arrive over bytes");
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), server).await;
    }
}
