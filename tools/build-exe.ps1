# Build release and update dist\padada.exe; no zip packaging.
# Usage: powershell -ExecutionPolicy Bypass -File tools/build-exe.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
Get-Process padada -ErrorAction SilentlyContinue | Stop-Process -Force
cargo build --release -p padada-app
New-Item -ItemType Directory -Force -Path (Join-Path $root 'dist') | Out-Null
Copy-Item (Join-Path $root 'target\release\padada.exe') (Join-Path $root 'dist\padada.exe') -Force
explorer.exe (Join-Path $root 'dist')
Write-Host "dist\padada.exe updated; folder opened."
