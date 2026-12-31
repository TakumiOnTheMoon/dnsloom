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
