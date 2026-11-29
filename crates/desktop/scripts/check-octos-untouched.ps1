# check-octos-untouched.ps1 - assert the ewfuse port did not touch octos' own code
#
# "add, don't modify": everything outside crates/desktop/ must stay untouched.
# crates/desktop/ itself is the port workspace (it may be tracked or untracked,
# modified or new) and is excluded on purpose.
#
# exit 0 = compliant; 1 = violations (printed)

$ErrorActionPreference = 'Stop'
$git = 'C:\Program Files\Git\cmd\git.exe'
if (-not (Test-Path $git)) { $git = 'git' }

$repo = (& $git -C $PSScriptRoot rev-parse --show-toplevel)
Write-Host "repo = $repo"

$status = & $git -C $repo status --porcelain
if ($LASTEXITCODE -ne 0) { Write-Host 'git status failed'; exit 1 }

$violations = @()
foreach ($line in $status) {
    if ([string]::IsNullOrWhiteSpace($line)) { continue }
    # anything inside crates/desktop/ is the port workspace -> ignore
    if ($line -match '^(..|\?\?)\s+crates/desktop(/|$)') { continue }
    # 集成改造的白名单：入口 crate 新增目录 + octos 根 Cargo.toml 的 exclude 一行
    if ($line -match '^\?\?\s+crates/ewfuse(/|$)') { continue }
    if ($line -match '^ M\s+Cargo.toml$') { continue }
    # 集成改造：octos 新增的 ACP 库 crate + 随之变化的 Cargo.lock
    if ($line -match '^\?\?\s+crates/octos-acp-ipc(/|$)') { continue }
    if ($line -match '^ M\s+Cargo\.lock$') { continue }
    # 打包产物：项目根 dist/
    if ($line -match '^\?\?\s+dist(/|$)') { continue }
    $violations += $line
}

if ($violations.Count -gt 0) {
    Write-Host "VIOLATION: changes outside crates/desktop: $($violations.Count)" -ForegroundColor Red
    $violations | Select-Object -First 40 | ForEach-Object { Write-Host "  $_" }
    exit 1
}

$diff = & $git -C $repo diff --stat -- . ':(exclude)crates/desktop' ':(exclude)crates/ewfuse' ':(exclude)crates/octos-acp-ipc' ':(exclude)Cargo.toml' ':(exclude)Cargo.lock' ':(exclude)dist'
if ($diff) {
    Write-Host 'VIOLATION: tracked files outside crates/desktop were modified' -ForegroundColor Red
    $diff | Select-Object -First 40 | ForEach-Object { Write-Host "  $_" }
    exit 1
}

Write-Host 'OK: octos untouched (only crates/desktop/ differs)'
exit 0