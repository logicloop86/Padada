param(
    [Parameter(Mandatory=$true)][string]$Version,
    [Parameter(Mandatory=$true)][string]$GiteeAssetUrl,
    [Parameter(Mandatory=$true)][string]$GitHubAssetUrl,
    [string]$Notes = "",
    [string]$MacGiteeAssetUrl = "",
    [string]$MacGitHubAssetUrl = "",
    [string]$MacAssetPath = "",
    [Parameter(Mandatory=$true)][string]$SigningKey,
    [switch]$NoOpen,
    # 追加在末尾，避免改变既有参数的位置绑定。
    [ValidateSet("x86_64", "arm64", "universal")]
    [string]$MacArch = "x86_64"
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

& (Join-Path $PSScriptRoot "package.ps1") -Version $Version -NoOpen:$NoOpen
$zip = Join-Path $root "dist\padada-$Version-win64.zip"
if (-not (Test-Path $zip)) { throw "missing $zip" }
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
$size = (Get-Item $zip).Length
$assets = [ordered]@{
    "windows-x64" = [ordered]@{
        urls = @($GiteeAssetUrl, $GitHubAssetUrl)
        sha256 = $hash
        size = $size
    }
}
if ($MacGiteeAssetUrl -or $MacGitHubAssetUrl -or $MacAssetPath) {
    if (-not ($MacGiteeAssetUrl -and $MacGitHubAssetUrl -and $MacAssetPath)) {
        throw "macOS asset requires -MacGiteeAssetUrl, -MacGitHubAssetUrl and -MacAssetPath"
    }
    if (-not (Test-Path $MacAssetPath)) { throw "missing $MacAssetPath" }
    $macHash = (Get-FileHash $MacAssetPath -Algorithm SHA256).Hash.ToLower()
    $macSize = (Get-Item $MacAssetPath).Length
    $macKey = "macos-$MacArch"
    $assets[$macKey] = [ordered]@{
        urls = @($MacGiteeAssetUrl, $MacGitHubAssetUrl)
        sha256 = $macHash
        size = $macSize
    }
    Write-Host "mac asset: $MacAssetPath ($macKey) sha256: $macHash ($macSize bytes)"
}
$json = [ordered]@{
    version = $Version
    pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    notes = $Notes
    assets = $assets
}
$out = Join-Path $root "updates\latest.json"
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
$json | ConvertTo-Json -Depth 6 | Set-Content -Path $out -Encoding UTF8
python (Join-Path $PSScriptRoot "sign_update.py") $out $SigningKey
if ($LASTEXITCODE -ne 0) { throw "sign_update failed" }
cargo run -q -p padada-core --example verify_update -- $out
if ($LASTEXITCODE -ne 0) { throw "manifest signature verify failed" }
Write-Host "zip: $zip"
Write-Host "sha256: $hash ($size bytes)"
Write-Host "feed: $out"
