//! [ewfuse × octos] S1/S2 冒烟：
//!
//! * `run()` —— S1：验证 octos 作为库链入本进程后可用（构造 Task / 工具注册表 / 内存记忆库）。
//! * `acp_roundtrip()` —— S2：验证**进程内 ACP**：`Channel::duplex()` 两端分别以 Agent/Client
//!   角色 `connect_to`，跑通 initialize → session/new → prompt → 收到流式通知。
//!
//! 两者都由环境变量触发，默认不影响正常启动。

pub fn run() -> anyhow::Result<()> {
    let runtime = runtime()?;

    runtime.block_on(async {
        let task = octos_core::Task::new(
            octos_core::TaskKind::Custom {
                name: "ewfuse-smoke".to_string(),
                params: serde_json::json!({ "ping": true }),
            },
            octos_core::TaskContext::default(),
        );
        let tools = octos_agent::tools::ToolRegistry::new();
        let store_dir =
            std::env::temp_dir().join(format!("ewfuse-octos-smoke-{}", std::process::id()));
        let store = octos_memory::EpisodeStore::open(&store_dir)
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        let summary = format!(
            "octos smoke ok: task_id={:?} kind=custom tools={} store=tempdir",
            task.id,
            tools.len()
        );
        log::info!("{summary}");
        eprintln!("{summary}");
        drop(store);
        let _ = std::fs::remove_dir_all(&store_dir);
        Ok::<_, anyhow::Error>(())
    })
}

fn runtime() -> anyhow::Result<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_multi_thread()
        .thread_stack_size(8 * 1024 * 1024)
        .enable_all()
        .build()?)
}
