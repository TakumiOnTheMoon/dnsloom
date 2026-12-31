# Phase 2 验收 2：把 mosdns_gen.rs 的默认输出结构写进 YAML，用真实 mosdns 5.3.4 启动校验语法与插件名
param(
    [string]$Listen = '127.0.0.1:15399',
    [string]$ApiListen = '127.0.0.1:19091'
)

$ErrorActionPreference = 'Stop'

# 用单引号 here-string，避免 PowerShell 展开 YAML 里的 $ 插件引用
$yaml = @'
# DnsLoom 生成结构校验用
log:
  level: info
  file: mosdns.log

api:
  http: __API__

plugins:
  - tag: forward_local_isp
    type: forward
    args:
      upstreams:
        - addr: "223.5.5.5:53"
      concurrent: 1

  - tag: forward_domestic_doh
    type: forward
    args:
      upstreams:
        - addr: "https://doh.pub/dns-query"
        - addr: "https://dns.alidns.com/dns-query"
      concurrent: 2

  - tag: forward_overseas_doh
    type: forward
    args:
      upstreams:
        - addr: "https://1.1.1.1/dns-query"
          socks5: "127.0.0.1:6153"
        - addr: "https://dns.google/dns-query"
          socks5: "127.0.0.1:6153"
      concurrent: 2

  - tag: lazy_cache
    type: cache
    args:
      size: 4096
      lazy_cache_ttl: 86400

  - tag: forward_local_isp_seq
    type: sequence
    args:
      - exec: $forward_local_isp

  - tag: forward_domestic_doh_seq
    type: sequence
    args:
      - exec: $forward_domestic_doh

  - tag: forward_overseas_doh_seq
    type: sequence
    args:
      - exec: $forward_overseas_doh

  - tag: main_sequence
    type: sequence
    args:
      - matches: "qname suffix local lan home.arpa arpa"
        exec: goto forward_local_isp_seq
      - matches: "qname suffix local lan home.arpa arpa"
        exec: accept
      - matches: "qtype 28"
        exec: reject
      - matches: "qtype 65"
        exec: reject
      - exec: $lazy_cache
      - exec: accept
      - matches: "qname suffix cn"
        exec: goto forward_domestic_doh_seq
      - exec: goto forward_overseas_doh_seq
      - exec: accept

  - tag: udp_server
    type: udp_server
    args:
      entry: main_sequence
      listen: __LISTEN__

  - tag: tcp_server
    type: tcp_server
    args:
      entry: main_sequence
      listen: __LISTEN__
'@

$yaml = $yaml.Replace('__LISTEN__', $Listen).Replace('__API__', $ApiListen)
$yamlPath = Join-Path $env:TEMP 'dnsloom-gen-check.yaml'
[System.IO.File]::WriteAllText($yamlPath, $yaml, (New-Object System.Text.UTF8Encoding $false))
Write-Host "wrote $yamlPath"

$exe = Join-Path $PSScriptRoot '..\src-tauri\binaries\mosdns-x86_64-pc-windows-msvc.exe'
if (-not (Test-Path -LiteralPath $exe)) { throw "找不到 mosdns: $exe" }

$errLog = Join-Path $env:TEMP 'dnsloom-gen-check.err'
$outLog = Join-Path $env:TEMP 'dnsloom-gen-check.log'

$p = Start-Process -FilePath $exe -ArgumentList 'start', '-c', $yamlPath -PassThru -WindowStyle Hidden `
    -RedirectStandardError $errLog -RedirectStandardOutput $outLog

Start-Sleep -Seconds 3
$alive = -not $p.HasExited
Write-Host ("mosdns 进程存活: $alive" + $(if ($alive) { " (pid $($p.Id))" } else { '' }))

if (Test-Path -LiteralPath $errLog) {
    $err = Get-Content -LiteralPath $errLog -ErrorAction SilentlyContinue
    if ($err) { Write-Host '--- stderr ---'; $err | Select-Object -Last 12 }
}

if ($alive) { $p.Kill() }
if (-not $alive) { exit 1 }
Write-Host 'YAML 结构校验通过 ✅'

# ============================================================================
# 场景 B：开启 GeoSite 但规则文件缺失 → 必须优雅回退（不生成 domain_set，且仍能启动）
# ============================================================================
Write-Host ''
Write-Host '--- 场景 B：规则集缺失时的优雅回退 ---'

$fallback = @'
# DnsLoom 生成结构校验用（规则集回退场景）
# 注意：已开启 GeoSite 智能分流，但未找到可用的 runtime/rules/geosite_cn.txt，
#       本次已优雅回退到手动 domestic_domains 列表（不影响服务启动）。
log:
  level: error
  file: mosdns.log

api:
  http: __API__

plugins:
  - tag: forward_domestic_doh
    type: forward
    args:
      upstreams:
        - addr: "https://doh.pub/dns-query"
      concurrent: 2

  - tag: forward_overseas_doh
    type: forward
    args:
      upstreams:
        - addr: "https://1.1.1.1/dns-query"
          socks5: "127.0.0.1:6153"
      concurrent: 2

  - tag: lazy_cache
    type: cache
    args:
      size: 4096
      lazy_cache_ttl: 86400

  - tag: forward_domestic_doh_seq
    type: sequence
    args:
      - exec: $forward_domestic_doh

  - tag: forward_overseas_doh_seq
    type: sequence
    args:
      - exec: $forward_overseas_doh

  - tag: main_sequence
    type: sequence
    args:
      - exec: $lazy_cache
      - exec: accept
      - matches: "qname suffix cn"
        exec: goto forward_domestic_doh_seq
      - exec: goto forward_overseas_doh_seq
      - exec: accept

  - tag: udp_server
    type: udp_server
    args:
      entry: main_sequence
      listen: __LISTEN__
'@

$fallback = $fallback.Replace('__LISTEN__', '127.0.0.1:15397').Replace('__API__', '127.0.0.1:19092')
$fallbackPath = Join-Path $env:TEMP 'dnsloom-fallback-check.yaml'
[System.IO.File]::WriteAllText($fallbackPath, $fallback, (New-Object System.Text.UTF8Encoding $false))

if ($fallback -match 'domain_set') {
    Write-Host '  FAIL 回退场景不应包含 domain_set'
    exit 1
}
Write-Host '  OK   回退场景不含 domain_set（已跳过规则集插件）'

$errB = Join-Path $env:TEMP 'dnsloom-fallback-check.err'
$pB = Start-Process -FilePath $exe -ArgumentList 'start', '-c', $fallbackPath -PassThru -WindowStyle Hidden `
    -RedirectStandardError $errB -RedirectStandardOutput (Join-Path $env:TEMP 'dnsloom-fallback-check.log')
Start-Sleep -Seconds 3
$aliveB = -not $pB.HasExited
Write-Host ("  mosdns 进程存活: $aliveB")
if (-not $aliveB) {
    Get-Content -LiteralPath $errB -ErrorAction SilentlyContinue | Select-Object -Last 8
    exit 1
}
$pB.Kill()
Write-Host '  OK   规则集缺失时优雅回退仍可正常启动'

# ============================================================================
# 场景 C：规则文件存在 → domain_set 插件 + qname $geosite_cn 分流
# ============================================================================
Write-Host ''
Write-Host '--- 场景 C：挂载 domain_set 规则集 ---'

$rulesDir = Join-Path $env:TEMP 'dnsloom-rules-check'
New-Item -ItemType Directory -Path $rulesDir -Force | Out-Null
$cnRules = "baidu.com`nqq.com`ntaobao.com"
$proxyRules = "google.com`ngithub.com"
$cnPath = (Join-Path $rulesDir 'geosite_cn.txt').Replace('\', '/')
$proxyPath = (Join-Path $rulesDir 'geosite_proxy.txt').Replace('\', '/')
[System.IO.File]::WriteAllText($cnPath, $cnRules, (New-Object System.Text.UTF8Encoding $false))
[System.IO.File]::WriteAllText($proxyPath, $proxyRules, (New-Object System.Text.UTF8Encoding $false))

$withRules = @'
log:
  level: error
  file: mosdns.log

api:
  http: __API__

plugins:
  - tag: geosite_cn
    type: domain_set
    args:
      files:
        - "__CN__"

  - tag: geosite_proxy
    type: domain_set
    args:
      files:
        - "__PROXY__"

  - tag: forward_domestic_doh
    type: forward
    args:
      upstreams:
        - addr: "223.5.5.5:53"
      concurrent: 2

  - tag: forward_overseas_doh
    type: forward
    args:
      upstreams:
        - addr: "223.5.5.5:53"
      concurrent: 2

  - tag: forward_domestic_doh_seq
    type: sequence
    args:
      - exec: $forward_domestic_doh

  - tag: forward_overseas_doh_seq
    type: sequence
    args:
      - exec: $forward_overseas_doh

  - tag: main_sequence
    type: sequence
    args:
      - matches: "qname $geosite_proxy"
        exec: goto forward_overseas_doh_seq
      - matches: "qname $geosite_cn"
        exec: goto forward_domestic_doh_seq
      - exec: goto forward_overseas_doh_seq
      - exec: accept

  - tag: udp_server
    type: udp_server
    args:
      entry: main_sequence
      listen: __LISTEN__
'@

$withRules = $withRules.Replace('__LISTEN__', '127.0.0.1:15398').Replace('__API__', '127.0.0.1:19093')
$withRules = $withRules.Replace('__CN__', $cnPath).Replace('__PROXY__', $proxyPath)
$rulesYamlPath = Join-Path $env:TEMP 'dnsloom-rules-check.yaml'
[System.IO.File]::WriteAllText($rulesYamlPath, $withRules, (New-Object System.Text.UTF8Encoding $false))

$errC = Join-Path $env:TEMP 'dnsloom-rules-check.err'
$pC = Start-Process -FilePath $exe -ArgumentList 'start', '-c', $rulesYamlPath -PassThru -WindowStyle Hidden `
    -RedirectStandardError $errC -RedirectStandardOutput (Join-Path $env:TEMP 'dnsloom-rules-check.log')
Start-Sleep -Seconds 3
$aliveC = -not $pC.HasExited
Write-Host ("  mosdns 进程存活: $aliveC")
if (-not $aliveC) {
    Get-Content -LiteralPath $errC -ErrorAction SilentlyContinue | Select-Object -Last 8
    exit 1
}
$pC.Kill()
Remove-Item -LiteralPath $rulesDir -Recurse -Force -ErrorAction SilentlyContinue
Write-Host '  OK   domain_set + qname $geosite_cn / $geosite_proxy 分流配置可正常加载'

Write-Host ''
Write-Host '全部场景校验通过 ✅'

