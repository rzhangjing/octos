# 0031：P2.5 K2 —— 设置/凭据驱动的 provider（替换环境变量）

## 改动

`crates/desktop/crates/agent_servers/src/custom.rs`：

1. `octos_provider_spec(cx: &App) -> (ProviderSpec, String)`（重写）：

```
面板选中的模型  ← LanguageModelRegistry::read_global(cx).default_model()
   │                 provider_name() / id()
   ▼
api_url        ← AllLanguageModelSettings（按 provider 名取 deepseek/openai/ollama/
   │              lmstudio/llama_cpp/openai_compatible 的 api_url）
   ▼
key            ← ApiKey::load_from_system_keychain(api_url, credentials_provider, cx)
   │              （ewfuse 设置里保存的凭据；失败则由 ProviderSpec 回退 Stub）
   ▼
环境变量覆盖    ← EWFUSE_OCTOS_PROVIDER / EWFUSE_OCTOS_API_URL / EWFUSE_OCTOS_MODEL
                  （仅调试/无 UI 场景使用）
```

2. `connect()` 的 octos 分支在 `cx.spawn` 内先异步取 keychain key，再 `start_bridge(spec)`。

3. `agent_servers/Cargo.toml` 增加 `language_models.workspace = true`
   （`language_model` / `zed_credentials_provider` 已是既有依赖）。

## 为什么这样分层

| 层 | 来源 | 作用 |
| --- | --- | --- |
| 模型选择 | `LanguageModelRegistry` | 尊重用户在 agent 面板/设置里选的实际模型 |
| 端点 | `AllLanguageModelSettings` | 用户自定义的 base URL（自建/代理/本地）直接生效 |
| 密钥 | keychain（`ApiKey::load_from_system_keychain`） | 与 zed 自己的 provider 用同一份凭据，不重复存 |
| 兜底 | 环境变量 → `StubProvider` | 无 UI/无 key 也能跑通链路并给出明确提示 |

## 验证

| 检查 | 结果 |
| --- | --- |
| `cargo check -p agent_servers` | ✅ 一次通过 |
| `cargo build --bin ewfuse` | ✅ 1m20s，exe 601.3 MB |
| 启动冒烟 | ✅ 窗口 `empty project`、232 MB RSS、无 panic |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |

> 本轮是"编译 + 启动"级验证：设置读取需要真实 settings/keychain 环境，
> 单元测试无法覆盖 `LanguageModelRegistry` 全局；下一轮在 P3.3 的 UI 联调里验证实际取值。

## 影响

- 用户在 **Settings → AI → LLM Providers** 里选的模型/端点/密钥，现在会直接决定 octos Agent 用哪个模型；
- 不再需要设置 `DEEPSEEK_API_KEY` 等环境变量（仍保留作为覆盖/调试手段）；
- `StubProvider` 只在"没选模型/没配 key/本地 provider 未启动"时出现，并给出可直接照做的提示。
