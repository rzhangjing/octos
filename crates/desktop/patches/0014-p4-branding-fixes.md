# 0014：P4 视觉验收中发现并修复的品牌/入口问题

本轮首次在"可导航"状态下截图（`zed://settings`、`zed://agent`），发现并修掉 5 处残留。

| # | 位置 | 现象 | 处置 |
| --- | --- | --- | --- |
| F1 | 设置窗口标题 | `Zed — Settings` | → `ewfuse — Settings`（`settings_ui/src/settings_ui.rs`） |
| F2 | 设置-通用页文案 | `Optimize Zed's interface…` | → `Optimize the app's interface…`（`settings_ui/src/page_data.rs`、`settings_content/src/workspace.rs`） |
| F3 | Agent 面板标题 | `New Zed Agent Thread` | → `New ewfuse Agent Thread`（`agent/src/agent.rs` 的 `ZED_AGENT_ID`、`agent_ui/src/agent_ui.rs`、`agent_panel.rs` 的显示名） |
| F4 | 首次启动流程 | 仍进入 zed 的 onboarding（主题/键位/Vim/导入设置） | 关闭该分支：`main.rs` 中 `else if false { … show_onboarding_view … }`，首次启动直接进编辑器 |
| F5 | 欢迎页 | "Collaborate with Agents" 卡片（实为 Agent 面板入口） | 保留：它打开 Agent 面板，不是多用户协作 |

## 为什么关掉 onboarding

产品的第一屏应该是工作台，而不是 zed 的引导页；引导页里还包含"导入 VS Code 设置""Vim 模式"等与显控场景无关的内容，
以及已停用的云端 Agent 卡片。关闭后 `FIRST_OPEN` 的 kvp 逻辑保留，未来需要时可以恢复。

## 验证

- `cargo build -p ewfuse` 通过；
- `zed://settings` 截图：标题 `ewfuse — Settings`、文案已改；
- `zed://agent` 截图：标题 `New ewfuse Agent Thread`；
- 带路径启动不再进入 onboarding，直接显示工作台（左侧 Agent 面板 + 右侧编辑器）。
