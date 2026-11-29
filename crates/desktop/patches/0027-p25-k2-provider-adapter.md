# 0027：P2.5（第一部分）—— K2 provider 适配

## 目标

让 ewfuse 的 **Settings → AI → LLM Providers**（api_url / model / API key）成为唯一配置入口，
把它的**纯数据投影**注入 octos 的 `LlmProvider`，再由桥接层交给 octos `Agent`。

## 实现（`crates/desktop/crates/octos_bridge/src/provider.rs`，新增 ~200 行）

| 类型/函数 | 说明 |
| --- | --- |
| `ProviderSpec { provider, api_url, api_key, model }` | 从 ewfuse 设置与凭据读出来的**纯数据**，不依赖 gpui |
| `ProviderSpec::effective_api_url()` | 缺省值表：deepseek / openai / open_router / ollama / lmstudio / llama.cpp |
| `build_provider(&ProviderSpec) -> Arc<dyn LlmProvider>` | 走 octos 的 `OpenAIProvider::new(key, model).with_base_url(url)`（OpenAI 兼容家族） |
| `StubProvider` | 缺模型 / 缺 key 时回退：返回明确提示文本，保证离线也能跑通链路 |

### 回退规则（K2 三级）

```
1. 有 model + 有 key（或本地 provider）  → 真实 OpenAI 兼容 provider
2. 有 model 但缺 key（云端）             → StubProvider("请在设置里填写 API key")
3. 没配 model                            → StubProvider("请在设置里选择模型")
```

> key 的来源（keychain / 环境变量 / `~/.octos`）由 ewfuse 侧读取后填入 `ProviderSpec.api_key`，
> 桥接层不接触任何凭据存储。

## 验证

```
cargo test -p octos_bridge --offline
test provider::tests::should_default_deepseek_base_url ... ok
test provider::tests::should_fall_back_to_stub_without_model ... ok
test provider::tests::should_use_stub_when_key_missing_for_cloud_provider ... ok
test provider::tests::should_build_openai_compatible_provider_for_deepseek ... ok
test tests::should_roundtrip_over_bridge_transport ... ok
test result: ok. 5 passed; 0 failed; finished in 0.04s
```

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos_bridge` | ✅ 5 passed / 0.04s |
| `cargo check --bin ewfuse` | ✅ |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 58 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |

## 依赖补充（octos_bridge）

`octos-core` / `octos-agent`（无默认特性）/ `octos-llm`（无默认特性）/ `octos-memory` /
`eyre 0.6` / `async-trait` / `anyhow` / `serde_json`。

> `LlmProvider` 是 `#[async_trait]` 且返回 `eyre::Result`，所以桥接层引入 `eyre` 与 `async-trait`
> （与 octos 保持一致，避免类型不匹配）。

## 下一步（P2.5 第二部分）

1. 在桥接层的 ACP `prompt` 处理器里构造 `octos_agent::Agent`（`Agent::new` + `ToolRegistry` + `EpisodeStore::in_memory`）；
2. 调 `Agent::run_task`，用 `ProgressReporter` 把 `ProgressEvent` 转成 ACP `SessionUpdate` 通知（流式文本 / 工具卡片 / 用量）；
3. 接入 `build_provider(...)` 的结果，端到端跑通一条 prompt（无网络时由 StubProvider 验证链路）。
