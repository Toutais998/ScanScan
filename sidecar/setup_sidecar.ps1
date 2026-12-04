# ScanScan sidecar setup (Windows PowerShell)
# Creates the OCR/table Python environment and bundles the RapidTable model.
param(
    [string]$PythonLauncher = "py -3.13"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$Venv = Join-Path $PSScriptRoot ".venv"
$Python = Join-Path $Venv "Scripts\python.exe"

Write-Host "==> ScanScan sidecar setup" -ForegroundColor Cyan
if (-not (Test-Path $Python)) {
    Write-Host "Creating Python 3.13 venv at $Venv"
    & py -3.13 -m venv $Venv
}
if (-not (Test-Path $Python)) {
    throw "Python 3.13 is required. Install it from python.org (x64) and retry."
}

& $Python -m pip install --upgrade pip
& $Python -m pip install -r (Join-Path $PSScriptRoot "requirements.txt")

Write-Host "==> Preloading / bundling RapidTable model" -ForegroundColor Cyan
& $Python -c @"
from pathlib import Path
from rapid_table import RapidTable, RapidTableInput
from rapid_table.utils.typings import ModelType
root = Path(r'$PSScriptRoot')
model_dir = root / 'models'
model_dir.mkdir(exist_ok=True)
RapidTable(RapidTableInput(model_type=ModelType.SLANETPLUS, use_ocr=False))
src = Path(__import__('rapid_table').__file__).parent / 'models' / 'slanet-plus.onnx'
dst = model_dir / 'slanet-plus.onnx'
if src.is_file() and not dst.is_file():
    dst.write_bytes(src.read_bytes())
print('table model:', dst, dst.stat().st_size if dst.is_file() else 'MISSING')
"@

Write-Host "==> Warm-up OCR models" -ForegroundColor Cyan
& $Python -c "from rapidocr import RapidOCR; RapidOCR(); print('RapidOCR ready')"

Write-Host "==> Verify PDF support (PyMuPDF)" -ForegroundColor Cyan
& $Python -c "import pymupdf; print('PyMuPDF ready', getattr(pymupdf, '__version__', ''))"

Write-Host ""
Write-Host "Sidecar ready: $Python" -ForegroundColor Green
Write-Host "TexTeller formula backend is configured separately in ScanScan Settings."
