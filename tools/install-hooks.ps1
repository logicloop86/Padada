# 启用仓库内 Git 钩子（master 上禁止直接 commit）。
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
git config core.hooksPath .githooks
Write-Host "已启用 .githooks：master 上直接 git commit 会被拒绝。"
Write-Host "撤销：git config --unset core.hooksPath"
