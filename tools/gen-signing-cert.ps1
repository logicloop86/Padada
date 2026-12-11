# 生成并信任本机代码签名证书（只影响当前用户）。
#
# 结构：自签名根 CA（10 年）→ 代码签名叶子证书（5 年）。
# 根证书装进 CurrentUser\Root 与 CurrentUser\TrustedPublisher，SmartScreen 才会认。
# 重跑会重建一套；已签名的旧 exe 需要重新签名。
$ErrorActionPreference = "Stop"
$tools = $PSScriptRoot

foreach ($s in 'My','TrustedPublisher') {
    Get-ChildItem ("Cert:\CurrentUser\" + $s) | Where-Object { $_.Subject -like '*padada local*' } | Remove-Item -Force -ErrorAction SilentlyContinue
}
Get-ChildItem Cert:\CurrentUser\Root | Where-Object { $_.Subject -like '*padada local*' } | ForEach-Object { certutil -user -delstore Root $_.Thumbprint 2>&1 | Out-Null }

$root = New-SelfSignedCertificate -Type Custom -Subject 'CN=padada local root' -FriendlyName 'padada local root CA' -KeyUsage CertSign,CRLSign,DigitalSignature -KeyExportPolicy Exportable -CertStoreLocation 'Cert:\CurrentUser\My' -NotAfter (Get-Date).AddYears(10) -TextExtension @('2.5.29.19={critical}{text}ca=1')

$leaf = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=padada local build' -FriendlyName 'padada local code signing' -Signer $root -CertStoreLocation 'Cert:\CurrentUser\My' -NotAfter (Get-Date).AddYears(5)

$cer = Join-Path $tools 'padada-local-root.cer'
Export-Certificate -Cert $root -FilePath $cer -Force | Out-Null
certutil -user -addstore Root $cer | Out-Null
certutil -user -addstore TrustedPublisher $cer | Out-Null

# 叶子证书也放进 TrustedPublisher：SmartScreen / Authenticode 认的是“发布者”这一层。
$leafCer = Join-Path $tools 'padada-local-leaf.cer'
Export-Certificate -Cert $leaf -FilePath $leafCer -Force | Out-Null
certutil -user -addstore TrustedPublisher $leafCer | Out-Null

Set-Content (Join-Path $tools 'padada-local-thumbprint.txt') $leaf.Thumbprint -Encoding ASCII
Set-Content (Join-Path $tools 'padada-local-root-thumbprint.txt') $root.Thumbprint -Encoding ASCII
Write-Host "root=$($root.Thumbprint) leaf=$($leaf.Thumbprint)"
