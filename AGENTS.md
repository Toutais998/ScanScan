# AGENTS.md — ScanScan

Guidance for AI agents and humans working in this repository. Read this file first.

## 1. Project overview

ScanScan is a local-only Windows 11 desktop OCR workbench. It recognizes:

- **Text** from screenshots/images, auto-copies to the Windows clipboard, and shows a 3-second toast with a progress bar.
- **Formulas** from images to LaTeX through the locally deployed TexTeller model.
- **Tables** from cropped images, editable in a grid, exported as TXT (configurable delimiter, default `|`) or XLSX.

The app is built with **Tauri 2 + Rust** (native shell, clipboard, tray, global hotkey, XLSX, Windows OCR) and **React 19 + TypeScript + Vite** (UI). Recognition runs in long-lived Python sidecars: RapidOCR + RapidTable for text/tables, and TexTeller + PyTorch CUDA for formulas.

Everything is offline at runtime. Do not add telemetry, cloud OCR, login, or network calls.

## 2. Verified environment facts

- Windows 11 x64, AMD Ryzen 7 5800X, NVIDIA RTX 3070 8 GB, WebView2 158.x.
- Rust 1.98+ MSVC (`x86_64-pc-windows-msvc`).
- Visual Studio Community is installed at `D:\Code\VisualStudio_Community`; MSVC 14.52. `vcvars64.bat` is at `D:\Code\VisualStudio_Community\VC\Auxiliary\Build\vcvars64.bat`.
- Node.js 24.20, npm available.
- System Python is 3.14. The sidecar must use Python **3.13** (`py -3.13`); the TexTeller venv is Python 3.13.15 with torch 2.14.0+cu126.
- TexTeller lives at `D:\Code\Project\Python\TexTeller` with `.venv` and `hf_texteller` (~1.1 GB). It is the user’s existing deployment; do not recreate or upgrade its packages casually.
- Windows OCR language packs present: zh-cn, en-us, de-de.

## 3. Repository layout

```text
ScanScan/
├─ README.md                     Chinese user/build documentation
├─ AGENTS.md                     this file (English)
├─ File_Scan.md                  file inventory + verification snapshot
├─ docs/DESIGN.md                design spec and IPC contract
├─ docs/research/                OCR selection research
├─ docs/reviews/                 independent review reports
├─ .ai_handoff/                  cross-agent handoff packets (gitignored)
├─ index.html / toast.html       Vite multi-page entries
├─ src/                          React app, components, icons, styles
├─ src-tauri/                    Cargo/Tauri app, config, icons, capabilities
├─ sidecar/                      ocr_worker.py, formula_worker.py, requirements, models
├─ assets/samples/               Chinese text/table/formula smoke-test images
├─ scripts/                      build icons + smoke/E2E scripts
└─ screenshots/                  actual UI screenshots from E2E runs
```

Key backend modules:

| File | Responsibility |
| --- | --- |
| `src-tauri/src/lib.rs` | Tauri builder, app state, tray, global shortcut, diagnostics, window close behavior |
| `src-tauri/src/commands.rs` | invoke commands, text/formula/table orchestration, auto-copy + toast |
| `src-tauri/src/workers.rs` | Python process manager, JSONL protocol, restart, temp images, status |
| `src-tauri/src/native_ocr.rs` | Windows.Media.Ocr via `windows` 0.62 (BGRA bitmap, zh-first language choice, normalisation) |
| `src-tauri/src/toast.rs` | toast window placement, `WS_EX_NOACTIVATE`, focus restore, 3 s auto-hide |
| `src-tauri/src/settings.rs` | settings JSON defaults/load/save |
| `src-tauri/src/images.rs` | clipboard/file images, PNG + preview data URL, in-memory store |
| `src-tauri/src/export.rs` | TXT and formatted XLSX save dialogs |

## 4. Build and run

Always build the Rust side inside an MSVC environment:

```powershell
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Build-ScanScan.ps1
```

- Release output: `src-tauri/target/release/scanscan.exe` (bundle.active is false; no installer yet).
- Debug output: `src-tauri/target/debug/scanscan.exe`.
- Frontend only: `npm run build` (runs `tsc --noEmit` then Vite).
- Dev: `npm run tauri dev` from a vcvars-initialized shell.

### Sidecar setup

```powershell
pwsh -ExecutionPolicy Bypass -File .\sidecar\setup_sidecar.ps1
```

Creates `sidecar\.venv` with Python 3.13, installs `rapidocr==3.10.0`, `rapid-table==3.0.2`, `tqdm`, preloads/copies `sidecar\models\slanet-plus.onnx`, and warms RapidOCR. First run needs network; runtime recognition is offline.

## 4.1 Windows localization and desktop integration

- Release builds must keep the executable path `src-tauri/target/release/scanscan.exe` stable: the user's desktop shortcut `C:\Users\Administrator\Desktop\scanscan.lnk` points there. Do not delete or move that shortcut as part of build/cleanup.
- Windows helper scripts live in `scripts/windows/`:
  - `Build-ScanScan.ps1` — locates MSVC/vcvars, builds release/debug; does not touch shortcuts.
  - `Install-ScanScan.ps1` — preserves an existing desktop shortcut by default (hash must not change), creates the Chinese Start Menu shortcut only if absent. `-RepairDesktopShortcut` is the only opt-in way to rebuild the desktop shortcut.
  - `Test-ScanScan.ps1` — verifies exe, both shortcuts, WebView2, sidecar/model paths, no deleted tracked files, darwin optional deps still present, and optional single-instance behavior.
- Single-instance launch is enabled via `tauri-plugin-single-instance`; the second launch focuses the existing window.
- Windows metadata/NSIS localization is stored in `tauri.conf.json`: `publisher`, `copyright`, Chinese `shortDescription`/`longDescription`, and `bundle.windows.nsis.languages = ["SimpChinese"]`. `bundle.active` remains `false` for now; do not enable an installer without bundling/pointing to the Python sidecar and TexTeller dependencies.
- **Cross-platform preservation rule**: never delete macOS/Linux files, platform-conditional configuration, or `package-lock.json` darwin optional dependencies while doing Windows work. This repository's runtime is Windows-only, but the platform-neutral/darwin entries are intentionally retained; `Test-ScanScan.ps1` checks that no tracked files are deleted and that darwin references remain.

## 5. Runtime architecture and invariants

- Frontend calls Rust with Tauri `invoke`. Images are stored in a Rust `ImageStore` keyed by UUID. Frontend receives a resized preview data URL; recognition never re-uploads large base64 images.
- Rust writes the original PNG to an **ASCII temp path** (`%TEMP%\scanscan\<uuid>.png`, fallback `C:\ProgramData\ScanScan\tmp`) before calling Python. Python/OpenCV is unreliable on CJK paths. The temp file is deleted after every request.
- Python workers are long-lived and speak **one JSON object per line** on stdin/stdout. Requests carry an incrementing numeric `id`; responses echo it; `{"type":"ready",...}` is the startup handshake. Do not print anything except protocol JSON to stdout. Worker logs go to `SCANSCAN_WORKER_LOG`.
- RapidTable uses the vendored model at `sidecar/models/slanet-plus.onnx`; if missing, RapidTable would download it on first use, breaking offline. Keep the model committed/present.
- Settings default text engine is **`rapid`** (RapidOCR). Windows OCR is opt-in (`native`). Either engine auto-falls back to the other on error/empty output; do not remove the fallback.
- Text auto-copy is performed in Rust and the success toast is shown from Rust. The global hotkey always copies, regardless of the main-window auto-copy setting.
- Formula worker sets `HF_HUB_OFFLINE=1` and `TRANSFORMERS_OFFLINE=1`. Never let it download from HuggingFace.
- The toast window is transparent, always-on-top, skip-taskbar, and must not steal focus. `toast.rs` sets `WS_EX_NOACTIVATE` and restores the previous foreground window after showing. Keep this behavior.
- The main window close button hides to tray instead of exiting. Tray quit calls `app.exit(0)`.

### Worker protocol (example)

```json
{"type":"ready","text":true,"table":true,"warnings":[],"initMs":820}
{"id":1,"op":"text","image":"C:\\Temp\\scanscan\\<uuid>.png"}
{"id":1,"ok":true,"text":"...","lines":["..."],"engine":"rapidocr","ms":648}
{"id":2,"op":"table","image":"C:\\Temp\\scanscan\\<uuid>.png"}
{"id":2,"ok":true,"rows":[["项目","数量"]],"html":"<table>...","ms":448}
{"id":3,"op":"formula","image":"C:\\Temp\\scanscan\\<uuid>.png","beams":4}
{"id":3,"ok":true,"latex":"\\int ...","device":"cuda","ms":2015}
```

## 6. Configuration

- Settings file: `%APPDATA%\com.scanscan.desktop\settings.json` (created on first settings change).
- Logs: `%APPDATA%\com.scanscan.desktop\logs\ocr-worker.log`, `formula-worker.log`.
- Defaults are computed in `settings.rs`: `ocr_python` = `sidecar/.venv/Scripts/python.exe`; TexTeller defaults to `<root>/../../Python/TexTeller` or `D:\Code\Project\Python\TexTeller`.
- Changing OCR/TexTeller paths in Settings restarts workers. Theme/engine/delimiter changes apply immediately.
- The app’s identifier is `com.scanscan.desktop`; product name is `ScanScan`.

## 7. Testing and verification

Run these after backend or worker changes:

```powershell
# Python workers (text + table + formula, reuses real samples)
& sidecar\.venv\Scripts\python.exe sidecar\tools\test_workers.py

# Native Windows OCR unit test
$bat = "D:\Code\VisualStudio_Community\VC\Auxiliary\Build\vcvars64.bat"
cmd /c "call `"$bat`" >nul 2>&1 && cargo test --manifest-path src-tauri\Cargo.toml --lib native_ocr -- --nocapture"

# End-to-end: global hotkey, clipboard image, OCR, toast, clipboard result
pwsh -ExecutionPolicy Bypass -File .\scripts\e2e_smoke.ps1

# UI screenshots: text, formula, table, settings (drives the real window)
pwsh -ExecutionPolicy Bypass -File .\scripts\e2e_modes.ps1
```

Expected results:

- `test_workers.py` prints `ok: true` for text, table, and formula; table rows must match the 4×5 sample.
- `e2e_smoke.ps1` must end with `E2E RESULT: PASS`; clipboard text must contain 星野/采购/验收.
- UI screenshots are written to `screenshots/`. Review them after any visual change.

## 8. Known pitfalls

1. **MSVC**: `link.exe`/`cl.exe` are not on PATH by default. Build via vcvars64 or an x64 Native Tools prompt.
2. **windows crate versions**: Tauri 2.13 depends on `windows` 0.62. Keep the direct `windows` dependency aligned with Tauri (`0.62` here) so `WebviewWindow::hwnd()` types match. The OCR blocking call on 0.62 is `.join()` (not `.get()`).
3. **Toast focus**: a normal `show()` may activate the window. The current code sets `WS_EX_NOACTIVATE` and restores the previous foreground HWND; test with a foreground app open, not just the app itself.
4. **Long worker startup**: TexTeller model load takes 7–10 s. UI must stay interactive; do not add synchronous waits on the UI thread. Recognition commands already use `spawn_blocking`.
5. **Windows OCR quality**: it is fast but can misread Chinese characters and normalise punctuation. Keep RapidOCR as the default; do not switch defaults based only on latency.
6. **Clipboard image**: arboard returns RGBA; the app converts to PNG and uses Windows OCR BGRA compositing on white. Do not assume the clipboard has an image; return the friendly error.
7. **CJK paths**: never pass a CJK path to Python/OpenCV. Always use the ASCII temp-file helper.
8. **RapidTable**: `rapid-table 3.0.2` forgets to declare `tqdm`; `setup_sidecar.ps1`/requirements install it explicitly. The vendored model avoids first-run downloads.
9. **Pinned versions**: `texteller==1.0.2` pairs with `transformers==4.47.0`; do not upgrade them casually. Re-run the formula smoke test after any change to the TexTeller environment.
10. **Offline**: no runtime network calls. If a dependency tries to download a model, preload/vendor it in `sidecar/models` or the package cache.
11. **CSP**: `tauri.conf.json` allows `ipc:`/`http://ipc.localhost` and Vite dev HTTP/WS. If IPC or HMR breaks, inspect the CSP and capabilities before disabling security.
12. **Screenshot scripts steal focus?** They run in one STA PowerShell process and use `PrintWindow` where possible. Do not reintroduce child `powershell.exe` consoles for SendKeys; they change the foreground window and invalidate screenshots.

## 9. UI/UX rules

- Follow the visual spec produced by Claude (`.ai_handoff/20261202_180031_T001_claude.md`) and the tokens in `src/styles/tokens.css`. Do not add raw hex values outside `tokens.css` (exceptions: titlebar close hover and shimmer rgba).
- Chinese UI copy, concise, no exclamation marks or emoji icons. Use the custom SVG icon set in `src/icons.tsx`.
- Dark-first, one teal accent, exactly one primary button per view. System fonts only; no web fonts.
- Keep all animations to opacity/transform/colour; the toast progress must remain exactly 3000 ms, including under `prefers-reduced-motion`.
- Every interactive control needs a visible `:focus-visible` ring and an accessible name. Settings drawer closes on Esc/scrim.
- Table cells are editable; preserve keyboard navigation (arrows/Enter/Tab handling in `ResultPane.tsx`).

## 10. Agent handoff workflow

This project follows the global multi-agent protocol:

- All cross-agent work goes through `.ai_handoff/`; the registry is `.ai_handoff/INDEX.md`.
- Handoff packets are English, < 400 words, with objective, exact files/line context, hard acceptance criteria, and a Section 4 for the worker to fill + Status transition.
- Claude Code is used for UI design/spec and visual review:

```powershell
claude --model claude-sonnet-5-5 --permission-mode acceptEdits --allowedTools "Read,Write,Edit" -p "Read .ai_handoff/<file>.md strictly. ..."
```

- Codex was intended for architecture review with `codex exec --skip-git-repo-check --model gpt-6.2-sol`, but on this host the provider returned **HTTP 403 / Cloudflare “Unable to load site”**. The review was substituted by a DSH independent reviewer (T004). Retry Codex only after confirming its provider is reachable; do not fake a Codex result.
- After a handoff completes, read Section 4, verify changes, then update `INDEX.md` status to VERIFIED (or BLOCKED with reason).

## 11. Definition of done

- [ ] `npm run build` passes (TypeScript + Vite).
- [ ] `cargo check --manifest-path src-tauri\Cargo.toml` passes inside vcvars.
- [ ] `cargo test --lib native_ocr` passes.
- [ ] `test_workers.py` returns ok for text/table/formula.
- [ ] `e2e_smoke.ps1` ends with `E2E RESULT: PASS` (hotkey + clipboard + toast).
- [ ] UI screenshots in `screenshots/` reviewed for regressions.
- [ ] README / File_Scan / this file updated for changed behavior.
- [ ] No runtime network dependency introduced; no secrets; no CJK temp paths.
