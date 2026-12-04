# e2e_pdf.ps1 — PDF 文件选择/识别 UI 冒烟测试（STA 单进程）
param(
    [string]$Exe = "$PSScriptRoot\..\src-tauri\target\release\scanscan.exe",
    [string]$Pdf = "$PSScriptRoot\..\assets\samples\sample_multipage.pdf",
    [string]$OutDir = "$PSScriptRoot\..\screenshots"
)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path
$Pdf = (Resolve-Path $Pdf).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path

Get-Process scanscan -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 2
$proc = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 9
$proc.Refresh()
if ($proc.HasExited) { throw 'ScanScan exited at startup' }

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class PdfWin {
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

$hwnd = $proc.MainWindowHandle
if ($hwnd -eq [IntPtr]::Zero) {
    $p2 = Get-Process scanscan | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    if ($p2) { $hwnd = $p2.MainWindowHandle }
}
if ($hwnd -eq [IntPtr]::Zero) { throw 'No main window handle' }

function Focus-App {
    [void][PdfWin]::ShowWindow($hwnd, 9)
    $rect = New-Object PdfWin+RECT
    [void][PdfWin]::GetWindowRect($hwnd, [ref]$rect)
    [void][PdfWin]::SetCursorPos([int](($rect.Left + $rect.Right) / 2), $rect.Top + 22)
    [PdfWin]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    [PdfWin]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 350
}

function Save-AppShot([string]$Name) {
    $rect = New-Object PdfWin+RECT
    [void][PdfWin]::GetWindowRect($hwnd, [ref]$rect)
    $w = $rect.Right - $rect.Left - 16
    $h = $rect.Bottom - $rect.Top - 16
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $g.GetHdc()
    $printed = [PdfWin]::PrintWindow($hwnd, $hdc, 2)
    $g.ReleaseHdc($hdc)
    if (-not $printed) {
        $g.CopyFromScreen($rect.Left + 8, $rect.Top + 8, 0, 0, (New-Object System.Drawing.Size $w, $h))
    }
    $path = Join-Path $OutDir $Name
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    Write-Host "Saved $path"
}

Focus-App
Set-Clipboard -Value $Pdf
[System.Windows.Forms.SendKeys]::SendWait('^o')
Start-Sleep -Milliseconds 1500
[System.Windows.Forms.SendKeys]::SendWait('^v')
Start-Sleep -Milliseconds 500
[System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
Start-Sleep -Seconds 5
Save-AppShot 'ui-pdf.png'

Focus-App
[System.Windows.Forms.SendKeys]::SendWait('^~')
Start-Sleep -Seconds 4
Save-AppShot 'ui-pdf-result.png'

Focus-App
[System.Windows.Forms.SendKeys]::SendWait('{PGDN}')
Start-Sleep -Milliseconds 1400
Save-AppShot 'ui-pdf-page2.png'

Focus-App
[System.Windows.Forms.SendKeys]::SendWait('^2')
Start-Sleep -Milliseconds 500
[System.Windows.Forms.SendKeys]::SendWait('^~')
Start-Sleep -Seconds 5
Save-AppShot 'ui-pdf-formula.png'

Focus-App
[System.Windows.Forms.SendKeys]::SendWait('{PGDN}')
Start-Sleep -Milliseconds 1200
[System.Windows.Forms.SendKeys]::SendWait('^3')
Start-Sleep -Milliseconds 500
[System.Windows.Forms.SendKeys]::SendWait('^~')
Start-Sleep -Seconds 3
Save-AppShot 'ui-pdf-table.png'

Get-Process scanscan -ErrorAction SilentlyContinue | Stop-Process -Force
Write-Host 'PDF UI TEST DONE'
