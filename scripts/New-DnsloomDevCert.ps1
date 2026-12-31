<#
.SYNOPSIS
  为 dnsloom 工程生成本地开发/调试用自签 SSL 凭据（仅本机使用，不提交仓库）。

.DESCRIPTION
  生成 RSA-2048 自签 X.509 v3 证书（SHA-256 签名、397 天有效期），带 SAN（域名 + IP）
  与 serverAuth / clientAuth 扩展用途。私钥以 PKCS#8 加密 PEM 形式导出（AES-256-CBC）。
  生成物默认写入 <仓库根>/certs/，该目录已在 .gitignore 中忽略。

.PARAMETER Domains
  证书 SAN 中的 DNS 名称，可多个，默认 dnsloom.local；加了 -GithubUser 会自动追加
  对应的 github.io 站点域名。

.PARAMETER IpAddresses
  证书 SAN 中的 IP 地址，默认 127.0.0.1。

.PARAMETER GithubUser
  GitHub 用户名，用于追加 <user>.github.io 域名。

.PARAMETER Passphrase
  私钥口令，默认 dnsloom-local；用 -NoKeyPassword 输出明文私钥。

.PARAMETER OutDir
  输出目录，默认 <仓库根>/certs。

.EXAMPLE
  pwsh -NoProfile -File scripts/New-DnsloomDevCert.ps1 -GithubUser TakumiOnTheMoon
  产出 certs/dnsloom-localhost.crt / certs/dnsloom-localhost.key / certs/info.json
#>
[CmdletBinding()]
param(
    [string[]]$Domains = @('dnsloom.local'),

    [string[]]$IpAddresses = @('127.0.0.1'),

    [string]$GithubUser = 'TakumiOnTheMoon',

    [string]$Passphrase = 'dnsloom-local',

    [string]$OutDir,

    [int]$RsaKeySize = 2048,

    [int]$LifetimeDays = 397,

    [switch]$NoKeyPassword
)

$ErrorActionPreference = 'Stop'

# pwsh -File 传参时 "a,b" 会被当作单个字符串，这里统一做逗号/空白拆分，支持 -Domains "a,b" 与 a b 两种写法
function ConvertTo-NameList {
    param([string[]]$Values)
    $result = [System.Collections.Generic.List[string]]::new()
    foreach ($v in $Values) {
        if (-not $v) { continue }
        foreach ($part in ($v -split '[,\s]+')) {
            $trimmed = $part.Trim()
            if ($trimmed -and ($result -notcontains $trimmed)) { $result.Add($trimmed) }
        }
    }
    return $result
}

$Domains = ConvertTo-NameList -Values $Domains
$IpAddresses = ConvertTo-NameList -Values $IpAddresses

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
if (-not $OutDir) { $OutDir = Join-Path $repoRoot 'certs' }
if (-not (Test-Path -LiteralPath $OutDir)) {
    New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
}

# 组装 SAN：显式域名 + GitHub Pages 站点域名
$dnsNames = [System.Collections.Generic.List[string]]::new()
foreach ($d in $Domains) { if ($d) { $dnsNames.Add($d) } }

if ($GithubUser) {
    $pagesHost = "$($GithubUser.ToLowerInvariant()).github.io"
    if ($dnsNames -notcontains $pagesHost) { $dnsNames.Add($pagesHost) }
}

$primary = $dnsNames[0]
$subject = "CN=$primary"

# 随机序列号（最高位清零，避免被当成负数序列号）
$serial = [System.Security.Cryptography.RandomNumberGenerator]::GetBytes(16)
$serial[0] = ($serial[0] -band 0x7F) -bor 0x40

$rsa = [System.Security.Cryptography.RSA]::Create($RsaKeySize)

$request = [System.Security.Cryptography.X509Certificates.CertificateRequest]::new(
    'CN=' + $primary,
    $rsa,
    [System.Security.Cryptography.HashAlgorithmName]::SHA256,
    [System.Security.Cryptography.RSASignaturePadding]::Pkcs1)

$usageFlags = [System.Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature -bor `
    [System.Security.Cryptography.X509Certificates.X509KeyUsageFlags]::KeyEncipherment
$request.CertificateExtensions.Add(
    (New-Object System.Security.Cryptography.X509Certificates.X509KeyUsageExtension $usageFlags, $true))

$sanBuilder = New-Object System.Security.Cryptography.X509Certificates.SubjectAlternativeNameBuilder
foreach ($name in $dnsNames) { $sanBuilder.AddDnsName($name) }
foreach ($ip in $IpAddresses) {
    if (-not $ip) { continue }
    $sanBuilder.AddIpAddress([System.Net.IPAddress]::Parse($ip))
}
$request.CertificateExtensions.Add($sanBuilder.Build())

$eku = New-Object System.Security.Cryptography.OidCollection
[void]$eku.Add((New-Object System.Security.Cryptography.Oid '1.3.6.1.5.5.7.3.1'))  # serverAuth
[void]$eku.Add((New-Object System.Security.Cryptography.Oid '1.3.6.1.5.5.7.3.2'))  # clientAuth
$request.CertificateExtensions.Add(
    (New-Object System.Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension $eku, $false))

$request.CertificateExtensions.Add(
    (New-Object System.Security.Cryptography.X509Certificates.X509BasicConstraintsExtension $false, $false, 0, $false))

$request.CertificateExtensions.Add(
    (New-Object System.Security.Cryptography.X509Certificates.X509SubjectKeyIdentifierExtension $request.PublicKey, $false))

$now = [System.DateTimeOffset]::UtcNow
$cert = $request.CreateSelfSigned($now.AddDays(-1), $now.AddDays($LifetimeDays))

$certPem = "-----BEGIN CERTIFICATE-----`n" +
    [Convert]::ToBase64String($cert.RawData, [System.Base64FormattingOptions]::InsertLineBreaks) +
    "`n-----END CERTIFICATE-----`n"

if ($NoKeyPassword) {
    $keyPem = $rsa.ExportPkcs8PrivateKeyPem()
    $keyProtection = 'none (明文 PKCS#8，仅限本机临时使用)'
} else {
    $pbe = New-Object System.Security.Cryptography.PbeParameters(
        [System.Security.Cryptography.PbeEncryptionAlgorithm]::Aes256Cbc,
        [System.Security.Cryptography.HashAlgorithmName]::SHA256,
        100000)
    $keyPem = $rsa.ExportEncryptedPkcs8PrivateKeyPem($Passphrase, $pbe)
    $keyProtection = 'AES-256-CBC (PBKDF2-SHA256, 100000 次迭代)'
}

$baseName = 'dnsloom-localhost'
$certPath = Join-Path $OutDir "$baseName.crt"
$keyPath = Join-Path $OutDir "$baseName.key"
$infoPath = Join-Path $OutDir 'info.json'

$utf8NoBom = New-Object System.Text.UTF8Encoding $false
[System.IO.File]::WriteAllText($certPath, $certPem, $utf8NoBom)
[System.IO.File]::WriteAllText($keyPath, $keyPem, $utf8NoBom)

$info = [ordered]@{
    subject       = $cert.Subject
    thumbprint    = $cert.Thumbprint
    serial        = $cert.SerialNumber
    notBefore     = $cert.NotBefore.ToUniversalTime().ToString('yyyy-MM-dd HH:mm:ss') + ' UTC'
    notAfter      = $cert.NotAfter.ToUniversalTime().ToString('yyyy-MM-dd HH:mm:ss') + ' UTC'
    rsaKeySize    = $RsaKeySize
    signature     = 'sha256WithRSAEncryption'
    dnsNames      = @($dnsNames)
    ipAddresses   = @($IpAddresses)
    keyProtection = $keyProtection
    certificate   = $certPath
    privateKey    = $keyPath
    createdAt     = $now.ToString('yyyy-MM-dd HH:mm:ss') + ' UTC'
}
[System.IO.File]::WriteAllText($infoPath, ($info | ConvertTo-Json -Depth 4), $utf8NoBom)

Write-Host '=== dnsloom 本地 SSL 凭据生成完成 ===' -ForegroundColor Green
Write-Host ("证书    : {0}" -f $certPath)
Write-Host ("私钥    : {0}" -f $keyPath)
Write-Host ("元信息  : {0}" -f $infoPath)
Write-Host ("Subject : {0}" -f $cert.Subject)
Write-Host ("SAN 域名: {0}" -f ($dnsNames -join ', '))
Write-Host ("SAN IP  : {0}" -f ($IpAddresses -join ', '))
Write-Host ("有效期  : {0} ~ {1}" -f $info.notBefore, $info.notAfter)
Write-Host ("指纹    : {0}" -f $cert.Thumbprint)
Write-Host ("私钥保护: {0}" -f $keyProtection)
if (-not $NoKeyPassword) {
    Write-Host ''
    Write-Host ("私钥口令: {0}" -f $Passphrase) -ForegroundColor Yellow
    Write-Host '注意：certs/ 已在 .gitignore 中忽略，请不要提交或外传。' -ForegroundColor Yellow
}
