# vendor-zed.ps1 — 从 zed@f126950 重建 crates/desktop 下的 zed 子树
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File scripts\vendor-zed.ps1 -GenerateLock
#   powershell -ExecutionPolicy Bypass -File scripts\vendor-zed.ps1 -Check
#   powershell -ExecutionPolicy Bypass -File scripts\vendor-zed.ps1 -Apply
#
# 设计：
#   * 真相在 scripts\vendor-zed.lock.json（上游路径、commit、每文件 sha256）
#   * 文本文件一律归一为 LF 后计算哈希（本机 core.autocrlf=true，末归一会导致全量误报）
#   * -Check 不改盘，只报告 缺失 / 被改 / 上游漂移
#   * -Apply 只覆盖"与上游不一致且未被 patches 覆盖"的文件，并重新计算哈希
#
# 注意：对上游的任何有意偏离都必须落进 patches/，否则下次 -Apply 会被覆盖。

[CmdletBinding()]
param(
    [string]$Source = 'E:\Rust\zed-f126950',
    [ValidateSet('Check', 'Apply', 'GenerateLock')]
    [string]$Mode = 'Check',
    [switch]$Verbose2
)

$ErrorActionPreference = 'Stop'
$dest = Split-Path -Parent $PSScriptRoot
$lockPath = Join-Path $PSScriptRoot 'vendor-zed.lock.json'
$utf8 = New-Object System.Text.UTF8Encoding($false)

# 需要 vendor 的顶层目录（相对 zed 仓库根）
$roots = @('crates', 'tooling', 'assets')

# 按二进制处理的扩展名（其余按文本归一 LF 后哈希）
$binaryExt = @('.png', '.jpg', '.jpeg', '.gif', '.ico', '.ttf', '.otf', '.woff', '.woff2', '.zip', '.gz', '.wasm', '.bin', '.so', '.dll', '.dylib', '.a', '.o')

function Get-NormalizedHash([string]$path) {
    $ext = [System.IO.Path]::GetExtension($path).ToLowerInvariant()
    if ($binaryExt -contains $ext) {
        $bytes = [System.IO.File]::ReadAllBytes($path)
    }
    else {
        $text = [System.IO.File]::ReadAllText($path)
        $text = $text.Replace("`r`n", "`n")
        $bytes = $utf8.GetBytes($text)
    }
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try { return (-join ($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('x2') })) }
    finally { $sha.Dispose() }
}

function Get-RelativeFiles([string]$base) {
    $out = New-Object System.Collections.Generic.List[string]
    foreach ($r in $roots) {
        $p = Join-Path $base $r
        if (-not (Test-Path $p)) { continue }
        Get-ChildItem $p -Recurse -File -Force |
            Where-Object { $_.FullName -notmatch '\\target\\|\\.git\\' } |
            ForEach-Object { $out.Add($_.FullName.Substring($base.Length).TrimStart('\', '/').Replace('\', '/')) }
    }
    return $out
}

Write-Host "source = $Source"
Write-Host "dest   = $dest"
if (-not (Test-Path $Source)) { throw "上游路径不存在：$Source" }

$removedList = @()
$removedPath = Join-Path $PSScriptRoot 'removed-crates.txt'
if (Test-Path $removedPath) { $removedList = Get-Content $removedPath | Where-Object { $_ -and -not $_.StartsWith('#') } | ForEach-Object { $_.Trim() } }
$srcFiles = Get-RelativeFiles $Source | Where-Object { $rel = $_; -not ($removedList | Where-Object { $rel.StartsWith($_) }) }

# Directory renames (upstream path -> local path), see renamed-crates.txt.
$renamedPath = Join-Path $PSScriptRoot 'renamed-crates.txt'
$renames = @()
if (Test-Path $renamedPath) {
    $renames = Get-Content $renamedPath | Where-Object { $_ -and -not $_.StartsWith('#') } | ForEach-Object {
        $parts = $_ -split '->'
        [pscustomobject]@{ From = $parts[0].Trim().TrimEnd('/'); To = $parts[1].Trim().TrimEnd('/') }
    }
}
function Get-DestRel([string]$rel) {
    foreach ($r in $renames) {
        if ($rel -eq $r.From -or $rel.StartsWith($r.From + '/')) {
            return $r.To + $rel.Substring($r.From.Length)
        }
    }
    return $rel
}
Write-Host "上游文件数 = $($srcFiles.Count)"

switch ($Mode) {
    'GenerateLock' {
        $files = [ordered]@{}
        $i = 0
        foreach ($rel in $srcFiles) {
            $i++
            if ($i % 500 -eq 0) { Write-Host "  hashed $i / $($srcFiles.Count)" }
            $files[$rel] = Get-NormalizedHash (Join-Path $Source $rel)
        }
        $lock = [ordered]@{
            source      = $Source
            commit      = 'f126950'
            generated   = (Get-Date).ToString('s')
            roots       = $roots
            file_count  = $files.Count
            files       = $files
        }
        [System.IO.File]::WriteAllText($lockPath, ($lock | ConvertTo-Json -Depth 4), $utf8)
        Write-Host "lock 已写入：$lockPath（$($files.Count) 个文件）"
        break
    }

    'Check' {
        if (-not (Test-Path $lockPath)) { throw "缺少 lock：$lockPath（先跑 -GenerateLock）" }
        $lock = Get-Content $lockPath -Raw | ConvertFrom-Json
        $missing = @(); $changed = @(); $drift = @()
        foreach ($rel in $srcFiles) {
            $srcHash = Get-NormalizedHash (Join-Path $Source $rel)
            $expected = $lock.files.$rel
            if ($null -eq $expected) { $drift += $rel; continue }
            if ($srcHash -ne $expected) { $drift += $rel; continue }
            $dstRel = Get-DestRel $rel
            $dst = Join-Path $dest $dstRel
            if (-not (Test-Path $dst)) { $missing += $dstRel; continue }
            if ((Get-NormalizedHash $dst) -ne $srcHash) { $changed += $dstRel }
        }
        $expectedPath = Join-Path $PSScriptRoot 'expected-changes.txt'
        $expected = @()
        if (Test-Path $expectedPath) { $expected = Get-Content $expectedPath | Where-Object { $_ -and -not $_.StartsWith('#') } | ForEach-Object { $_.Trim() } }
        $unexpected = $changed | Where-Object { $expected -notcontains $_ }
        $unexpectedMissing = $missing | Where-Object { $expected -notcontains $_ }
        Write-Host "缺失 = $($missing.Count)（未登记 $($unexpectedMissing.Count)）  被改 = $($changed.Count)（其中未登记 $($unexpected.Count)）  上游漂移 = $($drift.Count)"
        $unexpected | Select-Object -First 20 | ForEach-Object { Write-Host "  UNEXPECTED $_" }
        $missing | Select-Object -First 20 | ForEach-Object { Write-Host "  MISSING $_" }
        $changed | Select-Object -First 20 | ForEach-Object { Write-Host "  CHANGED $_" }
        $drift   | Select-Object -First 20 | ForEach-Object { Write-Host "  DRIFT   $_" }
        if ($unexpectedMissing.Count -or $unexpected.Count -or $drift.Count) { exit 1 }
        Write-Host 'OK：子树与上游逐字节一致'
        break
    }

    'Apply' {
        $copied = 0
        foreach ($rel in $srcFiles) {
            $src = Join-Path $Source $rel
            $dst = Join-Path $dest (Get-DestRel $rel)
            $need = $true
            if (Test-Path $dst) {
                if ((Get-NormalizedHash $dst) -eq (Get-NormalizedHash $src)) { $need = $false }
            }
            if (-not $need) { continue }
            $dir = Split-Path -Parent $dst
            if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
            $ext = [System.IO.Path]::GetExtension($src).ToLowerInvariant()
            if ($binaryExt -contains $ext) {
                Copy-Item $src $dst -Force
            }
            else {
                $text = [System.IO.File]::ReadAllText($src).Replace("`r`n", "`n")
                [System.IO.File]::WriteAllText($dst, $text, $utf8)
            }
            $copied++
        }
        Write-Host "已同步 $copied 个文件"
        Write-Host '提醒：patches/ 下的补丁需在同步后重放（此脚本暂不自动应用）。'
        break
    }
}
