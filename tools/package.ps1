# 生成 Windows 生产包（便携 zip）。
#
# 用法：pwsh -File tools/package.ps1 [-Version 0.1.0]
#
# 产物：
#   dist/padada-<version>-win64/        解压即用目录
#   dist/padada-<version>-win64.zip     分发压缩包
#   dist/padada-<version>-win64.zip.sha256
param(
    [string]$Version = "",
    # 默认不签名：本机自签名证书对 SmartScreen 无效，签了反而让每次启动都显示发布者。
    # 需要签名时显式传 -Sign（证书见 tools/gen-signing-cert.ps1）。
    [switch]$Sign,
    # 自动化构建用：不弹资源管理器。
    [switch]$NoOpen
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $Version) {
    $m = Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $m) { throw "Cargo.toml 里找不到 workspace version" }
    $Version = $m.Matches[0].Groups[1].Value
}

Write-Host "==> 构建 padada $Version (release)"
cargo build --release -p padada-app
if ($LASTEXITCODE -ne 0) { throw "cargo build 失败" }

$exe = Join-Path $root "target\release\padada.exe"
if (-not (Test-Path $exe)) { throw "找不到 $exe" }

$name = "padada-$Version-win64"
$outDir = Join-Path $root "dist\$name"
if (Test-Path $outDir) { Remove-Item $outDir -Recurse -Force }
New-Item -ItemType Directory -Path $outDir | Out-Null

Copy-Item $exe (Join-Path $outDir "padada.exe")
Copy-Item (Join-Path $root "tools\packaging\README.txt") (Join-Path $outDir "README.txt")
Copy-Item (Join-Path $root "tools\packaging\LICENSE.txt") (Join-Path $outDir "LICENSE.txt")

# 无 SmartScreen 的启动入口：cmd 用 CreateProcess 拉起 exe，不走 ShellExecute 的 App Rep。
$cmd = '@echo off' + "`r`n" + 'start "" "%~dp0padada.exe"' + "`r`n"
Set-Content -Path (Join-Path $outDir 'padada.cmd') -Value $cmd -Encoding ASCII

# 签名必须在算哈希之前：签名会改写 exe，哈希要覆盖最终产物。
if ($Sign) {
    & (Join-Path $PSScriptRoot "sign.ps1") -File (Join-Path $outDir "padada.exe")
} else {
    Write-Host "==> 未签名（需要时传 -Sign）"
}

$hash = (Get-FileHash (Join-Path $outDir "padada.exe") -Algorithm SHA256).Hash
Set-Content -Path (Join-Path $outDir "SHA256.txt") -Value "$hash  padada.exe" -Encoding ASCII

$zip = Join-Path $root "dist\$name.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $outDir "*") -DestinationPath $zip
$zipHash = (Get-FileHash $zip -Algorithm SHA256).Hash
Set-Content -Path "$zip.sha256" -Value "$zipHash  $name.zip" -Encoding ASCII

Write-Host ""
Write-Host "完成："
Get-ChildItem $outDir | ForEach-Object { Write-Host ("  {0,-14} {1,10:N0} bytes" -f $_.Name, $_.Length) }
Write-Host ("  zip            {0,10:N0} bytes" -f (Get-Item $zip).Length)
Write-Host "  sha256         $zipHash"

# 出包后直接把产物目录弹出来并选中 exe：用户不需要自己找路径。
if (-not $NoOpen) {
    Start-Process explorer.exe -ArgumentList ('/select,"' + (Join-Path $outDir "padada.exe") + '"')
}
