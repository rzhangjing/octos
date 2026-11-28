# patches/ — 对上游 zed 的**全部**有意偏离

`crates/desktop/crates/**` 的内容默认必须与 `zed@f126950` 逐字节一致（见
`scripts/vendor-zed.ps1 -Check`）。任何为了让 ewfuse 跑起来而必须改的上游代码，
都必须以补丁形式放在这里，并满足：

1. **命名**：`NNNN-简短说明.patch`（四位序号，按应用顺序）；
2. **头部注释**：说明"改了什么、为什么、上游若修复该如何回退"；
3. **可重放**：`git apply -p1` 从 `crates/desktop` 根目录可干净应用；
4. **登记**：在 `docs/PORT-PLAN.md` 的补丁表里增加一行。

## 补丁分类（当前规划）

| 类别 | 例子 | 是否影响保真度 |
| --- | --- | --- |
| 构建适配（windows-gnu） | 少量 crate 的链接/依赖修正 | 否 |
| 换底 | `gpui*` 路径依赖 → crates.io `gpui-pre`（由根 `Cargo.toml` 承载，尽量不进补丁） | 否 |
| 离线化 | 默认关闭 zed.dev 客户端连接、遥测、自动更新 | 否（仅移除网络副作用） |
| 品牌 | 应用名、窗口标题、图标、About | 是（仅品牌文案） |

> 上线前目标：补丁总数 ≤ 20，且没有任何补丁修改 `crates/ui`、`crates/theme`、
> `crates/workspace`、`crates/editor` 的渲染逻辑——外观一致性的底线。
