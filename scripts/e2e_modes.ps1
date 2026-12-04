# ScanScan UI mode smoke test (single STA session, no child consoles).
param(
    [string]$Exe = "$PSScriptRoot\..\src-tauri\target\debug\scanscan.exe",
    [string]$OutDir = "$PSScriptRoot\..\screenshots"
)
$ErrorActionPreference = "Stop"
$Exe = (Resolve-Path $Exe).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
$samples = Join-Path $PSScriptRoot "..\assets\samples"

Get-Process scanscan -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 2
$proc = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 13
$proc.Refresh()
if ($proc.HasExited) { throw "ScanScan exited at startup" }

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class ScanWin {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
}
"@

$proc.Refresh()
$hwnd = $proc.MainWindowHandle
if ($hwnd -eq [IntPtr]::Zero) {
    $p2 = Get-Process scanscan | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    if ($p2) { $hwnd = $p2.MainWindowHandle }
}
if ($hwnd -eq [IntPtr]::Zero) { throw "No main window handle" }

function Get-AppRect {
    $rect = New-Object ScanWin+RECT
    [void][ScanWin]::GetWindowRect($hwnd, [ref]$rect)
    return $rect
}

function Focus-App {
    [void][ScanWin]::ShowWindow($hwnd, 9)
    $rect = Get-AppRect
    $x = [int](($rect.Left + $rect.Right) / 2)
    $y = $rect.Top + 22
    [void][ScanWin]::SetCursorPos($x, $y)
    [ScanWin]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    [ScanWin]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 350
}

function Save-AppShot([string]$Name) {
    $rect = Get-AppRect
    $x = $rect.Left + 8
    $y = $rect.Top + 8
    $w = $rect.Right - $rect.Left - 16
    $h = $rect.Bottom - $rect.Top - 16
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $g.GetHdc()
    $printed = [ScanWin]::PrintWindow($hwnd, $hdc, 2)
    $g.ReleaseHdc($hdc)
    if (-not $printed) {
        $g.CopyFromScreen($x, $y, 0, 0, (New-Object System.Drawing.Size $w, $h))
    }
    $path = Join-Path $OutDir $Name
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    Write-Host "Saved $path"
}

function Send-Keys([string]$Keys) {
    [System.Windows.Forms.SendKeys]::SendWait($Keys)
    Start-Sleep -Milliseconds 250
}

function Set-ClipboardImage([string]$Path) {
    $img = [System.Drawing.Image]::FromFile((Resolve-Path $Path).Path)
    [System.Windows.Forms.Clipboard]::SetImage($img)
    Start-Sleep -Milliseconds 350
}

Focus-App
Set-ClipboardImage (Join-Path $samples "text_zh.png")
Send-Keys "^v"
Start-Sleep -Milliseconds 900
Send-Keys "^~"
Start-Sleep -Seconds 3
Save-AppShot "ui-text-result.png"

Focus-App
Set-ClipboardImage (Join-Path $samples "formula.png")
Send-Keys "^2"
Start-Sleep -Milliseconds 500
Send-Keys "^v"
Start-Sleep -Milliseconds 800
Send-Keys "^~"
Start-Sleep -Seconds 6
Save-AppShot "ui-formula-result.png"

Focus-App
Set-ClipboardImage (Join-Path $samples "table_zh.png")
Send-Keys "^3"
Start-Sleep -Milliseconds 500
Send-Keys "^v"
Start-Sleep -Milliseconds 800
Send-Keys "^~"
Start-Sleep -Seconds 4
Save-AppShot "ui-table-result.png"

Focus-App
Send-Keys "^,"
Start-Sleep -Milliseconds 900
Save-AppShot "ui-settings.png"
Send-Keys "{ESC}"
Start-Sleep -Milliseconds 300

Get-Process scanscan -ErrorAction SilentlyContinue | Stop-Process -Force
Write-Host "UI MODE TEST DONE"
