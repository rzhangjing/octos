# 0032：P3.3 —— 模型清单（ACP `session config options`）

## 改动

| 文件 | 改动 |
| --- | --- |
| `octos_bridge/src/provider.rs` | `ProviderSpec` 新增 `available_models: Vec<String>` |
| `octos_bridge/src/octos_bridge.rs` | `start_bridge(spec)` 把 `model` / `available_models` 传进 `serve`；`session/new` 返回 `config_options`：`SessionConfigOption::new("model", "Model", Select{ current, Ungrouped[每个模型] })` |
| `agent_servers/src/custom.rs` | `ProviderSpec { model, available_models: vec![model] }`（P3.4 会接 settings 里各 provider 的 `available_models`） |

## 效果

- zed 的 Agent 面板在 octos 会话里会显示**模型下拉**（当前模型来自 `LanguageModelRegistry` 选择）；
- 切换模型时客户端会发 `session/set_config_option`（下一步在服务端接住并重建 provider）。

## 验证（确定性单测）

```
cargo test -p octos_bridge --offline
test tests::should_expose_model_config_options_on_new_session ... ok
test result: ok. 7 passed; 0 failed; finished in 0.37s
```

测试流程：`ProviderSpec { model: "model-a", available_models: ["model-a","model-b"] }` →
客户端 `initialize` + `session/new` → 断言 `config_options` 的 select 里依次是 `model-a`、`model-b`。

| 检查 | 结果 |
| --- | --- |
| `cargo test -p octos_bridge` | ✅ 7 passed / 0.37s |
| `cargo build --bin ewfuse` | ✅ 50.86s |
| 启动冒烟 | ✅ 窗口 `empty project`、234 MB RSS |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |
| `check-octos-untouched` | ✅ OK |

## 仍未做

| 项 | 说明 |
| --- | --- |
| `session/set_config_option` | 面板切换模型后需要重建 octos provider；当前会回错误/无效果 |
| 取消 | `CancelNotification` 已导入未接 |
| 审批 | 需先启用工具 |
| 多会话隔离 | session 表只有 cwd |

## 下一步（P3.4）

1. 接 `session/set_config_option`：切模型 → 重建 `LlmProvider`（复用 K2 的 `build_provider`）；
2. 取消：prompt 循环移入独立 task + `AbortHandle`，`CancelNotification` 同时 abort octos task；
3. `available_models` 改从 settings 各 provider 的 `available_models` 汇总（当前只有当前模型一项）。
