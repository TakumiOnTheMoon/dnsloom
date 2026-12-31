$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$outDir = Join-Path (Split-Path $PSScriptRoot -Parent) 'src-tauri/icons'
if (-not (Test-Path $outDir)) { New-Item -ItemType Directory -Path $outDir -Force | Out-Null }

function New-DnsLoomIcon {
    param([int]$Size)
    $bmp = New-Object System.Drawing.Bitmap $Size, $Size, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.Clear([System.Drawing.Color]::Transparent)

    # 背景圆角方块（品牌蓝 #2563EB）
    $r = [Math]::Max(2, [int]($Size * 0.22))
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $rect = New-Object System.Drawing.Rectangle 0, 0, ($Size - 1), ($Size - 1)
    $path.AddArc(0, 0, $r * 2, $r * 2, 180, 90)
    $path.AddArc(($Size - 1 - $r * 2), 0, $r * 2, $r * 2, 270, 90)
    $path.AddArc(($Size - 1 - $r * 2), ($Size - 1 - $r * 2), $r * 2, $r * 2, 0, 90)
    $path.AddArc(0, ($Size - 1 - $r * 2), $r * 2, $r * 2, 90, 90)
    $path.CloseFigure()
    $brush = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#2563EB'))
    $g.FillPath($brush, $path)

    # 字母 "DL" 白色
    if ($Size -ge 16) {
        $fontSize = [Math]::Max(6, $Size * 0.42)
        $font = New-Object System.Drawing.Font 'Segoe UI', $fontSize, ([System.Drawing.FontStyle]::Bold), ([System.Drawing.GraphicsUnit]::Pixel)
        $sf = New-Object System.Drawing.StringFormat
        $sf.Alignment = [System.Drawing.StringAlignment]::Center
        $sf.LineAlignment = [System.Drawing.StringAlignment]::Center
        $white = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::White)
        $g.DrawString('DL', $font, $white, (New-Object System.Drawing.RectangleF 0, 0, $Size, $Size), $sf)
        $font.Dispose(); $white.Dispose(); $sf.Dispose()
    }

    $g.Dispose()
    $brush.Dispose(); $path.Dispose()
    return $bmp
}

# 生成多尺寸 PNG（Tauri 需要的文件名约定）
$sizes = @{ 32 = '32x32.png'; 128 = '128x128.png'; 256 = '128x128@2x.png' }
foreach ($s in $sizes.Keys) {
    $bmp = New-DnsLoomIcon -Size $s
    $target = Join-Path $outDir $sizes[$s]
    if (Test-Path $target) { Remove-Item $target -Force }
    $bmp.Save($target, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

# 生成 ICO（256x256 内嵌 PNG，Windows 最高兼容）
$icoSource = [System.Drawing.Image]::FromFile((Join-Path $outDir '128x128@2x.png'))
$icoPath = Join-Path $outDir 'icon.ico'
$ms = New-Object System.IO.MemoryStream
$icoSource.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
$pngBytes = $ms.ToArray()
$ms.Dispose()

$fs = [System.IO.File]::Create($icoPath)
$bw = New-Object System.IO.BinaryWriter $fs
$bw.Write([uint16]0)   # reserved
$bw.Write([uint16]1)   # type: ICO
$bw.Write([uint16]1)   # count
# ICONDIRENTRY (16 bytes)
$bw.Write([byte]0)     # width 0 = 256
$bw.Write([byte]0)     # height 0 = 256
$bw.Write([byte]0)     # palette
$bw.Write([byte]0)     # reserved
$bw.Write([uint16]1)   # planes
$bw.Write([uint16]32)  # bitcount
$bw.Write([uint32]$pngBytes.Length)
$bw.Write([uint32]22)  # offset (6 + 16)
$bw.Write($pngBytes)
$bw.Dispose(); $fs.Dispose()
$icoSource.Dispose()

Write-Host 'icons generated:'
Get-ChildItem $outDir -Filter *.png | Select-Object Name, Length | Format-Table -AutoSize
Get-ChildItem $outDir -Filter *.ico | Select-Object Name, Length | Format-Table -AutoSize
