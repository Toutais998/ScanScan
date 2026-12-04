# Test-PdfFlow.ps1 — Windows PDF（pdfjs）打开、批次识别与合并复制验证
# 依赖 second-instance 聚焦、原生文件对话框、剪贴板校验；不改快捷方式、不删除 Mac 内容。
[CmdletBinding()]
param(
    [string]$Exe = "",
    [string]$Pdf = "",
    [string]$OutDir = ""
)
$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
if (-not $Exe) { $Exe = Join-Path $RepoRoot "src-tauri\target\release\scanscan.exe" }
if (-not $Pdf) { $Pdf = Join-Path $RepoRoot "assets\samples\sample_multipage.pdf" }
if (-not $OutDir) { $OutDir = Join-Path $RepoRoot "screenshots" }
$Exe = (Resolve-Path $Exe).Path
$Pdf = (Resolve-Path $Pdf).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class PdfFlowWin {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
}
"@
function Focus-Existing {
    $second = Start-Process -FilePath $Exe -PassThru
    Start-Sleep -Milliseconds 1500
    if (-not $second.HasExited) { $second.WaitForExit(5000) | Out-Null }
    Start-Sleep -Milliseconds 300
}
function Save-AppShot([string]$Name) {
    $proc = Get-Process scanscan -ErrorAction Stop | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    $hwnd = $proc.MainWindowHandle
    $rect = New-Object PdfFlowWin+RECT
    [void][PdfFlowWin]::GetWindowRect($hwnd, [ref]$rect)
    $w = $rect.Right - $rect.Left - 16
    $h = $rect.Bottom - $rect.Top - 16
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $g.GetHdc()
    $printed = [PdfFlowWin]::PrintWindow($hwnd, $hdc, 2)
    $g.ReleaseHdc($hdc)
    if (-not $printed) { $g.CopyFromScreen($rect.Left + 8, $rect.Top + 8, 0, 0, (New-Object System.Drawing.Size $w, $h)) }
    $path = Join-Path $OutDir $Name
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    Write-Host ("Saved " + $path)
}
Get-Process scanscan -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 2
$first = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 9
if ($first.HasExited) { throw "ScanScan exited at startup" }
Focus-Existing
Set-Clipboard -Value $Pdf
[System.Windows.Forms.SendKeys]::SendWait("^o")
Start-Sleep -Milliseconds 1500
[System.Windows.Forms.SendKeys]::SendWait("^v")
Start-Sleep -Milliseconds 500
[System.Windows.Forms.SendKeys]::SendWait("{ENTER}")
Start-Sleep -Seconds 7
Save-AppShot "ui-pdf-workspace-windows.png"
# The file dialog returns focus to the main window; do not launch a second instance here.
[System.Windows.Forms.SendKeys]::SendWait("^~")
Start-Sleep -Seconds 14
Save-AppShot "ui-pdf-batch-windows.png"
$clip = Get-Clipboard -Raw -ErrorAction SilentlyContinue
$ok = $clip -and $clip.Contains("--- 第 1 页 ---") -and $clip.Contains("--- 第 2 页 ---") -and $clip.Contains("--- 第 3 页 ---")
Write-Host "=== CLIPBOARD HEAD ==="
if ($clip) { Write-Output $clip.Substring(0, [Math]::Min(800, $clip.Length)) } else { Write-Output "(empty)" }
$alive = @(Get-Process scanscan -ErrorAction SilentlyContinue).Count -eq 1
Get-Process scanscan -ErrorAction SilentlyContinue | Stop-Process -Force
if ($ok -and $alive) {
    Write-Host "PDF FLOW RESULT: PASS" -ForegroundColor Green
    exit 0
}
Write-Host ("PDF FLOW RESULT: FAIL (clipboard=" + [bool]$clip + ", processAlive=" + $alive + ")") -ForegroundColor Red
exit 1