# 0043：打包输出改到项目根 `dist/`

## 变更

| 项 | 旧 | 新 |
| --- | --- | --- |
| `package-ewfuse.ps1` 默认 `-OutRoot` | `crates/desktop/dist` | **`E:\Rust\octos\dist`** |
| 现有产物位置 | `crates/desktop/dist/…` | `E:\Rust\octos\dist\…`（已移动，旧目录删除） |
| `check-octos-untouched.ps1` | 不允许根目录新增 | 白名单放行 `?? dist/`，diff 排除 `dist` |

## 产物

```
E:\Rust\octos\dist\
  ewfuse-1.31.0-windows-x64\
    ewfuse.exe (601.6 MB)
    ewfuse.cmd
    LICENSE
    OCTOS-INTEGRATION.md
    PORT-PLAN.md
  ewfuse-1.31.0-windows-x64.zip (158.5 MB)
```

## 验证

| 检查 | 结果 |
| --- | --- |
| `package-ewfuse.ps1 -SkipBuild` | ✅ 输出到根 `dist/`，158.5 MB |
| `crates/desktop/dist` 是否残留 | ✅ 已删除（False） |
| `check-octos-untouched` | ✅ OK（含 `?? dist/` 白名单） |
| `vendor-zed -Check` | ✅ 缺失 10 / 被改 60 / 漂移 0 |