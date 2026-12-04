# Install-ScanScan.ps1 — Windows 本地集成（快捷方式 / 本地检查）
# 默认绝不覆盖已有桌面快捷方式；只有显式 -RepairDesktopShortcut 才会重建它。
# 不删除任何 Mac 相关文件或平台配置。
[CmdletBinding()]
param(
    [switch]$RepairDesktopShortcut,
    [switch]$NoStartMenu
)

$ErrorActionPreference = 'Stop'
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Set-Location $RepoRoot
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$exe = Join-Path $RepoRoot 'src-tauri\target\release\scanscan.exe'
if (-not (Test-Path $exe)) {
    throw ("未找到 release 可执行文件: " + $exe + "。请先运行 Build-ScanScan.ps1。")
}

$releaseDir = Split-Path $exe -Parent
$description = 'ScanScan — 本地离线文本、公式、表格识别'
$wsh = New-Object -ComObject WScript.Shell

function New-LocalShortcut {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Target,
        [string]$WorkingDirectory,
        [string]$Description,
        [string]$Icon
    )
    $shortcut = $wsh.CreateShortcut($Path)
    $shortcut.TargetPath = $Target
    if ($WorkingDirectory) { $shortcut.WorkingDirectory = $WorkingDirectory }
    if ($Description) { $shortcut.Description = $Description }
    if ($Icon) { $shortcut.IconLocation = $Icon }
    $shortcut.Save()
}

function Get-ShortcutTarget {
    param([string]$Path)
    if (-not (Test-Path $Path)) { return $null }
    return ($wsh.CreateShortcut($Path)).TargetPath
}

Write-Host '=== ScanScan Windows 本地集成 ===' -ForegroundColor Cyan
Write-Host ("应用: " + $exe)

$desktop = [Environment]::GetFolderPath('Desktop')
$desktopLnk = Join-Path $desktop 'scanscan.lnk'
$desktopHashBefore = $null
if (Test-Path $desktopLnk) {
    $desktopHashBefore = (Get-FileHash $desktopLnk -Algorithm SHA256).Hash
    $oldTarget = Get-ShortcutTarget $desktopLnk
    if ($RepairDesktopShortcut) {
        New-LocalShortcut -Path $desktopLnk -Target $exe -WorkingDirectory $releaseDir -Description $description -Icon ($exe + ',0')
        Write-Host '已按 -RepairDesktopShortcut 更新桌面快捷方式。' -ForegroundColor Yellow
    } else {
        Write-Host ("保留现有桌面快捷方式: " + $desktopLnk) -ForegroundColor Green
        if ($oldTarget -ne $exe) {
            Write-Host ("注意: 现有快捷方式目标为 " + $oldTarget + "；保留不动。需要更新请加 -RepairDesktopShortcut。") -ForegroundColor Yellow
        }
    }
} else {
    New-LocalShortcut -Path $desktopLnk -Target $exe -WorkingDirectory $releaseDir -Description $description -Icon ($exe + ',0')
    Write-Host ("已创建桌面快捷方式: " + $desktopLnk) -ForegroundColor Green
}

if (-not $NoStartMenu) {
    $startMenuPrograms = Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'Microsoft\Windows\Start Menu\Programs'
    $startLnk = Join-Path $startMenuPrograms 'ScanScan 本地识别.lnk'
    if (Test-Path $startLnk) {
        Write-Host ("保留现有开始菜单快捷方式: " + $startLnk) -ForegroundColor Green
    } else {
        New-LocalShortcut -Path $startLnk -Target $exe -WorkingDirectory $releaseDir -Description $description -Icon ($exe + ',0')
        Write-Host ("已创建开始菜单快捷方式: " + $startLnk) -ForegroundColor Green
    }
}

$desktopHashAfter = $null
if (Test-Path $desktopLnk) {
    $desktopHashAfter = (Get-FileHash $desktopLnk -Algorithm SHA256).Hash
}
if ($desktopHashBefore -and $desktopHashAfter -and ($desktopHashBefore -eq $desktopHashAfter)) {
    Write-Host '桌面快捷方式哈希未变化（已原样保留）。' -ForegroundColor Green
}

$sidecarPython = Join-Path $RepoRoot 'sidecar\.venv\Scripts\python.exe'
$tableModel = Join-Path $RepoRoot 'sidecar\models\slanet-plus.onnx'
$texPython = 'D:\Code\Project\Python\TexTeller\.venv\Scripts\python.exe'
$texModel = 'D:\Code\Project\Python\TexTeller\hf_texteller'
Write-Host ''
Write-Host '本地依赖检查:'
Write-Host ("  OCR sidecar Python: " + $(if (Test-Path $sidecarPython) { 'OK' } else { '缺失' }))
Write-Host ("  RapidTable 模型:    " + $(if (Test-Path $tableModel) { 'OK' } else { '缺失' }))
Write-Host ("  TexTeller Python:   " + $(if (Test-Path $texPython) { 'OK' } else { '缺失/需在设置中配置' }))
Write-Host ("  TexTeller 模型:     " + $(if (Test-Path $texModel) { 'OK' } else { '缺失/需在设置中配置' }))
Write-Host ''
Write-Host '完成。单实例启动已启用；再次双击只会聚焦现有窗口。' -ForegroundColor Cyan
