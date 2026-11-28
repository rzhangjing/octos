# 0012：移除云端模型 provider（10 个叶子 crate）

与 0008/0011 同样以变更清单记录。机器可读版本见 `scripts/removed-crates.txt` 与
`scripts/expected-changes.txt`。

## 删除的 crate

| crate | 说明 |
| --- | --- |
| `google_ai` | Google Gemini 直连 |
| `bedrock` / `aws_http_client` | AWS Bedrock（含 aws sdk 客户端） |
| `mistral` | Mistral 官方 API |
| `open_router` | OpenRouter |
| `x_ai` / `x_ai_subscribed` | xAI（含订阅版） |
| `openai_subscribed` | OpenAI 订阅版 |
| `opencode` | OpenCode |
| `language_models_cloud` | zed.dev 云端 provider 集合（CloudLanguageModelProvider 的实现） |

## 为什么只删这些（有意识的取舍）

| 保留 | 原因 |
| --- | --- |
| `open_ai` | 支撑"OpenAI 兼容自定义端点"（本地/自填端点必需） |
| `cloud_llm_client` | `agent`、`client`、`web_search`、`edit_prediction` 都在用，属基础设施 |
| `anthropic` | `copilot_chat` 依赖其 `Event` / `AnthropicError` 类型 |
| `copilot*` | `settings_ui`、`edit_prediction_ui` 依赖 |

以上四项的 **provider 注册均已停用**（补丁 0007），因此运行期不会出现云端模型。

## 清单与依赖

- 根 `Cargo.toml`：members 与 workspace.dependencies 各移除 10 项；
- `crates/language_models/Cargo.toml`：移除 10 个依赖。

## 代码改动

| 文件 | 改动 |
| --- | --- |
| `crates/language_models/src/provider.rs` | 删 9 个 `pub mod`（bedrock / cloud / google / mistral / open_router / openai_subscribed / opencode / x_ai / x_ai_subscribed） |
| `crates/language_models/src/provider/*.rs` | 删对应 9 个包装模块 |
| `crates/language_models/src/language_models.rs` | 删 9 个 `use crate::provider::…` 与 2 个残留注册块（OpenCode / OpenAiSubscribed） |
| `crates/language_models/src/settings.rs` | 删对应 import、`AllLanguageModelSettings` 字段、`from_settings` 里的 `let … = language_models.x.unwrap()` 与 `Self { … }` 字段块（共 7 个 provider） |

## 验证

- `cargo check -p ewfuse` / `cargo build -p ewfuse` 通过；
- 启动 `alive=True panics=0`；
- `vendor-zed.ps1 -Check`：缺失 10（预期）、被改 24（预期）、漂移 0，退出 0。

## 回退

从 `E:\Rust\zed-f126950` 重新 vendor 这 10 个 crate 与 9 个 provider 模块，删掉
`removed-crates.txt` / `expected-changes.txt` 对应行，再反向应用本清单。
