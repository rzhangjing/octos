# check-octos-untouched.ps1 — 断言本计划没有修改 octos 任何既有文件
#
# "只增不改"：crates/desktop 之外不允许出现任何 新增/修改/删除。
# 允许的唯一噪声是 crates/desktop/ 子树本身（若尚未入库）。
#
# 退出码 0 = 合规；1 = 违规（打印违规清单）。

$ErrorActionPreference = 'Stop'
$git = 'C:\Program Files\Git\cmd\git.exe'
if (-not (Test-Path $git)) { $git = 'git' }

$repo = (& $git -C $PSScriptRoot rev-parse --show-toplevel)
Write-Host "repo = $repo"

$status = & $git -C $repo status --porcelain
if ($LASTEXITCODE -ne 0) { Write-Host 'git status 失败'; exit 1 }

$violations = @()
foreach ($line in $status) {
    if ([string]::IsNullOrWhiteSpace($line)) { continue }
    # 形如 "?? crates/desktop/" 或 "?? crates/desktop/xxx" 视为合法新增
    if ($line -match '^\?\?\s+crates/desktop(/|$)') { continue }
    $violations += $line
}

if ($violations.Count -gt 0) {
    Write-Host "违规：crates/desktop 之外出现变更 $($violations.Count) 项" -ForegroundColor Red
    $violations | Select-Object -First 40 | ForEach-Object { Write-Host "  $_" }
    exit 1
}

$diff = & $git -C $repo diff --stat
if ($diff) {
    Write-Host '违规：工作区存在已跟踪文件的修改' -ForegroundColor Red
    $diff | Select-Object -First 40 | ForEach-Object { Write-Host "  $_" }
    exit 1
}

Write-Host 'OK：octos 未被改动（仅有 crates/desktop 的新增）'
exit 0
