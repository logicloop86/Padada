param(
    [Parameter(Mandatory=$true)][string]$Version,
    [Parameter(Mandatory=$true)][string]$GiteeAssetUrl,
    [Parameter(Mandatory=$true)][string]$GitHubAssetUrl,
    [string]$Notes = "",
    [Parameter(Mandatory=$true)][string]$SigningKey,
    [switch]$NoOpen
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

& (Join-Path $PSScriptRoot "package.ps1") -Version $Version -NoOpen:$NoOpen
$zip = Join-Path $root "dist\padada-$Version-win64.zip"
if (-not (Test-Path $zip)) { throw "missing $zip" }
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
$size = (Get-Item $zip).Length
$json = [ordered]@{
    version = $Version
    pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    notes = $Notes
    assets = [ordered]@{
        "windows-x64" = [ordered]@{
            urls = @($GiteeAssetUrl, $GitHubAssetUrl)
            sha256 = $hash
            size = $size
        }
    }
}
$out = Join-Path $root "updates\latest.json"
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
$json | ConvertTo-Json -Depth 6 | Set-Content -Path $out -Encoding UTF8
python (Join-Path $PSScriptRoot "sign_update.py") $out $SigningKey
if ($LASTEXITCODE -ne 0) { throw "sign_update failed" }
Write-Host "zip: $zip"
Write-Host "sha256: $hash ($size bytes)"
Write-Host "feed: $out"
