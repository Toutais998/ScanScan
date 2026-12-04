# ScanScan — Desktop OCR Workbench Design Spec (v1)

> Status: approved-for-build by direct user request (2026-12-02). Architecture decisions were delegated to the Lead + Codex review. This file is the single design/contract source for the first build.

## 1. Product outcome
A fast, offline Windows 11 desktop recognition workbench. One main window, three modes:

| Mode | Input | Output | Primary action |
| --- | --- | --- | --- |
| 文本识别 Text | image from clipboard / file picker / drag-drop | plain text (editable) | auto-copy to Windows clipboard + 3 s toast |
| 公式识别 Formula | image | LaTeX (copyable, rendered preview) | copy LaTeX |
| 表格识别 Table | cropped table image | rows grid (editable) | export TXT (delimiter, default `|`) or XLSX |
| PDF 文档 | PDF via picker / drag-drop | current page preview + page counter | switch page, then recognize in any mode |

Global hotkey `Alt+Shift+O`: read image from clipboard, OCR text, copy result, show toast — without opening the main window. Tray menu offers Show / OCR clipboard / Quit.

## 2. Stack decision
- Shell: **Tauri 2 + Rust (MSVC)**; WebView2 runtime already present on the target machine. Small binary, native window/clipboard/tray/hotkey, fast IPC.
- UI: **React 19 + TypeScript + Vite**, plain CSS design tokens (no UI kit), KaTeX for formula rendering.
- Text OCR:
  - Default **RapidOCR 3.10 (PP-OCRv6 small, ONNXRuntime)** in the Python worker. Measured warm inference 0.6–3.1 s and clearly better Chinese character/punctuation accuracy than Windows OCR on the sample.
  - Optional **Windows.Media.Ocr** through the `windows` crate as the fast path (installed recognizers: `zh-CN`, `en-US`, `de-DE`). Measured 0.10 s on the same sample, but it misread characters and normalised punctuation aggressively; therefore it is opt-in, not the default. Either engine auto-falls back to the other on error/empty output.
- Table: **RapidTable 3.0.2 (SLANet_plus, ONNX)** in the Python worker; recognition input is a cropped table image. Output HTML is normalized to a rectangular `Vec<Vec<String>>` in Python. The 7.4 MB ONNX model is vendored at `sidecar/models/slanet-plus.onnx` so first use works offline.
- Formula: persistent Python worker launched with the existing TexTeller venv (`D:\Code\Project\Python\TexTeller\.venv\Scripts\python.exe`), local model `hf_texteller`, CUDA when available.
- PDF: **PyMuPDF** in the OCR worker rasterizes one page on demand at 200 DPI (long edge capped at 4000 px); Rust stores a capped document map (path + page count) and returns the current page PNG. Encrypted PDFs are rejected.
- Exports: TXT written by Rust; XLSX built with `rust_xlsxwriter` (header bold/fill, borders, auto width, freeze first row). Save dialog via `rfd`.

### Why not other options (v1)
- PaddleOCR: highest accuracy but heavy PaddlePaddle runtime (~1 GB), slow cold start, hard to bundle; RapidOCR gives the same PP-OCR models via ONNX at a fraction of the footprint.
- Tesseract: weak CJK layout quality; separate binary + tessdata.
- EasyOCR / Surya: PyTorch + large weights; GPU contention with TexTeller and very large installer.
- Umi-OCR: excellent app but Python/Qt desktop shell; not embeddable as our UI.

## 3. Process architecture
```
┌───────────────────────────── ScanScan.exe (Tauri/Rust) ─────────────────────────────┐
│ React WebView  <--invoke/events-->  Rust core                                        │
│   main window                       ├─ image store (memory, uuid -> PNG bytes)       │
│                                     ├─ PDF document map (path, page count)            │
│   toast window (always-on-top)      ├─ clipboard (arboard)                           │
│                                     ├─ native OCR (Windows.Media.Ocr)                 │
│                                     ├─ tray + global hotkeys                         │
│                                     ├─ XLSX/TXT export + native save dialog          │
│                                     ├─ settings.json (app config dir)                │
│                                     └─ worker manager (spawn, JSONL, restart)        │
└───────────────┬─────────────────────────────────────────────────────────────────────┘
                │ stdin/stdout JSON Lines (UTF-8)
      ┌─────────┴──────────┐                 ┌────────────────────────────┐
      │ ocr_worker.py      │                 │ formula_worker.py          │
      │ sidecar/.venv      │                 │ TexTeller .venv (Py3.13)   │
      │ RapidOCR +         │                 │ torch cu126 + texteller    │
      │ RapidTable +       │                 │ local hf_texteller model   │
      │ PyMuPDF (PDF pages)│                 │                            │
      └────────────────────┘                 └────────────────────────────┘
```

Workers are long-lived and load models once. Rust serializes requests per worker and waits for the matching `id`. Worker crash -> kill, mark status, respawn on next request. All Python invocations use `-u`, `PYTHONUTF8=1`, `PYTHONIOENCODING=utf-8`.

## 4. Worker JSONL protocol
Startup (worker -> Rust):
```json
{"type":"ready","text":true,"table":false,"warnings":["table model unavailable"]}
{"type":"fatal","error":"..."}
```
Request (Rust -> worker): `{"id": 7, "op": "text", "image": "C:\\Temp\\scanscan\\<uuid>.png", "engine": "rapid"}`
Response: `{"id": 7, "ok": true, "text": "...", "ms": 412}` or `{"id":7,"ok":false,"error":"..."}`.
Ops: `text` -> `text`; `table` -> `rows: string[][]`, `html`; `formula` -> `latex`; `pdf_info` -> `pageCount`; `pdf_page` -> `png` (base64), `width`, `height`, `pageIndex`; `ping` -> `pong`.
Images are passed by **temporary ASCII path** (Python/OpenCV is unreliable on CJK paths). Rust writes the image to `%TEMP%\scanscan\<uuid>.png` and removes it after the reply. RapidTable is initialised with the vendored model path; RapidOCR models ship inside the `rapidocr` wheel.
Temporary paths are ASCII by construction.

## 5. Tauri commands (IPC contract)
- `load_clipboard_image() -> ImagePayload` — arboard image, PNG bytes stored in Rust; returns `{id,width,height,dataUrl}`.
- `pick_input() -> Option<LoadedInput>`; `load_input_path(path) -> LoadedInput` (image or PDF by extension/`%PDF-` magic).
- `load_pdf_page(docId, pageIndex) -> ImagePayload` — render/load one PDF page.
- `recognize_text(imageId, engine?) -> {text, engine, ms, copied}`.
- `recognize_formula(imageId) -> {latex, ms}`.
- `recognize_table(imageId) -> {rows, html, ms}`.
- `copy_text(text) -> ()` — sets clipboard, emits toast.
- `save_table_txt(rows, delimiter) -> {path}`; `save_table_xlsx(rows) -> {path}`.
- `get_settings() -> Settings`; `update_settings(patch) -> Settings`.
- `get_runtime_status() -> {ocrWorker, formulaWorker, nativeOcr, gpu, warnings}`.
- Toast/window helpers: `notify`, `toast_hide`, `window_minimize`, `window_toggle_maximize`, `window_close`; toast window event `toast:show`.

`Settings`: `{autoCopy:true, textEngine:"rapid"|"native", tableDelimiter:"|", theme:"dark"|"light"|"system", formulaPython: string, formulaModelDir: string, ocrPython: string, preloadFormula:true}`. Persisted as JSON in `%APPDATA%\com.scanscan.desktop\settings.json`.

## 6. Windows & interaction design requirements
- Main window: frameless, 1180x780 (min 980x660), custom titlebar with drag region + min/max/close; resizable. (Window size/position persistence is a v1.1 item.)
- Layout: compact left rail (brand + mode switch + settings), content workspace split into source card (left/upper) and result card (right/lower). Paste button, file picker, drop zone, image/PDF preview with dimensions or a PDF page pager.
- Empty state teaches paste/drop/pick (images or PDF) and the global hotkey. Loading state uses skeleton/progress, never a frozen UI. PDF pager shows current/total page; PageUp/PageDown also switch pages.
- Text result: editable textarea, char/line counters, copy button, engine badge, elapsed ms. Auto-copy happens in Rust immediately after success (setting on).
- Formula result: LaTeX source + rendered math preview (KaTeX), copy button, GPU badge.
- Table result: editable table grid + plain-text preview using current delimiter + export buttons. Delimiter input default `|`; empty result is an error state with a hint to crop tighter.
- Settings: slide-over panel; auto-copy, text engine, table delimiter, theme, paths for OCR venv and TexTeller, hotkey display, diagnostic status.
- Toast: separate 340x92 transparent always-on-top window, bottom-right above taskbar, no taskbar entry, non-focusable if possible. Text "已复制到剪贴板". Progress bar fills exactly over 3000 ms with a subtle shimmer, then window hides. No click required.
- Accessibility: visible focus rings, keyboard reachable controls, contrast >= 4.5:1 for text, prefers-reduced-motion fallback (bar still must complete in 3 s).
- Aesthetic direction: premium "optical lab / paper" tool, dark-first, restrained accent, generous whitespace, precise typography; avoid generic purple SaaS gradients and emoji-heavy UI. Claude supplies the final visual spec.

## 7. Repo layout
```
ScanScan/
├─ README.md                  # 中文使用/构建文档
├─ AGENTS.md                  # English agent guide
├─ File_Scan.md               # file map & verification snapshot
├─ docs/DESIGN.md             # this spec
├─ docs/research/OCR_RESEARCH.md
├─ .ai_handoff/               # cross-agent handoffs (gitignored)
├─ package.json / vite.config.ts / tsconfig.json
├─ index.html                 # main window
├─ toast.html                 # toast window
├─ src/                       # React + CSS
├─ sidecar/                   # Python workers + requirements + .venv (gitignored)
├─ src-tauri/                 # Cargo, tauri.conf.json, Rust modules, icons
└─ assets/                    # sample images
```

## 8. Verification / acceptance
1. `cargo build --release` (MSVC via vcvars64) and `npm run build` pass; `tauri build` produces `scanscan.exe`; app starts with no console window.
2. Text: paste a generated Chinese screenshot -> recognized text (manual truth check), auto-copied, toast visible 3 s with progress completing at hide. Windows OCR smoke test passes on the sample; RapidOCR accuracy is the reference.
3. Formula: sample formula image -> plausible LaTeX; copy works; worker model loads once; second call faster.
4. Table: sample 3x4 table image -> correct rows; TXT uses chosen delimiter; XLSX opens and is formatted.
5. Global hotkey with clipboard image performs OCR without showing the main window.
6. PDF: pick/drag a multi-page PDF -> first page preview with pager; page change re-renders; text/formula/table recognize the current page.
7. Settings persist across restart; OCR worker status is visible; killing the worker recovers on next request.

## 9. Non-goals (v1)
Screen-region screenshot capture, PDF password handling, all-page batch recognition, batch queue, cloud APIs, auto-update, code signing, MSI installer packaging (documented as follow-up), macOS/Linux.

## 10. Environment facts (verified 2026-12-02)
- Windows, AMD Ryzen 7 5800X, RTX 3070 8 GB, WebView2 158, VS Community at `D:\Code\VisualStudio_Community` with MSVC 14.52; Rust 1.98.1 MSVC.
- Node 24.20, npm registry reachable; Python 3.14 system, 3.13 available for sidecar; TexTeller venv Python 3.13.15 with torch 2.14.0+cu126.
- Windows OCR packs installed: zh-cn, en-us, de-de.
- TexTeller model dir `D:\Code\Project\Python\TexTeller\hf_texteller` (~1.1 GB); GPU smoke-tested previously.