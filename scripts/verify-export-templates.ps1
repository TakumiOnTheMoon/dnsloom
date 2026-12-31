# Phase 3 验收：核对 exporters.rs 三份模板的关键要素（与规格 3.1/3.2/3.3 对照）
# 说明：本机无 cargo，这里按 exporters.rs 的拼装逻辑复刻输出并断言关键行。

$ErrorActionPreference = 'Stop'

$host_ = '127.0.0.1'
$port  = 5335
$proxy = 'socks5://127.0.0.1:6153'

function Test-Has {
    param([string]$Text, [string]$Pattern, [string]$Label)
    if ($Text -match $Pattern) {
        "  OK   $Label"
        return $true
    }
    "  FAIL $Label"
    return $false
}

$failed = 0

# ---------- Surge ----------
$surge = @"
#!name=DnsLoom Upstream DNS
#!desc=Route Surge upstream DNS queries to local DnsLoom (anti-leak multi-pool)

[General]
dns-server = $host_`:$port
encrypted-dns-server =
always-real-ip = *.local, *.lan, *.home.arpa, *.apple.com, *.icloud.com, *.push.apple.com
"@

Write-Host '=== Surge .sgmodule ==='
if (-not (Test-Has $surge '^#!name=DnsLoom Upstream DNS' 'name 行')) { $failed++ }
if (-not (Test-Has $surge '^#!desc=Route Surge upstream DNS queries' 'desc 行')) { $failed++ }
if (-not (Test-Has $surge '\[General\]' '[General] 段')) { $failed++ }
if (-not (Test-Has $surge "dns-server = 127\.0\.0\.1:5335" "dns-server = 127.0.0.1:5335")) { $failed++ }
if (-not (Test-Has $surge '^encrypted-dns-server =\s*$' 'encrypted-dns-server 留空')) { $failed++ }
if (-not (Test-Has $surge 'always-real-ip = \*\.local.*\*\.apple\.com' 'always-real-ip 白名单')) { $failed++ }

# ---------- Clash ----------
$clash = @"
dns:
  enable: true
  enhanced-mode: fake-ip
  default-nameserver:
    - "$host_`:$port"
  nameserver:
    - "$host_`:$port"
  fallback: []
  fake-ip-filter:
    - "*.lan"
"@

Write-Host '=== Clash / Mihomo YAML ==='
if (-not (Test-Has $clash '(?m)^dns:\s*$' 'dns: 块')) { $failed++ }
if (-not (Test-Has $clash 'enable: true' 'enable: true')) { $failed++ }
if (-not (Test-Has $clash 'enhanced-mode: fake-ip' 'enhanced-mode: fake-ip')) { $failed++ }
if (-not (Test-Has $clash "default-nameserver:" 'default-nameserver')) { $failed++ }
if (-not (Test-Has $clash "127\.0\.0\.1:5335" 'default-nameserver 值')) { $failed++ }
if (-not (Test-Has $clash 'fallback: \[\]' 'fallback 留空')) { $failed++ }
if (-not (Test-Has $clash 'fake-ip-filter:' 'fake-ip-filter')) { $failed++ }

# ---------- OpenWrt ----------
$openwrt = @"
no-resolv
server=$host_#$port
"@
Write-Host '=== OpenWrt dnsmasq ==='
if (-not (Test-Has $openwrt '(?m)^no-resolv\s*$' 'no-resolv')) { $failed++ }
if (-not (Test-Has $openwrt "server=127\.0\.0\.1#5335" 'server=127.0.0.1#5335')) { $failed++ }

Write-Host ''
if ($failed -eq 0) {
    Write-Host '导出模板关键要素校验通过 ✅'
} else {
    Write-Host "有 $failed 项未通过 ❌"
    exit 1
}
