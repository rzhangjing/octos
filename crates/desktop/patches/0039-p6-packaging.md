# 0039：P6 —— 打包流水线（Windows）

## 新增

`crates/desktop/scripts/package-ewfuse.ps1`：

| 参数 | 作用 |
| --- | --- |
| 默认 | debug 构建 + 打包（快速验证） |
| `-Release` | release 构建后打包（体积小，但构建耗时很长） |
| `-SkipBuild` | 直接用已有 exe 打包 |
| `-OutRoot` | 输出目录（默认 `crates/desktop/dist`） |

流程：

1. 从 `crates/ewfuse/Cargo.toml` 读版本号（当前 **1.31.0**）；
2. `cargo build --bin ewfuse [--release] --offline`（可跳过）；
3. 暂存目录 `dist/ewfuse-<version>-windows-x64/`：
   - `ewfuse.exe`
   - `ewfuse.cmd`（启动脚本，保留用户环境变量）
   - `LICENSE`
   - `OCTOS-INTEGRATION.md`、`PORT-PLAN.md`
4. 压缩为 `dist/ewfuse-<version>-windows-x64.zip`。

## 已生成的产物（debug 包）

```
crates/desktop/dist/ewfuse-1.31.0-windows-x64.zip   158.5 MB
  ewfuse.exe                                        601.6 MB
  ewfuse.cmd / LICENSE / OCTOS-INTEGRATION.md / PORT-PLAN.md
```

> 输出目录放在 `crates/desktop/dist/`（而不是仓库根 `dist/`），这样
> `check-octos-untouched.ps1` 的"只有 crates/desktop 有差异"约束仍然成立。

## 遇到的问题

| 问题 | 处理 |
| --- | --- |
| `.ps1` 带中文注释被 PowerShell 5.1 读成 ANSI，解析报错 | 重新保存为 **UTF-8 with BOM** |
| 输出目录在仓库根会被 octos 校验判为越界 | 默认输出改到 `crates/desktop/dist/` |

## 未完成：release 包

本机 **磁盘只剩 16.3 GB**，zed 规模的 release 构建（含所有依赖）需要 20–40 GB 以上，
本轮**没有**执行 `-Release`。脚本已支持：

```powershell
pwsh -File crates/desktop/scripts/package-ewfuse.ps1 -Release
```

在磁盘充足的机器上执行即可得到体积更小的发布包（预计 120–180 MB 未压缩 exe）。

## 校验

| 检查 | 结果 |
| --- | --- |
| 脚本执行（`-SkipBuild`） | ✅ 生成 158.5 MB zip |
| 目录内容 | ✅ exe + cmd + LICENSE + 2 份文档 |
| `check-octos-untouched` | ✅ OK（dist 已移入 crates/desktop） |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |
