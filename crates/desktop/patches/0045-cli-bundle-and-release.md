# 0045：遗留问题处理（CLI bundle 命名 + release 包）

## 1. CLI bundle 命名对齐 ewfuse

| 文件 | 改动 |
| --- | --- |
| `crates/cli/src/main.rs` | Windows bundle 检测列表改为优先 `../Ewfuse.exe`、`../lib/ewfuse/ewfuse.exe`、`./ewfuse.exe`，保留旧 zed 名称作为兼容 |
| `crates/auto_update/src/auto_update.rs` | Windows 更新包内应用名 `Zed.exe` → `Ewfuse.exe` |
| `crates/auto_update_helper/src/updater.rs` | 4 处 `Zed.exe` → `Ewfuse.exe`（移动/启动/校验路径） |
| `crates/explorer_command_injector/src/explorer_command_injector.rs` | 右键菜单注入路径 `Zed.exe` → `Ewfuse.exe` |

验证：

```
> .\target\debug\cli.exe --version
Zed dev  6de91c0778544969ad30cb048f336fc26929fd0d  – \\?\E:\Rust\octos\target\debug\ewfuse.exe
```

（CLI 已能定位 `ewfuse.exe`；版本串里的 “Zed dev” 来自应用自身的版本显示，属于品牌文案，不在本次范围。）

## 2. release 包

### 遇到的问题与处理

| 问题 | 现象 | 处理 |
| --- | --- | --- |
| thin LTO + `codegen-units = 1` | 编译 `editor` / `agent_ui` 时 rustc 崩溃：`STATUS_STACK_BUFFER_OVERRUN (0xc0000409)` | release profile 改为 `lto = false`、`codegen-units = 16`（可用性优先） |
| `debug = "limited"` | release exe **3.58 GB** | 改为 `debug = 0` + `strip = "symbols"` |
| `Compress-Archive` | 对 >2 GB 单文件抛 `IOException`（zip 无 zip64） | 打包脚本改用 Windows 自带 `tar.exe -a -c -f`（bsdtar，支持 zip64），保留 Compress-Archive 回退 |

### 结果

```
crates/desktop/dist/ewfuse-1.31.0-windows-x64/        （暂存目录）
  ewfuse.exe          607.1 MB（release，stripped）
  ewfuse.cmd / LICENSE / OCTOS-INTEGRATION.md / PORT-PLAN.md
crates/desktop/dist/ewfuse-1.31.0-windows-x64.zip     174.2 MB
```

release 构建 + 打包耗时 **21.4 分钟**（复用已有依赖产物后）。

### 验证

| 检查 | 结果 |
| --- | --- |
| `package-ewfuse.ps1 -Release` | ✅ exit 0 |
| release exe 启动 | ✅ 窗口 `empty project`，243 MB RSS，截图正常 |
| zip 体积 | ✅ 174.2 MB |
| debug 侧未受影响 | ✅ `target/debug/ewfuse.exe` 仍为 607.7 MB |

## 当前 release profile（根 Cargo.toml）

```toml
[profile.release]
debug = 0
strip = "symbols"
lto = false
codegen-units = 16

[profile.release.package]
ewfuse = { codegen-units = 16 }

[profile.release-fast]
inherits = "release"
debug = "full"
lto = false
codegen-units = 16
```

> 若后续要试 LTO 优化：先用 `RUSTFLAGS` 或临时 profile 单独验证 `editor`/`agent_ui` 是否能编过（当前 rustc 1.98.1-gnu 会崩）。

## 遗留（很小）

- 打包目录没有附带 `cli.exe`，因此 release 启动时会打印 “could not find zed-cli …” 提示；如需随包 CLI，可在打包脚本里把 `target/<profile>/cli.exe` 一起复制并改名 `ewfuse-cli.exe`（下一步可做）。
