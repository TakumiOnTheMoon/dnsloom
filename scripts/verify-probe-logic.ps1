# 用 PowerShell 复刻 probe.rs 的报文构造（等价逻辑），验证 A/AAAA/HTTPS 三种查询都能被 mosdns 应答
param([int]$Port = 15390)

$ErrorActionPreference = 'Stop'

$yaml = @'
log:
  level: error
plugins:
  - tag: fwd
    type: forward
    args:
      upstreams:
        - addr: 223.5.5.5:53
  - tag: main_seq
    type: sequence
    args:
      - matches: "qtype 28"
        exec: reject
      - exec: $fwd
  - tag: udp_server
    type: udp_server
    args:
      entry: main_seq
      listen: 127.0.0.1:__PORT__
'@
$yaml = $yaml.Replace('__PORT__', "$Port")
$cfgPath = Join-Path $env:TEMP 'dnsloom-probe-check.yaml'
[System.IO.File]::WriteAllText($cfgPath, $yaml, (New-Object System.Text.UTF8Encoding $false))

$exe = Join-Path $PSScriptRoot '..\src-tauri\binaries\mosdns-x86_64-pc-windows-msvc.exe'
$errLog = Join-Path $env:TEMP 'dnsloom-probe-check.err'
$p = Start-Process -FilePath $exe -ArgumentList 'start','-c',$cfgPath -PassThru -WindowStyle Hidden -RedirectStandardError $errLog
Start-Sleep -Seconds 3

function Send-DnsQuery {
    param([int]$Port, [string]$QName, [int]$QType)
    $labelBytes = [System.Collections.Generic.List[byte]]::new()
    $labelBytes.AddRange([byte[]]@(0x44,0x4c, 0x01,0x00, 0x00,0x01, 0x00,0x00, 0x00,0x00, 0x00,0x00))
    foreach ($l in $QName.Split('.')) {
        $labelBytes.Add([byte]$l.Length)
        $labelBytes.AddRange([System.Text.Encoding]::ASCII.GetBytes($l))
    }
    $labelBytes.Add(0)
    $labelBytes.AddRange([byte[]]@(([byte](($QType -shr 8) -band 0xFF)), ([byte]($QType -band 0xFF)), 0x00, 0x01))

    $u = New-Object System.Net.Sockets.UdpClient
    $u.Client.ReceiveTimeout = 2500
    $u.Connect('127.0.0.1', $Port)
    try {
        [void]$u.Send($labelBytes.ToArray(), $labelBytes.Count)
        $ep = New-Object System.Net.IPEndPoint ([System.Net.IPAddress]::Any, 0)
        $r = $u.Receive([ref]$ep)
        $rcode = $r[3] -band 0x0F
        $ancount = ([int]$r[6] -shl 8) -bor [int]$r[7]
        return [pscustomobject]@{ ok = $true; rcode = $rcode; ancount = $ancount; len = $r.Length }
    } catch {
        return [pscustomobject]@{ ok = $false; rcode = -1; ancount = 0; len = 0 }
    } finally {
        $u.Dispose()
    }
}

$results = @(
    [pscustomobject]@{ Name = 'A   example.com';    Q = 'example.com';     T = 1  },
    [pscustomobject]@{ Name = 'AAAA example.com';   Q = 'example.com';     T = 28 },
    [pscustomobject]@{ Name = 'HTTPS apple.com';    Q = 'www.apple.com';   T = 65 }
)

$pass = 0
foreach ($r in $results) {
    $res = Send-DnsQuery -Port $Port -QName $r.Q -QType $r.T
    if ($res.ok) {
        Write-Host ("  {0,-22} rcode={1} ancount={2} bytes={3}" -f $r.Name, $res.rcode, $res.ancount, $res.len)
        if ($r.T -eq 28) {
            # AAAA 被 main_seq 拒绝，预期 rcode=5 REFUSED 且 ancount=0
            if ($res.rcode -eq 5 -and $res.ancount -eq 0) { $pass++ }
        } else {
            if ($res.rcode -eq 0 -and $res.ancount -ge 1) { $pass++ }
        }
    } else {
        Write-Host ("  {0,-22} TIMEOUT / NO RESPONSE" -f $r.Name)
    }
}

if (-not $p.HasExited) { $p.Kill() }
Remove-Item -LiteralPath $cfgPath, $errLog -Force -ErrorAction SilentlyContinue

if ($pass -eq $results.Count) {
    Write-Host "探针报文构造与 mosdns 应答解析均符合预期 ✅ ($pass/$($results.Count))"
} else {
    Write-Host "有 $($results.Count - $pass) 项不符 ❌"
    exit 1
}
