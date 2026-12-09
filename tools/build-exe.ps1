# 构建 release 并更新 dist\padada.exe，不开 zip、不打包。
# 用法：powershell -ExecutionPolicy Bypass -File tools/build-exe.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Get-Process padada -ErrorAction SilentlyContinue | Stop-Process -Force
cargo build --release -p padada-app
New-Item -ItemType Directory -Force -Path (Join-Path $root 'dist') | Out-Null
Copy-Item (Join-Path $root 'target\release\padada.exe') (Join-Path $root 'dist\padada.exe') -Force
explorer.exe (Join-Path $root 'dist')
Write-Host "已更新 dist\padada.exe，并打开目录。"
