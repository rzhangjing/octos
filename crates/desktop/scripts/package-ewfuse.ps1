# 打包 ewfuse（P6）
#
# 用法：
#   pwsh -File crates/desktop/scripts/package-ewfuse.ps1            # debug 包（快速验证）
#   pwsh -File crates/desktop/scripts/package-ewfuse.ps1 -Release   # release 包（耗时很长）
#   pwsh -File crates/desktop/scripts/package-ewfuse.ps1 -SkipBuild # 直接用现有 exe 打包
#
# 产物：E:\Rust\octos\dist\ewfuse-<version>-windows-x64\ 以及同名 .zip

param(
    [switch]$Release,
    [switch]$SkipBuild,
    [string]$OutRoot = "E:\Rust\octos\dist"
)

$ErrorActionPreference = "Stop"

$rootDir = "E:\Rust\octos"
$ewfuseDir = "E:\Rust\octos\crates\ewfuse"
$portDir = "E:\Rust\octos\crates\desktop"
$targetDir = Join-Path $rootDir "target"
$profile = if ($Release) { "release" } else { "debug" }
$exe = Join-Path $targetDir "$profile\ewfuse.exe"

# 版本号：取 ewfuse 的 package.version
$manifest = Get-Content (Join-Path $ewfuseDir "Cargo.toml") -Raw
if ($manifest -notmatch '(?m)^version\s*=\s*"([^"]+)"') {
    throw "无法从 crates/ewfuse/Cargo.toml 读取 version"
}
$version = $Matches[1]

$env:PATH = 'C:\Program Files\Git\cmd;' + $env:PATH
$env:GIT_CONFIG_GLOBAL = Join-Path $portDir ".cargo\gitconfig"

if (-not $SkipBuild) {
    Write-Host "[package] 构建 ewfuse ($profile)…"
    Push-Location $rootDir
    try {
        $cargoArgs = @("build", "-p", "ewfuse", "-p", "cli", "--offline")
        if ($Release) { $cargoArgs += "--release" }
        & cargo @cargoArgs
        if ($LASTEXITCODE -ne 0) { throw "cargo build 失败（exit $LASTEXITCODE）" }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path $exe)) {
    throw "找不到可执行文件：$exe（先构建或用 -SkipBuild 前确保已构建）"
}

$packageName = "ewfuse-$version-windows-x64"
$stage = Join-Path $OutRoot $packageName
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage -Force | Out-Null

Write-Host "[package] 暂存到 $stage"
Copy-Item $exe (Join-Path $stage "ewfuse.exe")

# CLI：随包提供，重命名为 ewfuse-cli.exe（与主程序区分）
$cliExe = Join-Path $targetDir "$profile\cli.exe"
if (-not (Test-Path $cliExe)) {
    throw "找不到 CLI：$cliExe（先构建 cli，或去掉 -SkipBuild）"
}
Copy-Item $cliExe (Join-Path $stage "ewfuse-cli.exe")

# 附带：许可证、说明、集成文档
$files = @(
    @{ Source = "E:\Rust\octos\LICENSE"; Name = "LICENSE" },
    @{ Source = (Join-Path $portDir "docs\OCTOS-INTEGRATION.md"); Name = "OCTOS-INTEGRATION.md" },
    @{ Source = (Join-Path $portDir "docs\PORT-PLAN.md"); Name = "PORT-PLAN.md" }
)
foreach ($file in $files) {
    if (Test-Path $file.Source) {
        Copy-Item $file.Source (Join-Path $stage $file.Name)
    }
}

# 启动脚本：设置默认环境（不覆盖用户已有设置）
$launcher = @"
@echo off
rem ewfuse $version — 启动入口（命令行工具：ewfuse-cli.exe）
rem 可选：设置 OCTOS/模型相关环境变量后启动
if not defined EWFUSE_OCTOS_MODEL set "EWFUSE_OCTOS_MODEL="
start "" "%~dp0ewfuse.exe" %*
"@
Set-Content -Path (Join-Path $stage "ewfuse.cmd") -Value $launcher -Encoding ASCII

# 打包 zip
$zip = Join-Path $OutRoot "$packageName.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Write-Host "[package] 压缩到 $zip"
# 用 bsdtar（Windows 自带 tar.exe）生成 zip：Compress-Archive 对超过 2GB 的单个文件会抛 IOException。
$tar = (Get-Command tar.exe -ErrorAction SilentlyContinue)
if ($tar) {
    Push-Location $stage
    try {
        & $tar.Source -a -c -f $zip *
        if ($LASTEXITCODE -ne 0) { throw "tar 压缩失败（exit $LASTEXITCODE）" }
    } finally {
        Pop-Location
    }
} else {
    Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -CompressionLevel Optimal
}

$sizeMb = [math]::Round((Get-Item $zip).Length / 1MB, 1)
Write-Host "[package] 完成：$zip（$sizeMb MB）"
Write-Host "[package] 目录内容："
Get-ChildItem $stage | Select-Object Name, @{n = "MB"; e = { [math]::Round($_.Length / 1MB, 1) } } | Format-Table -AutoSize
