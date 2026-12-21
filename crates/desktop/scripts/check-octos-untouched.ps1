# 合并 workspace 之后的仓库不变量检查
#
# 背景：原先的 "check-octos-untouched" 用于确认「octos 源码零改动、只有 crates/desktop 不同」。
# 合并为单一 workspace 后这个前提不再成立（octos-cli 的 ACP 已升级到 5.4、根清单已合并）。
# 本脚本改为校验合并后的结构不变量；上游漂移校验仍由 vendor-zed.ps1 负责。
#
# 用法：powershell -ExecutionPolicy Bypass -File crates/desktop/scripts/check-octos-untouched.ps1

$ErrorActionPreference = "Stop"
$repo = "E:/Rust/octos"
$script:fail = 0

function Fail($message) {
    Write-Host "FAIL: $message" -ForegroundColor Red
    $script:fail = 1
}

# 1) 根 manifest 只 exclude 已知的独立子工作区
$rootManifest = Get-Content (Join-Path $repo "Cargo.toml") -Raw
if ($rootManifest -match '(?m)^exclude\s*=\s*\[([^\]]*)\]') {
    # fundamental 已并入根 workspace；允许的例外是其它独立子工作区与本地 vendor 的 gpui/gpui-kit。
    $items = $Matches[1] -split ',' | ForEach-Object { $_.Trim().Trim('"') } | Where-Object { $_ }
    $allowed = @('crates/admin', 'crates/dameng', 'crates/topcoat')
    $bad = $items | Where-Object { $_ -notin $allowed -and $_ -notmatch '^crates/gpui' }
    if ($bad) {
        Fail ("根 Cargo.toml 包含非预期的 exclude: " + ($bad -join ", "))
    }
} elseif ($rootManifest -match '(?m)^exclude\s*=') {
    Fail "根 Cargo.toml 的 exclude 不是数组"
}

# 2) 只有一个 workspace root（子目录不再有 [workspace]）
$nested = Get-ChildItem (Join-Path $repo "crates") -Recurse -Filter Cargo.toml -ErrorAction SilentlyContinue |
    Where-Object {
        $_.FullName -notmatch '\\target\\' -and
        $_.FullName -notmatch '\\tooling\\lints\\' -and
        $_.FullName -notmatch '\\crates\\(admin|dameng|topcoat|gpui[^\\]*)\\'
    } |
    Select-String -Pattern '^\[workspace\]' -List
if ($nested) {
    Fail ("仍存在嵌套 workspace: " + (($nested | ForEach-Object { $_.Path }) -join ", "))
}

# 3) 没有遗留的子 workspace 锁文件
foreach ($lock in @("crates/desktop/Cargo.lock", "crates/ewfuse/Cargo.lock", "crates/fundamental/Cargo.lock")) {
    if (Test-Path (Join-Path $repo $lock)) {
        Fail "存在遗留锁文件 $lock（应只保留根 Cargo.lock）"
    }
}

# 4) 成员数校验
Push-Location $repo
try {
    $json = & cargo metadata --no-deps --format-version 1 --offline 2>$null | Out-String
    if ($LASTEXITCODE -ne 0) {
        Fail "cargo metadata 失败"
    } else {
        $meta = $json | ConvertFrom-Json
        $members = $meta.workspace_members.Count
        if ($members -ne 291) {
            Fail "workspace 成员数 = $members（期望 291：根 workspace 275 + fundamental 15 + ew_types/demo 1）"
        } else {
            Write-Host "OK: 单一 workspace，291 个成员"
        }
    }
} finally {
    Pop-Location
}

# 5) 不再有 ewfuse 的 target 覆盖
if (Test-Path (Join-Path $repo "crates/ewfuse/.cargo/config.toml")) {
    Fail "存在遗留 target 覆盖 crates/ewfuse/.cargo/config.toml"
}

if ($script:fail -ne 0) {
    exit 1
}
Write-Host "OK: merged workspace invariants hold"
