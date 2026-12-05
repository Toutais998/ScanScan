# AGENTS.md — ScanScan

Guidance for AI agents and humans working in this repository. Read this file first.

## 1. Project overview

ScanScan is a local-only desktop OCR workbench for **Windows 11 and macOS**. It recognizes:

- **Text** from screenshots/images, auto-copies to the system clipboard, and shows a 3-second toast with a progress bar.
- **Formulas** from images to LaTeX through a locally deployed TexTeller model.
- **Tables** from cropped images, editable in a grid, exported as TXT (configurable delimiter, default `|`) or XLSX.
- **PDF documents** dropped/picked into the app; pdfjs renders pages locally, the workspace batches 10 pages at a time in current order and merges the text as `--- 第 X 页 ---` blocks.

The app is built with **Tauri 2 + Rust** (native shell, clipboard, tray, global hotkey, XLSX, Windows OCR) and **React 19 + TypeScript + Vite** (UI). Recognition runs in long-lived Python sidecars: RapidOCR + RapidTable for text/tables, and TexTeller + PyTorch for formulas.

Everything is offline at runtime. Do not add telemetry, cloud OCR, login, or network calls.

## 2. Verified environment facts

### Windows 11 x64 (original target)

- Windows 11 x64, AMD Ryzen 7 5800X, NVIDIA RTX 3070 8 GB, WebView2 158.x.
- Rust 1.98+ MSVC (`x86_64-pc-windows-msvc`).
- Visual Studio Community is installed at `D:\Code\VisualStudio_Community`; MSVC 14.52. `vcvars64.bat` is at `D:\Code\VisualStudio_Community\VC\Auxiliary\Build\vcvars64.bat`.
- Node.js 24.20, npm available.
- System Python is 3.14. The sidecar must use Python **3.13** (`py -3.13`); the TexTeller venv is Python 3.13.15 with torch 2.14.0+cu126.
- TexTeller lives at `D:\Code\Project\Python\TexTeller` with `.venv` and `hf_texteller` (~1.1 GB). It is the user's existing deployment; do not recreate or upgrade its packages casually.
- Windows OCR language packs present: zh-cn, en-us, de-de.

### macOS (port target)

- macOS 27.2.1 arm64, Apple Silicon; Xcode Command Line Tools at `/Library/Developer/CommandLineTools`.
- Rust 1.98.1 `aarch64-apple-darwin`; Node.js 26.13.1 / npm 11.20.0.
- Sidecar venv: `uv venv --python 3.13 sidecar/.venv` (CPython 3.13.18) + `uv pip install -r sidecar/requirements.txt`; onnxruntime 1.32.0 arm64 verified. A copy lives at `~/.scanscan/sidecar-venv` (231 MB) so the installed `.app` keeps working when the checkout is renamed.
- TexTeller is deployed at `/Users/huzirui/Desktop/Code/Python/TexTeller` (1.6 GB): venv `.venv` = **Python 3.14.10**, torch 2.14.0 + torchvision 0.29.0 + transformers 4.47.0 + texteller 1.0.2. `torch.backends.mps.is_available()` = true.
- There is **no** `hf_texteller/` directory on macOS; weights live only in `~/.cache/huggingface/hub/models--OleehyO--TexTeller` (1.1 GB). `load_model(None)` resolves the default repo `OleehyO/TexTeller` from that cache with `HF_HUB_OFFLINE=1`.
- Verified macOS formula latency (sample `assets/samples/formula.png`, beams=4): model load ~7.6-10.4 s, MPS inference **5.3-6.7 s**; CPU is ~11 s. beams=1 misreads `-\infty` (`\cdots`), so the GUI default stays beams=4; users may lower it in Settings only knowingly.

## 3. Repository layout

```text
ScanScan/
├─ README.md                     Chinese user/build documentation
├─ AGENTS.md                     this file (English)
├─ File_Scan.md                  file inventory + verification snapshot
├─ docs/DESIGN.md                design spec and IPC contract
├─ docs/research/                OCR selection research
├─ docs/reviews/                 independent review reports
├─ docs/handoff/                 cross-platform migration handoff (Chinese)
├─ .ai_handoff/                  cross-agent handoff packets (gitignored)
├─ index.html / toast.html       Vite multi-page entries
├─ src/                          React app, components, icons, styles
├─ src-tauri/                    Cargo/Tauri app, config, icons, capabilities
│  ├─ tauri.conf.json            Windows/general config — DO NOT change for macOS
│  └─ tauri.macos.conf.json      macOS-only overlay (bundle.active, .app target, .icns,
│                                bundle.resources -> Resources/sidecar)
├─ sidecar/                      ocr_worker.py, formula_worker.py, requirements, models, .venv
│  └─ tools/                     test_workers.py, headless_mcp.py (GUI-free stdio MCP server), test_headless_mcp.py
├─ assets/samples/               Chinese text/table/formula smoke-test images
├─ scripts/                      build icons + smoke/E2E scripts
└─ screenshots/                  actual UI screenshots from E2E runs
```

Root documentation whitelist: only `README*`, `AGENTS*`, and `File_Scan*` may live in the repository root. Any other documentation belongs under `docs/`.

Key backend modules:

| File | Responsibility |
| --- | --- |
| `src-tauri/src/lib.rs` | Tauri builder, app state, tray, global shortcut, diagnostics, window close behavior |
| `src-tauri/src/commands.rs` | invoke commands, text/formula/table orchestration, auto-copy + toast |
| `src-tauri/src/workers.rs` | Python process manager, JSONL protocol, restart, temp images, status |
| `src-tauri/src/native_ocr.rs` | Windows.Media.Ocr via `windows` 0.62 (BGRA bitmap, zh-first language choice, normalisation) — **Windows only** |
| `src-tauri/src/native_ocr_stub.rs` | non-Windows stand-in for `native_ocr`: same API, always `Err` |
| `src-tauri/src/toast.rs` | toast window placement, `WS_EX_NOACTIVATE` (Win32) / focusable-off (macOS), 3 s auto-hide |
| `src-tauri/src/settings.rs` | settings JSON defaults/load/save, platform-aware venv Python paths |
| `src-tauri/src/images.rs` | clipboard/file images, PNG + preview data URL, in-memory store |
| `src-tauri/src/export.rs` | TXT and formatted XLSX save dialogs |

## 4. Cross-platform guardrails (mandatory)

1. **Never put a Windows-only dependency in `[dependencies]`.** OS-specific crates go under `[target.'cfg(windows)'.dependencies]` (the `windows` crate lives there today).
2. **Never call a Win32/WinRT API outside a `#[cfg(windows)]` block.** Existing pattern: `toast.rs` splits `work_area` / `make_no_activate` / foreground restore per platform; `workers.rs` splits `taskkill` vs `kill -9` and `CREATE_NO_WINDOW`; `commands.rs` splits `GetClipboardSequenceNumber`.
3. **Keep module APIs identical across platforms.** `native_ocr` is swapped by `#[cfg]` + `#[path = "native_ocr_stub.rs"]`; callers in `commands.rs`/`lib.rs` must never need edits.
4. **Windows behaviour is the contract.** Any change touching a Win32 branch must preserve the exact calls, flags, and ordering. Prefer adding a `#[cfg(not(windows))]` sibling over refactoring shared code.
5. **Do not change `src-tauri/tauri.conf.json` to support macOS.** Put macOS-only bundle settings in `src-tauri/tauri.macos.conf.json` and build with `--config`. `bundle.active` MUST stay `false` in the base config.
6. **Do not add a CLI-managed Tauri feature to `Cargo.toml`.** `tauri-build` validates the `tauri` feature allowlist against `tauri.conf.json` on every build; mismatches fail both platforms. In particular `macos-private-api` is a no-op since Tauri 2.12.1 and must not be declared.
7. **Platform path rules:** venv interpreters are `Scripts/python.exe` on Windows and `bin/python3` on macOS (`settings.rs::python_in_venv`); temp-dir fallbacks are `C:\ProgramData\ScanScan\tmp` and `/tmp/scanscan`; never hardcode `D:\` defaults outside `#[cfg(windows)]`.
8. **Build out of tree.** Use `CARGO_TARGET_DIR=/tmp/scanscan-target` for macOS builds so no `target/` or `bundle/` residue lands in the repository.
9. **Bundle identifier** is `com.scanscan.desktop` and must stay stable on both platforms; the macOS bundle needs `icons/icon.icns`.

## 5. Build and run

### Windows

Always build the Rust side inside an MSVC environment:

```powershell
# Option A: helper script (locates MSVC/vcvars itself, keeps shortcuts untouched)
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Build-ScanScan.ps1

# Option B: manual vcvars
$bat = "D:\Code\VisualStudio_Community\VC\Auxiliary\Build\vcvars64.bat"
cmd /c "call `"$bat`" >nul 2>&1 && npm run tauri build"
```

- Release output: `src-tauri/target/release/scanscan.exe` (bundle.active is false on Windows; no installer yet). Keep this path stable: the user's desktop shortcut `C:\Users\Administrator\Desktop\scanscan.lnk` points at it.
- Debug output: `src-tauri/target/debug/scanscan.exe`.
- Frontend only: `npm run build` (runs `tsc --noEmit` then Vite).
- Dev: `npm run tauri dev` from a vcvars-initialized shell.

### macOS

```bash
npm install
uv venv --python 3.13 sidecar/.venv
uv pip install --python sidecar/.venv/bin/python3 -r sidecar/requirements.txt

CARGO_TARGET_DIR=/tmp/scanscan-target \
  npm run tauri build -- --config src-tauri/tauri.macos.conf.json

codesign --force --deep --sign - "/tmp/scanscan-target/release/bundle/macos/ScanScan.app"
cp -R "/tmp/scanscan-target/release/bundle/macos/ScanScan.app" /Applications/
open "/Applications/ScanScan.app"
```

- `tauri build` runs `beforeBuildCommand` (`npm run build`), so `dist/` is regenerated; delete it afterwards to keep the tree clean.
- The `.app` bundles sidecar **code + models** into `Contents/Resources/sidecar/` (map-form `bundle.resources` in the macOS overlay, so no `_up_` segment appears). `resolve_root()` probes, in order: `SCANSCAN_HOME` -> `Contents/Resources` -> `Contents/Resources/_up_` -> executable ancestry -> compile-time `CARGO_MANIFEST_DIR`.
- Python runtimes stay external: the OCR interpreter resolves via `SCANSCAN_OCR_PYTHON` -> `<root>/sidecar/.venv` -> `~/.scanscan/sidecar-venv` (macOS only; Windows keeps `<root>/sidecar/.venv/Scripts/python.exe`). Provision the fallback with `mkdir -p ~/.scanscan && cp -a sidecar/.venv ~/.scanscan/sidecar-venv`.
- TexTeller stays external and is discovered through `tex_root_candidates()`: repo-relative layouts, then `$HOME/Desktop/Code/Python/TexTeller`, `$HOME/Code/Python/TexTeller`, `$HOME/Projects/Python/TexTeller`, `$HOME/TexTeller` (macOS), then the Windows fallback.
- Ad-hoc signed builds are local-only; distribution needs Developer ID + notarization.

### Sidecar setup

```powershell
pwsh -ExecutionPolicy Bypass -File .\sidecar\setup_sidecar.ps1
```

Creates `sidecar\.venv` with Python 3.13, installs `rapidocr==3.10.0`, `rapid-table==3.0.2`, `tqdm`, keeps `sidecar\models\slanet-plus.onnx`, and warms RapidOCR. First run needs network; runtime recognition is offline.

### Windows localization and desktop integration

- Helper scripts live in `scripts/windows/`:
  - `Build-ScanScan.ps1` — locates MSVC/vcvars and builds release/debug; never touches shortcuts.
  - `Install-ScanScan.ps1` — preserves an existing desktop shortcut by default (hash must not change) and creates the Chinese Start Menu shortcut only if absent. `-RepairDesktopShortcut` is the only opt-in way to rebuild the desktop shortcut.
  - `Test-ScanScan.ps1` — verifies the exe, shortcuts, WebView2, sidecar/model paths, no deleted tracked files, darwin optional deps still present, and optional single-instance behavior.
  - `Test-PdfFlow.ps1` — drives the Windows PDF picker/workspace, runs a 3-page batch, and asserts the merged `--- 第 X 页 ---` clipboard text.
- Single-instance launch is enabled via `tauri-plugin-single-instance`; a second launch focuses the existing window instead of starting another tray + Python workers.
- Windows metadata/NSIS localization lives in `tauri.conf.json` (`publisher`, `copyright`, Chinese `shortDescription`/`longDescription`, `bundle.windows.nsis.languages = ["SimpChinese"]`). `bundle.active` stays `false`; do not enable an installer without bundling/pointing to the Python sidecar and TexTeller dependencies.
- Cross-platform preservation rule: never delete macOS/Linux files, platform-conditional configuration, or `package-lock.json` darwin optional dependencies while doing Windows work. `Test-ScanScan.ps1` checks that no tracked files are deleted and that darwin references remain.

## 6. Runtime architecture and invariants

- Frontend calls Rust with Tauri `invoke`. Images are stored in a Rust `ImageStore` keyed by UUID. Frontend receives a resized preview data URL; recognition never re-uploads large base64 images.
- Rust writes the original PNG to an **ASCII temp path** (`%TEMP%\scanscan\<uuid>.png`, fallback `C:\ProgramData\ScanScan\tmp`; macOS `/tmp/scanscan`) before calling Python. Python/OpenCV is unreliable on CJK paths. The temp file is deleted after every request.
- Python workers are long-lived and speak **one JSON object per line** on stdin/stdout. Requests carry an incrementing numeric `id`; responses echo it; `{"type":"ready",...}` is the startup handshake. Do not print anything except protocol JSON to stdout. Worker logs go to `SCANSCAN_WORKER_LOG`.
- RapidTable uses the vendored model at `sidecar/models/slanet-plus.onnx`; if missing, RapidTable would download it on first use, breaking offline. Keep the model committed/present.
- Settings default text engine is **`rapid`** (RapidOCR). Windows OCR is opt-in (`native`). Either engine auto-falls back to the other on error/empty output; on macOS the native engine always errors and RapidOCR takes over. Do not remove the fallback.
- Text auto-copy is performed in Rust and the success toast is shown from Rust. The global hotkey always copies, regardless of the main-window auto-copy setting.
- Formula worker sets `HF_HUB_OFFLINE=1` and `TRANSFORMERS_OFFLINE=1`. Never let it download from HuggingFace.
- `sidecar/tools/headless_mcp.py` is a GUI-free stdio JSON-RPC (MCP) entry that spawns the same two JSONL workers as child processes (one interpreter each) and exposes `ocr_formula` / `ocr_text_table` / `render_pdf_pages` / `set_formula_beams` / `get_config`. It keeps its own session `beams` default and never writes `settings.json`.
- The toast window is transparent, always-on-top, skip-taskbar, and must not steal focus. `toast.rs` sets `WS_EX_NOACTIVATE` and restores the previous foreground window on Windows; on macOS it uses `set_focusable(false)` + `set_ignore_cursor_events(true)` + `set_visible_on_all_workspaces(true)`. Keep this behavior.
- The main window close button hides to tray instead of exiting. Tray quit calls `app.exit(0)`.
- Single-instance is enforced by `tauri-plugin-single-instance`: the second launch calls `show_main` and exits, so there is only ever one tray icon and one pair of Python workers.
- PDF workspaces are frontend-only: `src/lib/pdf.ts` renders pages with pdfjs to PNG, sends base64 through `load_image_base64`, and recognizes **one page at a time**, so the 8-image `ImageStore` cap is never exceeded. Batches are always 10 pages in current order, merged as `--- 第 X 页 ---` blocks and copied to the clipboard. On Windows the PDF bridge commands (`read_file_base64`, `load_image_base64`, `pick_file_path`) run on the blocking thread pool so a 10-page batch does not block the WebView UI.
- macOS tray capture: `commands::capture_region` runs `/usr/sbin/screencapture -i -c` on a background thread, reads the clipboard image, shows/focuses the main window and emits `capture:ready`; `capture:cancelled` fires when the user presses Esc. macOS tray left-click triggers capture (tray-icon never emits `DoubleClick` on macOS); Windows left-click still shows the window.
- macOS chrome: the base `tauri.conf.json` keeps `decorations:false`; the macOS overlay enables `decorations:true` + `titleBarStyle:"Overlay"` + `hiddenTitle:true`, and `TitleBar.tsx` hides the custom window buttons (`IS_MAC` + `.titlebar--macos`, 76px left padding) so the native traffic lights never overlap content.

### Worker protocol (example)

```json
{"type":"ready","text":true,"table":true,"warnings":[],"initMs":820}
{"id":1,"op":"text","image":"C:\\Temp\\scanscan\\<uuid>.png"}
{"id":1,"ok":true,"text":"...","lines":["..."],"engine":"rapidocr","ms":648}
{"id":2,"op":"table","image":"C:\\Temp\\scanscan\\<uuid>.png"}
{"id":2,"ok":true,"rows":[["项目","数量"]],"html":"<table>...</table>","ms":448}
{"id":3,"op":"formula","image":"C:\\Temp\\scanscan\\<uuid>.png","beams":4}
{"id":3,"ok":true,"latex":"\\int ...","device":"cuda","ms":2015}
```

## 7. Configuration

- Settings file: `%APPDATA%\com.scanscan.desktop\settings.json` (Windows) / `~/Library/Application Support/com.scanscan.desktop/settings.json` (macOS); created on first settings change.
- Logs: `<config dir>/logs/ocr-worker.log`, `formula-worker.log`.
- Defaults are computed in `settings.rs`: `ocr_python` = `sidecar/.venv/Scripts/python.exe` (Windows), or on macOS `SCANSCAN_OCR_PYTHON` -> `<root>/sidecar/.venv/bin/python3` -> `~/.scanscan/sidecar-venv/bin/python3` (`ocr_python_default`).
- TexTeller root discovery (`tex_root_candidates`) tries, in order: `<root>/../Python/TexTeller` (macOS layout), `<root>/../../Python/TexTeller` (Windows layout), `$HOME/TexTeller`, then the platform fallback (`D:\Code\Project\Python\TexTeller` on Windows). The first candidate containing a `.venv` wins.
- `formula_model_dir` defaults to `<tex_root>/hf_texteller` only when that directory exists; otherwise it is empty, which means "use the TexTeller default repo from the offline HF cache". An explicitly empty value is preserved on non-Windows.
- `preload_formula` defaults to `cfg!(windows) || <resolved formula python>.is_file()`; every preload path (`ensure`) additionally degrades to status `unavailable` (never `error`) when the interpreter is missing, so the titlebar never shows a false `服务异常`.
- `formula_beams` (`formulaBeams` in JSON) is an integer 1-6, default **4**; it is read per formula request and forwarded as `"beams"`, so changing it never restarts the model. An old `settings.json` without the key loads as 4, and out-of-range values fall back to 4.
- Changing OCR/TexTeller paths in Settings restarts workers. Theme/engine/delimiter/beams changes apply immediately.
- `settings.json` persists absolute interpreter paths once the user edits any setting. After moving the checkout, delete that file (or re-pick the paths / set `SCANSCAN_OCR_PYTHON`) — defaults alone cannot override a saved value.
- The app's identifier is `com.scanscan.desktop`; product name is `ScanScan`.

## 8. Testing and verification

### Windows

```powershell
# Python workers (text + table + formula, reuses real samples)
& sidecar\.venv\Scripts\python.exe sidecar\tools\test_workers.py

# Native Windows OCR unit test
$bat = "D:\Code\VisualStudio_Community\VC\Auxiliary\Build\vcvars64.bat"
cmd /c "call `"$bat`" >nul 2>&1 && cargo test --manifest-path src-tauri\Cargo.toml --lib native_ocr -- --nocapture"

# Settings defaults (formula_beams legacy/missing/clamping)
cmd /c "call `"$bat`" >nul 2>&1 && cargo test --manifest-path src-tauri\Cargo.toml --lib settings -- --nocapture"

# Headless MCP server (protocol + 5 tools, ends with `SMOKE RESULT: PASS`)
& sidecar\.venv\Scripts\python.exe sidecar\tools\test_headless_mcp.py

# End-to-end: global hotkey, clipboard image, OCR, toast, clipboard result
pwsh -ExecutionPolicy Bypass -File .\scripts\e2e_smoke.ps1

# UI screenshots: text, formula, table, settings (drives the real window)
pwsh -ExecutionPolicy Bypass -File .\scripts\e2e_modes.ps1

# Windows PDF: native picker -> pdfjs workspace -> 3-page batch -> merged clipboard
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Test-PdfFlow.ps1
```

### macOS

```bash
npm run build
CARGO_TARGET_DIR=/tmp/scanscan-target cargo check --manifest-path src-tauri/Cargo.toml

# Worker smoke test (JSONL over stdin), no Windows APIs involved
printf '{"id":1,"op":"text","image":"%s"}\n' "$PWD/assets/samples/text_zh.png" | \
  sidecar/.venv/bin/python3 sidecar/ocr_worker.py
```

Expected results:

- `test_workers.py` prints `ok: true` for text, table, and formula; table rows must match the 4×5 sample.
- macOS worker smoke: `ready` with `text/table: true`, then a `text` result containing 星野/采购/验收 and a 4×5 `table` grid.
- `e2e_smoke.ps1` must end with `E2E RESULT: PASS`; clipboard text must contain 星野/采购/验收.
- `Test-PdfFlow.ps1` must print `PDF FLOW RESULT: PASS`; clipboard must contain `--- 第 1 页 ---` … `--- 第 3 页 ---`; screenshots `ui-pdf-workspace-windows.png` and `ui-pdf-batch-windows.png` evidence the Windows PDF workspace/batch.
- UI screenshots are written to `screenshots/`. Review them after any visual change.

## 9. Known pitfalls

1. **MSVC** (Windows): `link.exe`/`cl.exe` are not on PATH by default. Build via vcvars64 or an x64 Native Tools prompt.
2. **windows crate versions**: Tauri 2.13 depends on `windows` 0.62. Keep the direct `windows` dependency aligned with Tauri (`0.62` here) so `WebviewWindow::hwnd()` types match. The OCR blocking call on 0.62 is `.join()` (not `.get()`). The crate is Windows-target-only and must stay under `[target.'cfg(windows)'.dependencies]`.
3. **Tauri feature allowlist**: `tauri-build` compares the `tauri` dependency features with `tauri.conf.json`. A platform-only feature in either place breaks the other platform. Keep config and features in sync; `macos-private-api` is obsolete (no-op since 2.12.1).
4. **Toast focus**: on Windows a normal `show()` may activate the window; the code sets `WS_EX_NOACTIVATE` and restores the previous foreground HWND — test with a foreground app open. On macOS the toast cannot float above fullscreen Spaces without an `NSPanel`; document rather than add private-API crates.
5. **Long worker startup**: TexTeller model load takes 7-10 s. UI must stay interactive; do not add synchronous waits on the UI thread. Recognition commands already use `spawn_blocking`.
   - **macOS device**: the formula worker selects CUDA -> MPS -> CPU (`SCANSCAN_TEXTELLER_DEVICE` overrides). MPS is ~1.6x faster than CPU here. Do NOT implement an in-process MPS->CPU retry: `img2latex` moves the shared model in place, so a failed transfer can leave mixed device placement; use a fresh worker instead. The GUI default for `beams` must stay 4 - beams=1 visibly misreads `-\infty`; the Settings control (1-6) is user opt-in, and MCP clients may override it per call without touching the GUI value.
6. **Windows OCR quality**: it is fast but can misread Chinese characters and normalise punctuation. Keep RapidOCR as the default; do not switch defaults based only on latency.
7. **Clipboard image**: arboard returns RGBA; the app converts to PNG and uses Windows OCR BGRA compositing on white. Do not assume the clipboard has an image; return the friendly error.
8. **CJK paths**: never pass a CJK path to Python/OpenCV. Always use the ASCII temp-file helper.
9. **RapidTable**: `rapid-table 3.0.2` forgets to declare `tqdm`; `setup_sidecar.ps1`/requirements install it explicitly. The vendored model avoids first-run downloads.
10. **Pinned versions**: `texteller==1.0.2` pairs with `transformers==4.47.0`; do not upgrade them casually. Re-run the formula smoke test after any change to the TexTeller environment.
11. **Offline**: no runtime network calls. If a dependency tries to download a model, preload/vendor it in `sidecar/models` or the package cache.
12. **CSP**: `tauri.conf.json` allows `ipc:`/`http://ipc.localhost` and Vite dev HTTP/WS. If IPC or HMR breaks, inspect the CSP and capabilities before disabling security.
13. **Screenshot scripts steal focus?** They run in one STA PowerShell process and use `PrintWindow` where possible. Do not reintroduce child `powershell.exe` consoles for SendKeys.
14. **macOS bundle resolution**: a `.app` in `/Applications` runs from `Contents/Resources/sidecar` (bundled code+models) and does NOT need the checkout. Only the Python runtimes are external (`~/.scanscan/sidecar-venv`, TexTeller venv). If a renamed checkout still breaks, check the interpreter paths first; `SCANSCAN_HOME` is a last-resort override pointing at a directory that contains `sidecar/ocr_worker.py`.
15. **Bundled resources are snapshots**: `Resources/sidecar/*.py` is copied at build time. Any change to `sidecar/` only reaches `/Applications/ScanScan.app` after a rebuild + reinstall.
16. **pdfjs worker**: `src/lib/pdf.ts` imports `pdfjs-dist/build/pdf.worker.mjs?url`; keep that exact form so Vite emits the worker asset. Rendering needs a real DOM canvas, so PDF helpers must not run inside a Web Worker.
17. **macOS screen recording**: `screencapture -i` needs the Screen Recording permission for `ScanScan.app`. When missing, capture returns non-zero and the app emits `capture:cancelled`; the user must enable it in System Settings → Privacy & Security → Screen Recording.

## 10. UI/UX rules

- Follow the visual spec produced by Claude (`.ai_handoff/20261202_180031_T001_claude.md`) and the tokens in `src/styles/tokens.css`. Do not add raw hex values outside `tokens.css` (exceptions: titlebar close hover and shimmer rgba).
- Chinese UI copy, concise, no exclamation marks or emoji icons. Use the custom SVG icon set in `src/icons.tsx`.
- Dark-first, one teal accent, exactly one primary button per view. System fonts only; no web fonts.
- Keep all animations to opacity/transform/colour; the toast progress must remain exactly 3000 ms, including under `prefers-reduced-motion`.
- Every interactive control needs a visible `:focus-visible` ring and an accessible name. Settings drawer closes on Esc/scrim.
- Table cells are editable; preserve keyboard navigation (arrows/Enter/Tab handling in `ResultPane.tsx`).
- macOS: the window now uses the native overlay titlebar with **top-left traffic lights**; the custom top-right window buttons are hidden on macOS (`IS_MAC`). Keep `data-tauri-drag-region` on the brand/drag spacer and the 76px left padding so traffic lights never overlap the brand or status chip.
- Windows: keep the original borderless window and the custom top-right minimize/maximize/close buttons untouched.

## 11. Agent handoff workflow

This project follows the global multi-agent protocol:

- All cross-agent work goes through `.ai_handoff/`; the registry is `.ai_handoff/INDEX.md`.
- Handoff packets are English, < 400 words, with objective, exact files/line context, hard acceptance criteria, and a Section 4 for the worker to fill + Status transition.
- Claude Code is used for UI design/spec and visual review; Codex (`gpt-6.2-sol`) for implementation/audit; `agy` for one-shot read-only architecture review (single process, `< /dev/null`, no `--mode plan`).
- External CLIs must be non-interactive: always append `< /dev/null`, resolve Homebrew/mise PATH, and preserve the local proxy variables.
- If a CLI fails twice, hits a rate limit, or stalls past the circuit breaker, terminate it, log the fallback in `.ai_handoff/INDEX.md`, and finish with DSH instead of retrying with `--resume`.
- After a handoff completes, read Section 4, verify changes, then update `INDEX.md` status to VERIFIED (or BLOCKED with reason).

## 12. Git workflow and commit convention (mandatory)

**每次更新后都必须使用简体中文撰写提交信息并提交 Git (All future updates must be committed to Git with Simplified Chinese commit messages).**

- Every change set ends with a local `git commit` whose message is written in **Simplified Chinese**.
- Use a structured message: a short summary line, then a body listing what changed and how it was verified.
- Do not commit build artifacts, `dist/`, `target/`, `.venv/`, `.ai_handoff/`, or `*.app`; they are gitignored.
- Do not force-push unless the branch is clean and verified; never rewrite published history.
- Keep the root documentation whitelist: only `README*`, `AGENTS*`, `File_Scan*`.

## 13. Definition of done

- [ ] `npm run build` passes (TypeScript + Vite).
- [ ] `cargo check --manifest-path src-tauri/Cargo.toml` passes inside vcvars (Windows) **and** on macOS.
- [ ] `cargo test --lib native_ocr` passes (Windows).
- [ ] `test_workers.py` returns ok for text/table/formula (Windows); macOS worker smoke returns text + table.
- [ ] `test_headless_mcp.py` ends with `SMOKE RESULT: PASS`; `cargo test --lib settings` passes with a legacy `settings.json` lacking `formulaBeams` (defaults to 4).
- [ ] macOS formula worker reaches `ready` with `device=mps` and returns correct LaTeX for `assets/samples/formula.png` in <= 15 s.
- [ ] `e2e_smoke.ps1` ends with `E2E RESULT: PASS` (hotkey + clipboard + toast).
- [ ] Windows: launching the exe twice keeps one instance and focuses the existing window.
- [ ] Windows PDF: native picker opens `sample_multipage.pdf`, batch completes all 3 pages, merged page-marked text is auto-copied.
- [ ] UI screenshots in `screenshots/` reviewed for regressions.
- [ ] macOS `.app` built, ad-hoc signed, installed in `/Applications`, and launches; `Contents/Resources/sidecar` exists and the app still works with the repo `sidecar/` renamed away.
- [ ] README / File_Scan / this file updated for changed behavior.
- [ ] PDF: open a multi-page PDF, run batch 1 (<=10 pages), verify the merged `--- 第 X 页 ---` text is auto-copied, then `继续识别` handles the next batch.
- [ ] PDF: rotating/reordering inside the current batch switches the primary button to `重新识别当前 10 页`.
- [ ] Mode switch keeps the loaded image/PDF and re-runs OCR in the new mode.
- [ ] macOS: tray left-click starts a region capture, Esc emits `capture:cancelled`, and capture success auto-recognizes.
- [ ] macOS: native traffic lights visible, custom window buttons hidden, `file Contents/MacOS/scanscan` reports arm64.
- [ ] All changes committed locally with a Simplified Chinese commit message.
- [ ] No runtime network dependency introduced; no secrets; no CJK temp paths.
