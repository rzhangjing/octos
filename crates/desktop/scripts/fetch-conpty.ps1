# fetch-conpty.ps1 — 离线/镜像预置 Windows ConPTY 组件
#
# 背景：`crates/zed/build.rs` 会在构建时从 GitHub Releases 下载
#   Microsoft.Windows.Console.ConPTY.<ver>.nupkg
# 并把 conpty.dll / OpenConsole.exe 放到 target/<profile>/ 下。本机无法直连 GitHub，
# 该步骤只会打印 warning，终端因此缺少原生 PTY 宿主。
#
# 本脚本通过镜像下载同一版本并解包到 target/<profile>/，效果等价。
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File scripts\fetch-conpty.ps1
#   powershell ... -Profile release        # 指定 profile 目录（默认 debug）

param(
    [string]$Profile = 'debug',
    [string]$Mirror = 'https://ghfast.top/'
)

$ErrorActionPreference = 'Stop'
$desktop = Split-Path -Parent $PSScriptRoot
$target = Join-Path $desktop "target\$Profile"

$version = '1.25.1912.0'
$nupkg = 'Microsoft.Windows.Console.ConPTY.1.25.260710002-preview.nupkg'
$url = "$Mirror" + "https://github.com/microsoft/terminal/releases/download/v$version/$nupkg"

Write-Host "target  = $target"
Write-Host "url     = $url"

if (-not (Test-Path $target)) { New-Item -ItemType Directory -Path $target -Force | Out-Null }

$tmp = Join-Path $env:TEMP 'ewfuse-conpty'
if (-not (Test-Path $tmp)) { New-Item -ItemType Directory -Path $tmp -Force | Out-Null }
$zip = Join-Path $tmp 'conpty.zip'
$extract = Join-Path $tmp 'extract'

if (-not (Test-Path $zip)) {
    Write-Host '下载中…'
    Invoke-WebRequest -Uri $url -OutFile $zip -TimeoutSec 300 -UseBasicParsing
}
if (Test-Path $extract) { Remove-Item $extract -Recurse -Force }
Expand-Archive -Path $zip -DestinationPath $extract -Force

$dll = Join-Path $extract 'runtimes\win-x64\native\conpty.dll'
$oce = Join-Path $extract 'build\native\runtimes\x64\OpenConsole.exe'
if (-not (Test-Path $dll) -or -not (Test-Path $oce)) { throw "解包结果缺少 conpty.dll / OpenConsole.exe：$extract" }

Copy-Item $dll (Join-Path $target 'conpty.dll') -Force
Copy-Item $oce (Join-Path $target 'OpenConsole.exe') -Force

Get-ChildItem (Join-Path $target 'conpty.dll'), (Join-Path $target 'OpenConsole.exe') |
    Select-Object Name, @{n = 'KB'; e = { [math]::Round($_.Length / 1KB, 0) } } |
    Format-Table -AutoSize
Write-Host 'OK：ConPTY 组件已就位'
