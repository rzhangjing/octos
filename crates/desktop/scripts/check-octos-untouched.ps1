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
    $violations += $line
}

if ($violations.Count -gt 0) {
    Write-Host "VIOLATION: changes outside crates/desktop: $($violations.Count)" -ForegroundColor Red
    $violations | Select-Object -First 40 | ForEach-Object { Write-Host "  $_" }
    exit 1
}

$diff = & $git -C $repo diff --stat -- . ':(exclude)crates/desktop'
if ($diff) {
    Write-Host 'VIOLATION: tracked files outside crates/desktop were modified' -ForegroundColor Red
    $diff | Select-Object -First 40 | ForEach-Object { Write-Host "  $_" }
    exit 1
}

Write-Host 'OK: octos untouched (only crates/desktop/ differs)'
exit 0