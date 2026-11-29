# 0046：打包附带 CLI（ewfuse-cli.exe）

## 改动

| 文件 | 改动 |
| --- | --- |
| `crates/desktop/scripts/package-ewfuse.ps1` | 构建参数改为 `cargo build -p ewfuse -p cli`；暂存时把 `target/<profile>/cli.exe` 复制为 **`ewfuse-cli.exe`**；`-SkipBuild` 下若缺少 cli 会明确报错 |
| `crates/util/src/util.rs` | Windows 下 CLI 定位候选改为优先 `bin/ewfuse-cli.exe`、`./ewfuse-cli.exe`，保留 `bin/zed.exe`、`./cli.exe` 兼容 |
| `crates/desktop/scripts/expected-changes.txt` | 登记本次改动的 3 个命名文件（auto_update / auto_update_helper / explorer_command_injector） |

## 产物（重新打包后）

```
crates/desktop/dist/ewfuse-1.31.0-windows-x64/
  ewfuse.exe          608.9 MB（release）
  ewfuse-cli.exe       23.8 MB（release CLI）
  ewfuse.cmd
  LICENSE / OCTOS-INTEGRATION.md / PORT-PLAN.md

crates/desktop/dist/ewfuse-1.31.0-windows-x64.zip   185.4 MB
```

## 验证

```
> ewfuse-cli.exe --version
Zed dev  98d12cabb3…  – \\?\E:\Rust\octos\dist\ewfuse-1.31.0-windows-x64\ewfuse.exe
```

- CLI 能在打包目录里正确定位 `ewfuse.exe`；
- 启动 `ewfuse.exe`：窗口 `empty project`、207 MB RSS、**stderr 为空**（之前的
  `could not find zed-cli from any of: bin/zed.exe, ./cli.exe` 警告已消失）；
- `vendor-zed -Check`：缺失 10 / 被改 **276** / 未登记 0 / 上游漂移 0。

## 说明

- `package-ewfuse.ps1` 现在同时构建并打包主程序与 CLI；`-SkipBuild` 需要两个 exe 都已存在。
- CLI 体积 23.8 MB（release），zip 从 174.2 MB 增至 185.4 MB。
