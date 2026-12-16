# ScanScan — Desktop OCR Workbench Design Spec (v1)

> Status: approved-for-build by direct user request (2026-12-02). Architecture decisions were delegated to the Lead + Codex review. This file records the original v1 design baseline; later milestones added macOS support, PDF workspaces, tray capture, formula `beams`, and the headless MCP server. For current behavior and contracts see `README.md`, `AGENTS.md`, and `File_Scan.md`.

## 1. Product outcome
A fast, offline Windows 11 desktop recognition workbench. One main window, three modes:

| Mode | Input | Output | Primary action |
| --- | --- | --- | --- |
| 文本识别 Text | image from clipboard / file picker / drag-drop | plain text (editable) | auto-copy to Windows clipboard + 3 s toast |
| 公式识别 Formula | image | LaTeX (copyable, rendered preview) | copy LaTeX |
| 表格识别 Table | cropped table image | rows grid (editable) | export TXT (delimiter, default `|`) or XLSX |

Global hotkey `Alt+Shift+O`: read image from clipboard, OCR text, copy result, show toast — without opening the main window. Tray menu offers Show / OCR clipboard / Quit.

## 2. Stack decision
- Shell: **Tauri 2 + Rust (MSVC)**; WebView2 runtime already present on the target machine. Small binary, native window/clipboard/tray/hotkey, fast IPC.
- UI: **React 19 + TypeScript + Vite**, plain CSS design tokens (no UI kit), KaTeX for formula rendering.
- Text OCR:
  - Default **RapidOCR 3.10 (PP-OCRv6 small, ONNXRuntime)** in the Python worker. Measured warm inference 0.6–3.1 s and clearly better Chinese character/punctuation accuracy than Windows OCR on the sample.
  - Optional **Windows.Media.Ocr** through the `windows` crate as the fast path (installed recognizers: `zh-CN`, `en-US`, `de-DE`). Measured 0.10 s on the same sample, but it misread characters and normalised punctuation aggressively; therefore it is opt-in, not the default. Either engine auto-falls back to the other on error/empty output.
- Table: **RapidTable 3.0.2 (SLANet_plus, ONNX)** in the Python worker; recognition input is a cropped table image. Output HTML is normalized to a rectangular `Vec<Vec<String>>` in Python. The 7.4 MB ONNX model is vendored at `sidecar/models/slanet-plus.onnx` so first use works offline.
- Formula: persistent Python worker launched with the existing TexTeller venv (Windows: `D:\Code\Project\Python\TexTeller\.venv\Scripts\python.exe` + local `hf_texteller`; macOS: auto-detected `../Python/TexTeller/.venv/bin/python3` + offline HuggingFace cache). Device priority CUDA -> MPS -> CPU, overridable with `SCANSCAN_TEXTELLER_DEVICE`.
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
      │ RapidTable         │                 │ local hf_texteller model   │
      └────────────────────┘                 └────────────────────────────┘
```

Workers are long-lived and load models once. Rust serializes requests per worker and waits for the matching `id`. Worker crash -> kill, mark status, respawn on next request. All Python invocations use `-u`, `PYTHONUTF8=1`, `PYTHONIOENCODING=utf-8`.

Single instance: `tauri-plugin-single-instance` focuses the existing main window on a second launch, so only one tray icon and one worker pair ever run.

## 4. Worker JSONL protocol
Startup (worker -> Rust):
```json
{"type":"ready","text":true,"table":false,"warnings":["table model unavailable"]}
{"type":"fatal","error":"..."}
```
Request (Rust -> worker): `{"id": 7, "op": "text", "image": "C:\\Temp\\scanscan\\<uuid>.png", "engine": "rapid"}`
Response: `{"id": 7, "ok": true, "text": "...", "ms": 412}` or `{"id":7,"ok":false,"error":"..."}`.
Ops: `text` -> `text`; `table` -> `rows: string[][]`, `html`; `formula` -> `latex`; `ping` -> `pong`.
Images are passed by **temporary ASCII path** (Python/OpenCV is unreliable on CJK paths). Rust writes the image to `%TEMP%\scanscan\<uuid>.png` and removes it after the reply. RapidTable is initialised with the vendored model path; RapidOCR models ship inside the `rapidocr` wheel.
Temporary paths are ASCII by construction.

## 5. Tauri commands (IPC contract)
- `load_clipboard_image() -> ImagePayload` — arboard image, PNG bytes stored in Rust; returns `{id,width,height,dataUrl}`.
- `pick_image() -> Option<ImagePayload>`; `load_image_path(path) -> ImagePayload` (drag-drop / recent file).
- `recognize_text(imageId, engine?) -> {text, engine, ms, copied}`.
- `recognize_formula(imageId) -> {latex, ms}`.
- `recognize_table(imageId) -> {rows, html, ms}`.
- `copy_text(text) -> ()` — sets clipboard, emits toast.
- `save_table_txt(rows, delimiter) -> {path}`; `save_table_xlsx(rows) -> {path}`.
- `get_settings() -> Settings`; `update_settings(patch) -> Settings`.
- `get_runtime_status() -> {ocrWorker, formulaWorker, nativeOcr, gpu, warnings}`.
- Toast/window helpers: `notify`, `toast_hide`, `window_minimize`, `window_toggle_maximize`, `window_close`; toast window event `toast:show`.

`Settings`: `{autoCopy:true, textEngine:"rapid"|"native", tableDelimiter:"|", theme:"dark"|"light"|"system", formulaPython: string, formulaModelDir: string, ocrPython: string, preloadFormula: bool}`. Persisted as JSON in `%APPDATA%\com.scanscan.desktop\settings.json` (macOS: `~/Library/Application Support/com.scanscan.desktop/settings.json`).

`preloadFormula` defaults to `cfg!(windows) || <resolved TexTeller python>.is_file()`; an empty `formulaModelDir` means "use the TexTeller default repo from the offline HuggingFace cache".

## 6. Windows & interaction design requirements
- Main window: frameless, 1180x780 (min 980x660), custom titlebar with drag region + min/max/close; resizable. (Window size/position persistence is a v1.1 item.)
- Layout: compact left rail (brand + mode switch + settings), content workspace split into source card (left/upper) and result card (right/lower). Paste button, file picker, drop zone, image preview with dimensions.
- Empty state must teach the three input methods and the global hotkey. Loading state uses skeleton/progress, never a frozen UI.
- Text result: editable textarea, char/line counters, copy button, engine badge, elapsed ms. Auto-copy happens in Rust immediately after success (setting on).
- Formula result: LaTeX source + rendered math preview (KaTeX), copy button, GPU badge.
- Table result: editable table grid + plain-text preview using current delimiter + export buttons. Delimiter input default `|`; empty result is an error state with a hint to crop tighter.
- Settings: slide-over panel; auto-copy, text engine, table delimiter, theme, paths for OCR venv and TexTeller, hotkey display, diagnostic status.
- Toast: separate 340x92 transparent always-on-top window, bottom-right above taskbar, no taskbar entry, non-focusable if possible. Text "已复制到剪贴板". Progress bar fills exactly over 3000 ms with a subtle shimmer, then window hides. No click required.
- Accessibility: visible focus rings, keyboard reachable controls, contrast >= 4.5:1 for text, prefers-reduced-motion fallback (bar still must complete in 3 s).
- Aesthetic direction: premium "optical lab / paper" tool, dark-first, restrained accent, generous whitespace, precise typography; avoid generic purple SaaS gradients and emoji-heavy UI. Claude supplies the final visual spec.

## 6.1 PDF multi-page workspace (2026-12-04)

- `src/lib/pdf.ts` loads a PDF from base64 (`loadPdfFromBase64`), renders a page to PNG (`renderPagePngBase64`, `OCR_SCALE = 2`) and merges recognized text as `--- 第 X 页 ---` blocks.
- `PdfWorkspace.tsx` renders the thumbnail grid: page badge (current order), batch highlight (`[batchStart, batchEnd)`), drag reorder (HTML5 DnD) and per-page 90° rotation; rotating re-renders the thumbnail so the rotation is baked into the OCR input.
- Batch state machine lives in `App.tsx`: 10 pages per batch in current order; `initial` -> `开始识别（第 X–Y 页）`, `dirty` (order/rotation changed in batch) -> `重新识别当前 10 页`, `batch-done` -> `继续识别（第 X–Y 页）`, `all-done` -> disabled `全部识别完成`.
- Pages are recognized sequentially (render -> `load_image_base64` -> `recognize_*`), so the 8-image `ImageStore` never overflows. After every batch the merged result is copied to the clipboard.

## 6.2 macOS tray capture and native chrome (2026-12-04)

- Tray: right-click menu (first item `区域截屏识别`), left click starts capture on macOS (`tray-icon` never emits `DoubleClick` on macOS); Windows keeps left-click = show window.
- `commands::capture_region` runs `/usr/sbin/screencapture -i -c`, reads the clipboard image, shows/focuses the main window and emits `capture:ready`; `capture:cancelled` on Esc.
- The macOS overlay enables `decorations:true` + `titleBarStyle:"Overlay"` + `hiddenTitle:true`; `TitleBar.tsx` hides the custom window buttons on macOS and reserves 76px for the native traffic lights. The base `tauri.conf.json` is untouched (Windows keeps `decorations:false`).
- A standard macOS app menu (应用 / 编辑 / 窗口) is registered under `#[cfg(target_os = "macos")]` so native copy/paste/undo shortcuts work inside the webview.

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
├─ sidecar/                   # Python workers + requirements + models + .venv (gitignored)
├─ src-tauri/                 # Cargo, tauri.conf.json, tauri.macos.conf.json, Rust modules, icons
└─ assets/                    # sample images
```

## 8. Verification / acceptance
1. `cargo build --release` (MSVC via vcvars64) and `npm run build` pass; `tauri build` produces `scanscan.exe`; app starts with no console window.
2. Text: paste a generated Chinese screenshot -> recognized text (manual truth check), auto-copied, toast visible 3 s with progress completing at hide. Windows OCR smoke test passes on the sample; RapidOCR accuracy is the reference.
3. Formula: sample formula image -> plausible LaTeX; copy works; worker model loads once; second call faster.
4. Table: sample 3x4 table image -> correct rows; TXT uses chosen delimiter; XLSX opens and is formatted.
5. Global hotkey with clipboard image performs OCR without showing the main window.
6. Settings persist across restart; OCR worker status is visible; killing the worker recovers on next request.

## 9. Non-goals (v1)
Screen-region screenshot capture, PDF import, batch queue, cloud APIs, auto-update, code signing, MSI installer packaging (documented as follow-up), Linux.

> **2026-12-04 update: macOS is no longer a non-goal.** The macOS port (arm64 `aarch64-apple-darwin`, `.app` bundle, ad-hoc signed) is implemented. Windows behaviour is preserved; macOS-only bundle settings live in `src-tauri/tauri.macos.conf.json`. See [`Docs/HANDOFF_SUMMARY.md`](HANDOFF_SUMMARY.md) and `AGENTS.md` §4 for the cross-platform guardrails.

### 9.1 macOS self-contained bundle (2026-12-04)

- `src-tauri/tauri.macos.conf.json` declares a map-form `bundle.resources` so the sidecar **code and model** land in `Contents/Resources/sidecar/` (map form avoids the `_up_` segment that `../` array entries produce).
- `resolve_root()` probes `SCANSCAN_HOME` -> `resource_dir` -> `resource_dir/_up_` -> executable ancestry -> compile-time `CARGO_MANIFEST_DIR`. The bundled app therefore runs without the checkout.
- Python runtimes remain external by design: OCR interpreter = `SCANSCAN_OCR_PYTHON` or `<root>/sidecar/.venv` or `~/.scanscan/sidecar-venv`; TexTeller venv + `~/.cache/huggingface` are discovered from `$HOME` candidates. Nothing heavyweight is copied into the bundle (14.4 MB total).

## 10. Environment facts (verified 2026-12-02)
- Windows, AMD Ryzen 7 5800X, RTX 3070 8 GB, WebView2 158, VS Community at `D:\Code\VisualStudio_Community` with MSVC 14.52; Rust 1.98.1 MSVC.
- Node 24.20, npm registry reachable; Python 3.14 system, 3.13 available for sidecar; TexTeller venv Python 3.13.15 with torch 2.14.0+cu126.
- Windows OCR packs installed: zh-cn, en-us, de-de.
- TexTeller model dir `D:\Code\Project\Python\TexTeller\hf_texteller` (~1.1 GB); GPU smoke-tested previously.
- macOS (2026-12-04): TexTeller under an external `$HOME/.../Python/TexTeller` checkout (discovered via `tex_root_candidates()`), Python 3.14 + torch 2.14 (MPS), weights in `~/.cache/huggingface/hub/models--OleehyO--TexTeller` (1.1 GB). MPS inference 5.3-6.7 s/figure at beams=4 after a 7.6-10.4 s model load.