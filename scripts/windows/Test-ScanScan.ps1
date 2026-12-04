# Test-ScanScan.ps1 — Windows 本地化 / Mac 内容保留 / 快捷方式验证
[CmdletBinding()]
param(
    [switch]$CheckSingleInstance
)

$ErrorActionPreference = 'Stop'
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Set-Location $RepoRoot
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$failures = New-Object System.Collections.Generic.List[string]
function Check {
    param([string]$Name, [bool]$Ok, [string]$Detail = '')
    if ($Ok) {
        Write-Host ("[PASS] " + $Name + $(if ($Detail) { " — " + $Detail } else { '' })) -ForegroundColor Green
    } else {
        Write-Host ("[FAIL] " + $Name + $(if ($Detail) { " — " + $Detail } else { '' })) -ForegroundColor Red
        $failures.Add($Name)
    }
}

Write-Host '=== ScanScan Windows 本地化验证 ===' -ForegroundColor Cyan

$exe = Join-Path $RepoRoot 'src-tauri\target\release\scanscan.exe'
Check 'Release 可执行文件存在' (Test-Path $exe) $exe

$desktop = [Environment]::GetFolderPath('Desktop')
$desktopLnk = Join-Path $desktop 'scanscan.lnk'
Check '桌面快捷方式 scanscan.lnk 保留' (Test-Path $desktopLnk) $desktopLnk
if (Test-Path $desktopLnk) {
    $wsh = New-Object -ComObject WScript.Shell
    $target = ($wsh.CreateShortcut($desktopLnk)).TargetPath
    Check '桌面快捷方式目标指向 release exe' ($target -eq $exe) $target
}

$startLnk = Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'Microsoft\Windows\Start Menu\Programs\ScanScan 本地识别.lnk'
Check '中文开始菜单快捷方式存在' (Test-Path $startLnk) $startLnk

$webviewKey = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
$webview = Get-ItemProperty $webviewKey -ErrorAction SilentlyContinue
Check 'WebView2 运行时存在' ($null -ne $webview -and $webview.pv) $webview.pv

$sidecarPython = Join-Path $RepoRoot 'sidecar\.venv\Scripts\python.exe'
$tableModel = Join-Path $RepoRoot 'sidecar\models\slanet-plus.onnx'
$pdfSample = Join-Path $RepoRoot 'assets\samples\sample_multipage.pdf'
Check 'OCR sidecar Python 存在' (Test-Path $sidecarPython) $sidecarPython
Check 'RapidTable 本地模型存在' (Test-Path $tableModel) $tableModel
Check '多页 PDF 样例存在' (Test-Path $pdfSample) $pdfSample
$pymupdfOk = $false
if (Test-Path $sidecarPython) {
    & $sidecarPython -c "import pymupdf" 2>$null
    $pymupdfOk = ($LASTEXITCODE -eq 0)
}
Check 'PyMuPDF 已安装（PDF 支持）' $pymupdfOk


$texPython = 'D:\Code\Project\Python\TexTeller\.venv\Scripts\python.exe'
$texModel = 'D:\Code\Project\Python\TexTeller\hf_texteller'
Check 'TexTeller Python 存在' (Test-Path $texPython) $texPython
Check 'TexTeller 模型目录存在' (Test-Path $texModel) $texModel

# Mac / 跨平台内容保留检查：不删除已跟踪文件，保留 package-lock 中的 darwin 可选依赖。
$deleted = @(& git -C $RepoRoot diff HEAD --name-only --diff-filter=D 2>$null)
Check '无已跟踪文件被删除（含 Mac/跨平台内容）' ($deleted.Count -eq 0) ($deleted -join ', ')
$packageLock = Join-Path $RepoRoot 'package-lock.json'
$darwinCount = 0
if (Test-Path $packageLock) {
    $darwinCount = (Select-String -Path $packageLock -Pattern 'darwin' -AllMatches -ErrorAction SilentlyContinue).Matches.Count
}
Check 'package-lock darwin 可选依赖保留' ($darwinCount -gt 0) ("darwin references: " + $darwinCount)

if ($CheckSingleInstance) {
    Get-Process scanscan -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Seconds 1
    $first = Start-Process -FilePath $exe -PassThru
    Start-Sleep -Seconds 6
    $second = Start-Process -FilePath $exe -PassThru
    Start-Sleep -Seconds 3
    $count = @(Get-Process scanscan -ErrorAction SilentlyContinue).Count
    Check '单实例：第二次启动不产生新进程' ($count -eq 1) ("running processes: " + $count)
    Get-Process scanscan -ErrorAction SilentlyContinue | Stop-Process -Force
}

Write-Host ''
if ($failures.Count -eq 0) {
    Write-Host 'RESULT: PASS' -ForegroundColor Green
    exit 0
} else {
    Write-Host ("RESULT: FAIL (" + $failures.Count + " 项)") -ForegroundColor Red
    exit 1
}
