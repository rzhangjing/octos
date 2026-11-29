# 0040：P5 视觉验证 —— HMI 窗口截图

## 方法

新增 `crates/desktop/scripts/capture-window.ps1`（无第三方依赖）：

- `Add-Type -ReferencedAssemblies System.Drawing` + User32（`EnumWindows`/`GetWindowRect`/`PrintWindow`）；
- 按进程枚举可见窗口、`ShowWindow(9)` + `SetForegroundWindow` 后 `PrintWindow(hwnd, hdc, 2)` 截图；
- 参数：`-ProcessId`、`-OutFile`、`-WindowIndex`。

打开 HMI：向主窗口 `PostMessage` 发送 `VK_F5`（0x74）的 `WM_KEYDOWN`/`WM_KEYUP`。

## 结果

```
[capture] 找到 2 个窗口：
  [0] hwnd=0x220E66 title='empty project'
  [1] hwnd=0x130E72 title=''
[capture] 已保存：shot-main.png

（F5 之后）
windows=3
  [0] 0x4E0DC4 ''        ← HMI 窗口
  [1] 0x220E66 'empty project'
  [2] 0x130E72 ''

[capture] 已保存：shot-hmi.png
```

截图已存入仓库：

| 文件 | 内容 |
| --- | --- |
| `crates/desktop/docs/screenshots/p5-main-window.png` | 主窗口（`untitled` 编辑器，主题/标题栏正常） |
| `crates/desktop/docs/screenshots/p5-hmi-window.png` | 显控面板：菜单栏（文件/视图/采样/报警/采样中·500ms）、4 个 KPI（CPU 6.2% / 进程内存 236.0 MB / 系统压力 64.0% / 处理流量 69.3%）、趋势图、报警区（暂无报警）、**底部"Agent 动态"区块** |

## 结论

- HMI 窗口能正常打开与渲染（F5 快捷键生效）；
- **"Agent 动态"区块已出现在面板上**（P5 融合的界面部分可见）；
- 未触发 agent turn，所以区块内容为"暂无活动"（未截到活动条目）。

## 校验

| 检查 | 结果 |
| --- | --- |
| `capture-window.ps1` | ✅ 可截图（主窗口 + HMI） |
| `check-octos-untouched` | ✅ OK |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |

> 注：截图脚本需要 `Add-Type`（FullLanguage），若在受限 shell 下使用需改用预编译工具。
