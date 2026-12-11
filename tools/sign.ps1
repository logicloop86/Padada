# 给生产包 exe 签名（本机自签名证书，信任链只装在当前用户）。
#
# 证书由 tools/gen-signing-cert.ps1 生成；指纹存在 tools/padada-local-thumbprint.txt。
# 没有证书时只警告、不中断打包（SmartScreen 会拦，但包还能出）。
param(
    [string]$File = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not $File) { $File = Join-Path $root "dist\padada-0.1.0-win64\padada.exe" }

$thumbFile = Join-Path $PSScriptRoot "padada-local-thumbprint.txt"
if (-not (Test-Path $thumbFile)) {
    Write-Warning "没有本机签名证书（tools/padada-local-thumbprint.txt 不存在），跳过签名"
    return
}
$thumb = (Get-Content $thumbFile -Raw).Trim()
$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Thumbprint -eq $thumb }
if (-not $cert) {
    Write-Warning "证书 $thumb 不在 CurrentUser\My，跳过签名"
    return
}

Set-AuthenticodeSignature -FilePath $File -Certificate $cert -HashAlgorithm SHA256 | Out-Null
$sig = Get-AuthenticodeSignature $File
if ($sig.Status -ne 'Valid') {
    throw "签名校验失败：$($sig.StatusMessage)"
}
Write-Host "==> 已签名：$File（$($cert.Subject)）"
