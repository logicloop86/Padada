# 给 master 打开 GitHub 分支保护：只有指定账号能合并，必须 PR + Code Owner 评审 + CI 通过。
#
# 前置：
#   1) 仓库已推到 GitHub，且当前 gh 已登录（gh auth status）
#   2) CI 至少成功跑过一次，状态检查 "test" 才会出现
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File tools/protect-master.ps1
#   powershell ... -Repo logicloop86/padada -Branch master -Approvals 1 -Admin logicloop86
param(
    [string]$Repo = "",
    [string]$Branch = "master",
    [int]$Approvals = 1,
    [string]$Admin = "logicloop86"
)

$ErrorActionPreference = "Stop"

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    throw "找不到 gh（GitHub CLI）。安装后 gh auth login 再运行。"
}
if (-not (gh auth status 2>$null)) {
    throw "gh 未登录：先执行 gh auth login"
}
if (-not $Repo) {
    $Repo = gh repo view --json nameWithOwner -q .nameWithOwner
    if (-not $Repo) { throw "当前目录没有绑定 GitHub 远程仓库" }
}

$body = @{
    required_status_checks = @{
        strict   = $true
        contexts = @("test")
    }
    enforce_admins = $true
    required_pull_request_reviews = @{
        dismiss_stale_reviews           = $true
        require_code_owner_reviews      = $true
        required_approving_review_count = $Approvals
        require_last_push_approval      = $true
    }
    restrictions = @{
        users = @($Admin)
        teams = @()
        apps  = @()
    }
    allow_force_pushes              = $false
    allow_deletions                 = $false
    required_conversation_resolution = $true
} | ConvertTo-Json -Depth 8

Write-Host "==> 给 $Repo 的 $Branch 打开分支保护"
$body | gh api --method PUT "repos/$Repo/branches/$Branch/protection" --input - | Out-Null
if ($LASTEXITCODE -ne 0) { throw "设置失败（私有仓库需要 GitHub Pro/Team 才支持分支保护）" }

Write-Host "==> 当前保护规则："
gh api "repos/$Repo/branches/$Branch/protection" | ConvertFrom-Json | ConvertTo-Json -Depth 6
