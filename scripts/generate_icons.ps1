Add-Type -AssemblyName System.Drawing

$srcPath = Join-Path $PSScriptRoot "..\public\logo.png"
$resDir = Join-Path $PSScriptRoot "..\src-tauri\gen\android\app\src\main\res"
$iconsAndroidDir = Join-Path $PSScriptRoot "..\src-tauri\icons\android"
$desktopIconsDir = Join-Path $PSScriptRoot "..\src-tauri\icons"

if (-not (Test-Path $srcPath)) {
    Write-Error "Source logo not found at $srcPath"
    exit 1
}

$srcBmp = [System.Drawing.Bitmap]::FromFile($srcPath)
Write-Host "Source logo loaded: $($srcBmp.Width)x$($srcBmp.Height)"

# Crop to include BOTH the Red 'R' and white 'Music' text: X=212..812 (w=600), Y=192..832 (h=640)
$cropRect = New-Object System.Drawing.Rectangle(212, 192, 600, 640)
$croppedEmblem = New-Object System.Drawing.Bitmap($cropRect.Width, $cropRect.Height)
$gCrop = [System.Drawing.Graphics]::FromImage($croppedEmblem)
$gCrop.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$gCrop.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
$gCrop.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
$gCrop.DrawImage($srcBmp, (New-Object System.Drawing.Rectangle(0, 0, $cropRect.Width, $cropRect.Height)), $cropRect, [System.Drawing.GraphicsUnit]::Pixel)
$gCrop.Dispose()

$bgColor = [System.Drawing.ColorTranslator]::FromHtml("#121216")

# 1. Update background color XML in res/values and icons/android/values
$bgXmlContent = @"
<?xml version="1.0" encoding="utf-8"?>
<resources>
  <color name="ic_launcher_background">#121216</color>
</resources>
"@

$valDirs = @((Join-Path $resDir "values"), (Join-Path $iconsAndroidDir "values"))
foreach ($vd in $valDirs) {
    if (-not (Test-Path $vd)) { New-Item -ItemType Directory -Path $vd -Force | Out-Null }
    Set-Content -Path (Join-Path $vd "ic_launcher_background.xml") -Value $bgXmlContent -Encoding UTF8
}

# 2. Update adaptive XMLs in mipmap-anydpi-v26 (NO <monochrome> tag so OEM installers never tint to solid coral/pink!)
$anydpiDirs = @((Join-Path $resDir "mipmap-anydpi-v26"), (Join-Path $iconsAndroidDir "mipmap-anydpi-v26"))
$adaptiveXml = @"
<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
  <background android:drawable="@color/ic_launcher_background"/>
  <foreground android:drawable="@mipmap/ic_launcher_foreground"/>
</adaptive-icon>
"@

$adaptiveRMusicXml = @"
<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
  <background android:drawable="@color/ic_launcher_background"/>
  <foreground android:drawable="@mipmap/ic_rmusic_launcher_foreground"/>
</adaptive-icon>
"@

foreach ($ad in $anydpiDirs) {
    if (-not (Test-Path $ad)) { New-Item -ItemType Directory -Path $ad -Force | Out-Null }
    Set-Content -Path (Join-Path $ad "ic_launcher.xml") -Value $adaptiveXml -Encoding UTF8
    Set-Content -Path (Join-Path $ad "ic_launcher_round.xml") -Value $adaptiveXml -Encoding UTF8
    Set-Content -Path (Join-Path $ad "ic_rmusic_launcher.xml") -Value $adaptiveRMusicXml -Encoding UTF8
    Set-Content -Path (Join-Path $ad "ic_rmusic_launcher_round.xml") -Value $adaptiveRMusicXml -Encoding UTF8
}

# 3. Mipmap densities for Android
$iconSizes = @{
    "mipmap-mdpi" = @{ Full = 48; Foreground = 108 }
    "mipmap-hdpi" = @{ Full = 72; Foreground = 162 }
    "mipmap-xhdpi" = @{ Full = 96; Foreground = 216 }
    "mipmap-xxhdpi" = @{ Full = 144; Foreground = 324 }
    "mipmap-xxxhdpi" = @{ Full = 192; Foreground = 432 }
}

$destDirs = @($resDir, $iconsAndroidDir)

foreach ($folder in $iconSizes.Keys) {
    $fullSize = $iconSizes[$folder].Full
    $fgSize = $iconSizes[$folder].Foreground

    # A. Full Square Icon (#121216 background + centered RMusic emblem)
    $fullBmp = New-Object System.Drawing.Bitmap($fullSize, $fullSize)
    $gFull = [System.Drawing.Graphics]::FromImage($fullBmp)
    $gFull.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $gFull.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $gFull.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $gFull.Clear($bgColor)

    $rH = [int]($fullSize * 0.72)
    $rW = [int]($rH * ($cropRect.Width / $cropRect.Height))
    $rX = [int](($fullSize - $rW) / 2)
    $rY = [int](($fullSize - $rH) / 2)
    $gFull.DrawImage($croppedEmblem, $rX, $rY, $rW, $rH)
    $gFull.Dispose()

    # B. Full Round Icon (#121216 circular background + centered RMusic emblem)
    $roundBmp = New-Object System.Drawing.Bitmap($fullSize, $fullSize)
    $gRound = [System.Drawing.Graphics]::FromImage($roundBmp)
    $gRound.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $gRound.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $gRound.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $gRound.Clear($bgColor)
    $gRound.DrawImage($croppedEmblem, $rX, $rY, $rW, $rH)
    $gRound.Dispose()

    # C. Adaptive Foreground (Opaque #121216 canvas + centered RMusic emblem in 52% safe zone)
    $fgBmp = New-Object System.Drawing.Bitmap($fgSize, $fgSize)
    $gFg = [System.Drawing.Graphics]::FromImage($fgBmp)
    $gFg.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $gFg.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $gFg.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $gFg.Clear($bgColor)

    $fgRH = [int]($fgSize * 0.50)
    $fgRW = [int]($fgRH * ($cropRect.Width / $cropRect.Height))
    $fgRX = [int](($fgSize - $fgRW) / 2)
    $fgRY = [int](($fgSize - $fgRH) / 2)
    $gFg.DrawImage($croppedEmblem, $fgRX, $fgRY, $fgRW, $fgRH)
    $gFg.Dispose()

    foreach ($d in $destDirs) {
        $targetFolder = Join-Path $d $folder
        if (-not (Test-Path $targetFolder)) {
            New-Item -ItemType Directory -Path $targetFolder -Force | Out-Null
        }

        $fullBmp.Save((Join-Path $targetFolder "ic_launcher.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $fullBmp.Save((Join-Path $targetFolder "ic_rmusic_launcher.png"), [System.Drawing.Imaging.ImageFormat]::Png)

        $roundBmp.Save((Join-Path $targetFolder "ic_launcher_round.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $roundBmp.Save((Join-Path $targetFolder "ic_rmusic_launcher_round.png"), [System.Drawing.Imaging.ImageFormat]::Png)

        $fgBmp.Save((Join-Path $targetFolder "ic_launcher_foreground.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $fgBmp.Save((Join-Path $targetFolder "ic_rmusic_launcher_foreground.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    }

    $fullBmp.Dispose()
    $roundBmp.Dispose()
    $fgBmp.Dispose()

    Write-Host "Generated Android icons for $folder (Full: ${fullSize}px, FG: ${fgSize}px)"
}

# 4. Generate Desktop icons in src-tauri/icons
$desktopSizes = @(32, 64, 128, 256, 512)
foreach ($s in $desktopSizes) {
    $bmp = New-Object System.Drawing.Bitmap($s, $s)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear($bgColor)

    $dH = [int]($s * 0.72)
    $dW = [int]($dH * ($cropRect.Width / $cropRect.Height))
    $dX = [int](($s - $dW) / 2)
    $dY = [int](($s - $dH) / 2)
    $g.DrawImage($croppedEmblem, $dX, $dY, $dW, $dH)
    $g.Dispose()

    if ($s -eq 32) { $bmp.Save((Join-Path $desktopIconsDir "32x32.png"), [System.Drawing.Imaging.ImageFormat]::Png) }
    if ($s -eq 64) { $bmp.Save((Join-Path $desktopIconsDir "64x64.png"), [System.Drawing.Imaging.ImageFormat]::Png) }
    if ($s -eq 128) { 
        $bmp.Save((Join-Path $desktopIconsDir "128x128.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Save((Join-Path $desktopIconsDir "Square150x150Logo.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Save((Join-Path $desktopIconsDir "Square142x142Logo.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Save((Join-Path $desktopIconsDir "Square107x107Logo.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Save((Join-Path $desktopIconsDir "Square89x89Logo.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Save((Join-Path $desktopIconsDir "Square71x71Logo.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Save((Join-Path $desktopIconsDir "Square44x44Logo.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Save((Join-Path $desktopIconsDir "Square30x30Logo.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Save((Join-Path $desktopIconsDir "StoreLogo.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    }
    if ($s -eq 256) { 
        $bmp.Save((Join-Path $desktopIconsDir "128x128@2x.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Save((Join-Path $desktopIconsDir "Square284x284Logo.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Save((Join-Path $desktopIconsDir "Square310x310Logo.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    }
    if ($s -eq 512) { 
        $bmp.Save((Join-Path $desktopIconsDir "icon.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    }
    $bmp.Dispose()
}

# Create .ico file directly from 512 bitmap
$iconBmp = New-Object System.Drawing.Bitmap((Join-Path $desktopIconsDir "icon.png"))
$hIcon = $iconBmp.GetHicon()
$ico = [System.Drawing.Icon]::FromHandle($hIcon)
$fsIco = New-Object System.IO.FileStream((Join-Path $desktopIconsDir "icon.ico"), [System.IO.FileMode]::Create)
$ico.Save($fsIco)
$fsIco.Close()
$ico.Dispose()
$iconBmp.Dispose()

$croppedEmblem.Dispose()
$srcBmp.Dispose()
Write-Host "All Android & Desktop icons generated successfully!"
