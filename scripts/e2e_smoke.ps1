# ScanScan end-to-end smoke test
# Launches the app, copies a Chinese sample image to the clipboard, triggers the
# global hotkey, captures screenshots and verifies the clipboard OCR result.
param(
    [string]$Exe = "$PSScriptRoot\..\src-tauri\target\debug\scanscan.exe",
    [string]$Sample = "$PSScriptRoot\..\assets\samples\text_zh.png",
    [string]$OutDir = "$PSScriptRoot\..\screenshots"
)

$ErrorActionPreference = "Stop"
$Exe = (Resolve-Path $Exe).Path
$Sample = (Resolve-Path $Sample).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path

Get-Process scanscan -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500

Write-Host "Launching $Exe"
$proc = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 8
$proc.Refresh()
if ($proc.HasExited) { throw "ScanScan exited at startup (code $($proc.ExitCode))" }

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Win32Rect {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
}
"@

$hwnd = $proc.MainWindowHandle
if ($hwnd -eq [IntPtr]::Zero) {
    $p2 = Get-Process scanscan | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    if ($p2) { $hwnd = $p2.MainWindowHandle }
}
if ($hwnd -eq [IntPtr]::Zero) {
    Write-Warning "MainWindowHandle is 0; capturing full screen only"
} else {
    $rect = New-Object Win32Rect+RECT
    [void][Win32Rect]::GetWindowRect($hwnd, [ref]$rect)
    $w = $rect.Right - $rect.Left
    $h = $rect.Bottom - $rect.Top
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($rect.Left, $rect.Top, 0, 0, (New-Object System.Drawing.Size $w, $h))
    $mainShot = Join-Path $OutDir "ui-main-dark.png"
    $bmp.Save($mainShot, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    Write-Host "Saved main window screenshot: $mainShot"
}

& powershell.exe -STA -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "set_clipboard_image.ps1") -Path $Sample | Out-Host
Start-Sleep -Milliseconds 500

& powershell.exe -STA -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "send_hotkey.ps1") | Out-Host

$clipText = ""
$deadline = (Get-Date).AddSeconds(25)
while ((Get-Date) -lt $deadline) {
    $current = Get-Clipboard -Raw -ErrorAction SilentlyContinue
    if ($current -and $current -match "[\u4e00-\u9fff]") {
        $clipText = $current
        break
    }
    Start-Sleep -Milliseconds 200
}

Start-Sleep -Milliseconds 300
$workArea = [System.Windows.Forms.SystemInformation]::WorkingArea
$toastWidth = [Math]::Min(540, $workArea.Width)
$toastHeight = [Math]::Min(220, $workArea.Height)
$toastX = $workArea.Right - $toastWidth
$toastY = $workArea.Bottom - $toastHeight
$screenBmp = New-Object System.Drawing.Bitmap $toastWidth, $toastHeight
$screenGraphics = [System.Drawing.Graphics]::FromImage($screenBmp)
$screenGraphics.CopyFromScreen($toastX, $toastY, 0, 0, (New-Object System.Drawing.Size $toastWidth, $toastHeight))
$toastShot = Join-Path $OutDir "ui-toast.png"
$screenBmp.Save($toastShot, [System.Drawing.Imaging.ImageFormat]::Png)
$screenGraphics.Dispose(); $screenBmp.Dispose()
Write-Host "Saved toast screenshot: $toastShot"

$clipPath = Join-Path $OutDir "clipboard-result.txt"
$clipText | Set-Content -Path $clipPath -Encoding UTF8
Write-Host "Recognized clipboard text:"
Write-Output $clipText
Write-Host "Saved clipboard text: $clipPath"

Start-Sleep -Milliseconds 800
Get-Process scanscan -ErrorAction SilentlyContinue | Stop-Process -Force

if ($clipText -match "星野|采购|验收") {
    Write-Host "E2E RESULT: PASS" -ForegroundColor Green
    exit 0
} else {
    Write-Host "E2E RESULT: FAIL (clipboard text did not match the expected Chinese sample)" -ForegroundColor Red
    exit 1
}
