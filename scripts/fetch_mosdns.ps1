<#
.SYNOPSIS
  拉取 MosDNS sidecar 二进制到 src-tauri/binaries/（Windows x64）。

.DESCRIPTION
  从 GitHub Releases（IrineSistiana/mosdns）下载官方 zip，解压出 mosdns.exe，
  并按 Tauri v2 externalBin 约定重命名为 mosdns-<target-triple>.exe。

.PARAMETER Version
  版本号，默认 v5.3.4（当前最新稳定版）。

.PARAMETER Proxy
  可选，本地代理地址，如 http://127.0.0.1:1080 或 127.0.0.1:1080（两种写法都支持）。
  curl 路径会自动改用 socks5h:// 连接。

.PARAMETER OutDir
  输出目录，默认 <仓库根>/src-tauri/binaries。

.EXAMPLE
  pwsh -NoProfile -File scripts/fetch_mosdns.ps1
  # 产出 src-tauri/binaries/mosdns-x86_64-pc-windows-msvc.exe
#>
[CmdletBinding()]
param(
    [string]$Version = 'v5.3.4',
    [string]$Proxy = '',
    [string]$OutDir
)

$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
if (-not $OutDir) { $OutDir = Join-Path $repoRoot 'src-tauri/binaries' }
if (-not (Test-Path -LiteralPath $OutDir)) {
    New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
}

# Windows x64 资产名（已核对 v5.3.4 release 资产列表）
$asset = 'mosdns-windows-amd64.zip'
$url = "https://github.com/IrineSistiana/mosdns/releases/download/$Version/$asset"
$tmpDir = Join-Path $env:TEMP ("dnsloom-mosdns-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmpDir -Force | Out-Null

try {
    $zipPath = Join-Path $tmpDir $asset

    # 优先用系统自带 curl（对 SOCKS/断点重试支持更好）；失败再回退到 Invoke-WebRequest
    $curl = Get-Command curl.exe -ErrorAction SilentlyContinue

    # 直连 GitHub Release CDN 常常不可达（尤其走代理时），这里准备一个镜像回退
    $urls = @($url, "https://ghproxy.net/$url")

    $downloaded = $false
    $lastError = ''
    foreach ($u in $urls) {
        Write-Host "下载 $u"
        try {
            if ($curl) {
                $curlArgs = @('-sS', '-fL', '--connect-timeout', '15', '--retry', '1', '--retry-delay', '2', '-o', $zipPath, '--max-time', '300')
                if ($Proxy) {
                    $p = $Proxy -replace '^https?://', ''
                    $curlArgs = @('-x', "socks5h://$p") + $curlArgs
                }
                $curlArgs += $u
                & $curl.Source @curlArgs
                if ($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath $zipPath)) { $downloaded = $true; break }
                $lastError = "curl exit $LASTEXITCODE"
            }
            else {
                $args = @{ Uri = $u; OutFile = $zipPath; UseBasicParsing = $true; TimeoutSec = 300 }
                if ($Proxy) { $args['Proxy'] = $Proxy }
                Invoke-WebRequest @args
                if (Test-Path -LiteralPath $zipPath) { $downloaded = $true; break }
            }
        }
        catch {
            $lastError = $_.Exception.Message
        }
    }

    if (-not $downloaded) { throw "mosdns 下载失败（$lastError）。可手动下载 $asset 放到 $OutDir。" }

    Expand-Archive -LiteralPath $zipPath -DestinationPath $tmpDir -Force

    $exe = Get-ChildItem -Path $tmpDir -Filter 'mosdns.exe' -Recurse | Select-Object -First 1
    if (-not $exe) { throw "解压后未找到 mosdns.exe（$asset）" }

    # Tauri v2 externalBin 约定：<name>-<target-triple><suffix>
    $target = Join-Path $OutDir 'mosdns-x86_64-pc-windows-msvc.exe'
    Copy-Item -LiteralPath $exe.FullName -Destination $target -Force

    $size = [Math]::Round((Get-Item -LiteralPath $target).Length / 1MB, 2)
    Write-Host "已就位: $target ($size MB)" -ForegroundColor Green
    Write-Host "版本确认:"
    & $target version 2>&1 | Select-Object -First 1
}
finally {
    Remove-Item -Recurse -Force -LiteralPath $tmpDir -ErrorAction SilentlyContinue
}
