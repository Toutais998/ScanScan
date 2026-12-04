# Build-ScanScan.ps1 — Windows 本地构建
# 自动定位 MSVC (vcvars64)，构建 release/debug，并可选创建本地快捷方式。
# 注意：只新增/更新 Windows 快捷方式，不删除任何已有桌面快捷方式、Mac 相关文件或平台配置。
[CmdletBinding()]
param(
    [switch]$DebugBuild,
    [switch]$InstallAfterBuild
)

$ErrorActionPreference = 'Stop'
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Set-Location $RepoRoot
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

Write-Host '=== ScanScan Windows 本地构建 ===' -ForegroundColor Cyan
Write-Host ("仓库: " + $RepoRoot)

if (-not (Get-Command npm -ErrorAction SilentlyContinue)) {
    throw '未找到 npm。请先安装 Node.js 24.x 并重新打开终端。'
}

function Resolve-VcVars {
    $known = @(
        'D:\Code\VisualStudio_Community\VC\Auxiliary\Build\vcvars64.bat',
        'C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat',
        'C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat'
    )
    foreach ($path in $known) {
        if (Test-Path $path) { return $path }
    }
    $programFilesX86 = [Environment]::GetFolderPath('ProgramFilesX86')
    $vswhere = Join-Path $programFilesX86 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path $vswhere) {
        $found = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Auxiliary\Build\vcvars64.bat' 2>$null
        if ($found) { return (($found | Select-Object -First 1).Trim()) }
    }
    return $null
}

$vcvars = Resolve-VcVars
$mode = ''
if ($DebugBuild) { $mode = '-- --debug' }

if ($vcvars) {
    Write-Host ("MSVC: " + $vcvars)
    $cmdLine = 'call "' + $vcvars + '" >nul 2>&1 && cd /d "' + $RepoRoot + '" && npm run tauri build ' + $mode
} else {
    if (-not (Get-Command cl.exe -ErrorAction SilentlyContinue)) {
        throw '未找到 MSVC。请安装 VS 2022 C++ 生成工具，或在 x64 Native Tools 终端运行。'
    }
    $cmdLine = 'cd /d "' + $RepoRoot + '" && npm run tauri build ' + $mode
}

& cmd.exe /c $cmdLine
if ($LASTEXITCODE -ne 0) {
    throw ("构建失败，退出码 " + $LASTEXITCODE)
}

$exe = if ($DebugBuild) {
    Join-Path $RepoRoot 'src-tauri\target\debug\scanscan.exe'
} else {
    Join-Path $RepoRoot 'src-tauri\target\release\scanscan.exe'
}
if (-not (Test-Path $exe)) {
    throw ("构建产物不存在: " + $exe)
}

$info = Get-Item $exe
Write-Host ''
Write-Host '构建成功' -ForegroundColor Green
Write-Host ("产物: " + $exe)
Write-Host ("大小: " + [math]::Round($info.Length / 1MB, 2) + " MB")
Write-Host ("时间: " + $info.LastWriteTime)

if ($InstallAfterBuild -and -not $DebugBuild) {
    & (Join-Path $PSScriptRoot 'Install-ScanScan.ps1')
}
