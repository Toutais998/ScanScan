# File_Scan.md — ScanScan Architecture & Line Index

English technical map of the repository. For rules, contracts, build/verify commands, and pitfalls see `AGENTS.md`. For user-facing overview see `README.md`.

- Last verified: 2026-12-16 (macOS arm64 build, `/Applications/ScanScan.app`, cleanup complete).
- Snapshot state: source-only checkout (~18 MB); `node_modules/`, `dist/`, `sidecar/.venv/`, `src-tauri/gen/`, `target/`, `screenshots/`, `.pi/`, and `.ai_handoff` packets are gitignored/local.

## 1. Architecture overview

ScanScan is a Tauri 2 desktop app: React 19 + TypeScript + Vite frontend, Rust core, and long-lived Python recognition workers over a JSONL stdio protocol.

```text
React UI (src/) ── Tauri invoke ──> Rust core (src-tauri/src/)
                                      ├─ commands.rs: orchestration, clipboard, toast, temp files
                                      ├─ workers.rs: JSONL process manager, restart, timeouts
                                      ├─ settings.rs: settings.json, platform paths, beams
                                      ├─ images.rs / export.rs: ImageStore, TXT/XLSX
                                      ├─ native_ocr.rs | native_ocr_stub.rs (cfg-swapped)
                                      └─ toast.rs / lib.rs: tray, hotkey, menu, diagnostics
                                                │ stdin/stdout JSONL
                              ┌─────────────────┴──────────────────┐
                     sidecar/ocr_worker.py              sidecar/formula_worker.py
                     RapidOCR + RapidTable              TexTeller (CUDA/MPS/CPU)
                     (Python 3.13 venv, ONNX CPU)      (external TexTeller venv)
```

- **Frontend**: `src/App.tsx` owns image/PDF state, batch recognition (10 pages per batch, current page order), clipboard copy, and mode switching. `src/lib/pdf.ts` renders PDF pages with pdfjs into PNG base64; `src/api.ts` wraps `invoke` calls. macOS overlay titlebar / hidden window buttons are handled by `IS_MAC` in `TitleBar.tsx` / `SettingsDrawer.tsx` / `App.tsx`.
- **Rust core**: `commands.rs` exposes `#[tauri::command]` handlers; `workers.rs` spawns Python interpreters, enforces request timeouts, restarts dead workers, and writes ASCII temp images; `settings.rs` resolves platform-specific venv paths and TexTeller candidates; `lib.rs` wires tray, global shortcut, single-instance, menus, and window close-to-tray.
- **Python sidecars**: `ocr_worker.py` emits a `ready` handshake then handles `text` / `table` requests; `formula_worker.py` loads TexTeller once, selects CUDA → MPS → CPU, and handles `formula` requests with per-request `beams`. `sidecar/tools/headless_mcp.py` exposes a GUI-free stdio MCP server (5 tools) that spawns the same two workers.
- **Packaging**: macOS overlay `src-tauri/tauri.macos.conf.json` enables `bundle.active=true`, `.app` target, `icons/icon.icns`, and bundles `ocr_worker.py`, `formula_worker.py`, `requirements.txt`, and `models/slanet-plus.onnx` into `Contents/Resources/sidecar/`. Python runtimes stay external (`~/.scanscan/sidecar-venv`, TexTeller venv). Base `src-tauri/tauri.conf.json` remains the Windows/general config with `bundle.active=false`.

## 2. Directory tree (source-only snapshot)

```text
ScanScan/
├─ README.md                       Brief Simplified Chinese overview + quick start + macOS deploy
├─ AGENTS.md                       English agent rules, contracts, verification, pitfalls
├─ File_Scan.md                    This architecture + line index (English)
├─ index.html / toast.html         Vite multi-page HTML entries
├─ package.json / package-lock.json
├─ tsconfig.json / vite.config.ts / .gitignore
├─ assets/samples/                 text_zh.png, table_zh.png, formula.png, sample_multipage.pdf
├─ Docs/
│  ├─ DESIGN.md                    Design baseline + IPC contract (historical context)
│  ├─ HANDOFF_SUMMARY.md           Latest handoff summary (Simplified Chinese)
│  ├─ CHANGED_FILES.md             Latest changed-files report (Simplified Chinese)
│  ├─ Next_Step.md                 Recommended next steps (Simplified Chinese)
│  ├─ research/OCR_RESEARCH.md     Historical OCR selection research
│  └─ reviews/ARCH_REVIEW.md       Historical independent review
├─ scripts/                        Icon generator, CDP/e2e/Windows smoke & install scripts
│  └─ windows/                     Build-ScanScan.ps1, Install-ScanScan.ps1,
│                                  Test-ScanScan.ps1, Test-PdfFlow.ps1
├─ sidecar/
│  ├─ ocr_worker.py                RapidOCR + RapidTable JSONL worker
│  ├─ formula_worker.py            TexTeller JSONL worker
│  ├─ requirements.txt             rapidocr 3.10.0, rapid-table 3.0.2, tqdm, pymupdf 2.2
│  ├─ setup_sidecar.ps1            Windows venv bootstrap
│  ├─ models/slanet-plus.onnx      Vendored RapidTable model (offline, 7.4 MB)
│  └─ tools/                       headless_mcp.py, test_headless_mcp.py,
│                                  test_workers.py, make_samples.py, make_sample_pdf.py
├─ src/                            React UI
│  ├─ App.tsx, api.ts, types.ts, theme.ts, main.tsx, toast.tsx, icons.tsx
│  ├─ components/                  ModeRail, SourceCard, ResultPane, PdfWorkspace,
│  │                               SettingsDrawer, TitleBar, Ui
│  ├─ lib/pdf.ts                   pdfjs loading/rendering/merge helpers
│  └─ styles/                      tokens.css, app.css, pdf.css, toast.css
└─ src-tauri/
   ├─ Cargo.toml / Cargo.lock / build.rs
   ├─ tauri.conf.json              Base (Windows/general) config — keep bundle.active=false
   ├─ tauri.macos.conf.json        macOS-only overlay (bundle/resources/overlay chrome)
   ├─ capabilities/default.json
   ├─ icons/                       PNG/ICO/ICNS icon set (icon.icns required on macOS)
   └─ src/                         lib.rs, main.rs, commands.rs, workers.rs, settings.rs,
                                   images.rs, export.rs, toast.rs,
                                   native_ocr.rs, native_ocr_stub.rs
```

Generated/ignored after setup or build (safe to delete): `node_modules/`, `dist/`, `sidecar/.venv/`, `src-tauri/gen/`, `target/`, `screenshots/`, `.ai_handoff/` (except `INDEX.md`), `.pi/`.

## 3. Configuration and entry points

| Path | Role | Key lines |
| --- | --- | --- |
| `package.json` | npm scripts (`dev`, `build`, `tauri`) | scripts 6–11 |
| `src-tauri/Cargo.toml` | Crate metadata; Windows deps target-scoped; release profile | package 1–7; windows deps 30–44; release 45–51 |
| `src-tauri/tauri.conf.json` | Product name/id, build hook, windows, CSP, base bundle | productName 3; identifier 5; beforeBuildCommand 9; bundle.active 51; icons 53 |
| `src-tauri/tauri.macos.conf.json` | macOS `.app` bundle, resources map, overlay titlebar/toast | main window 4–24; bundle 39–55; resources 47–52 |
| `src-tauri/src/main.rs` | Binary entry calling `scanscan_lib::run()` | 3–5 |
| `src-tauri/src/lib.rs` | App builder, `resolve_root`, tray, app menu, diagnostics | `resolve_root` 63; `setup_tray` 96; `setup_app_menu` 146; `spawn_diagnostics` 188; `run` 247 |
| `src-tauri/src/commands.rs` | Tauri commands, text/formula/table orchestration, clipboard, capture | `clipboard_sequence` 18/23; load/pick/read commands 54–133; `capture_region` 135; `recognize_text_sync` 194; `recognize_text` 302; `recognize_formula` 316; `recognize_table` 363; `copy_text` 412; settings commands 436–507; `hotkey_clipboard_ocr` 589 |
| `src-tauri/src/workers.rs` | Worker process lifecycle, JSONL call, timeout, temp image | `kill_process_tree` 12/21; `Worker` 71; `start_worker_from` 229; `ensure` 320; `restart_async` 401; `call` 433; `with_temp_image` 460 |
| `src-tauri/src/settings.rs` | Settings struct/defaults, platform path resolution, tests | `Settings` 7; `formula_beams` default 40; `python_in_venv` 45/50; `ocr_python_default` 55/60; `tex_root_candidates` 113; `load` 177; `save` 221; tests 259–280 |
| `src-tauri/src/images.rs` | Clipboard/file image loading + `ImageStore` (UUID keys) | `ImageStore` 26; `read_clipboard_image` 92; `set_clipboard_text` 104 |
| `src-tauri/src/export.rs` | TXT/XLSX save dialogs and writers | `save_txt` 9; `save_xlsx` 22; `write_txt` 38; `write_xlsx_to` 47; tests 113–134 |
| `src-tauri/src/toast.rs` | Toast payload, work area, no-activate flags, show/hide | `ToastPayload` 18; `work_area` 26/41; `make_no_activate` 59/70; `show` 76; `hide` 131 |
| `src-tauri/src/native_ocr.rs` | Windows.Media.Ocr (Windows only) | `available_language` 49; `recognize` 61; `normalize` 130; test 155 |
| `src-tauri/src/native_ocr_stub.rs` | Non-Windows stub with identical API | 3–9 |
| `sidecar/ocr_worker.py` | JSONL OCR/table worker; `ready` handshake | `emit` 42; `HtmlTableParser` 47; `html_to_rows` 112; `sort_lines` 126; `main` 139 |
| `sidecar/formula_worker.py` | TexTeller JSONL worker; offline env + device selection | `emit` 32; `clean_latex` 37; `resolve_model_dir` 46; `resolve_device` 60; `main` 82 |
| `sidecar/tools/headless_mcp.py` | Stdio MCP server (5 tools, session beams) | constants 37; `Worker` 109; `tex_roots` 65; `ocr_python` 87; `formula_python` 94; `tool_ocr_formula` 280; `tool_ocr_text_table` 300; `parse_pages` 320; `tool_render_pdf_pages` 343; `tool_set_formula_beams` 371; `tool_get_config` 379; `call_tool` 423; `dispatch` 437; `main` 467 |
| `sidecar/tools/test_headless_mcp.py` | MCP protocol/tool smoke test | result line 164 |
| `sidecar/tools/test_workers.py` | Text/table/formula worker smoke test | 58 lines |
| `src/App.tsx` | Root UI state, PDF batching, mode switching | `BATCH_SIZE` 34; `App` 55 (644 lines) |
| `src/api.ts` | Tauri invoke wrappers | `api` 22 |
| `src/components/ResultPane.tsx` | Text/formula/table results, editable grid, keyboard nav | `ResultPane` 22; `IdleState` 345; `MathPreview` 364 |
| `src/components/PdfWorkspace.tsx` | PDF thumbnails, reorder/rotate controls | `PdfWorkspace` 13 |
| `src/components/SettingsDrawer.tsx` | Settings drawer incl. paths, beams, Esc/scrim close | `SettingsDrawer` 14; `PathField` 279 |
| `src/components/TitleBar.tsx` | Status chip + window controls (hidden on macOS) | `IS_MAC` 4; `TitleBar` 15 |
| `src/components/ModeRail.tsx` / `SourceCard.tsx` / `Ui.tsx` | Mode selector / image+PDF input / shared primitives | `ModeRail` 11; `SourceCard` 5; primitives 3–84 |
| `src/lib/pdf.ts` | pdfjs worker loading, page rendering, merge helper | `loadPdfFromBase64` 21; `renderPageDataUrl` 32; `renderPagePngBase64` 54; `mergePageText` 67 |
| `src/toast.tsx` / `src/theme.ts` / `src/icons.tsx` | Toast page, theme watcher, custom SVG icons | `ToastWindow` 37; `resolveTheme` 3; `applyTheme` 10 |
| `src/styles/tokens.css` | Design tokens (no raw hex outside this file) | 169 lines |
| `Docs/DESIGN.md` | Design baseline / IPC contract (historical). Current behavior is defined by source + `AGENTS.md`. | 152 lines |
| `Docs/HANDOFF_SUMMARY.md` / `CHANGED_FILES.md` / `Next_Step.md` | Current handoff deliverables (Simplified Chinese) | — |

## 4. Build, deploy, and verification artifacts

- macOS build command: `CARGO_TARGET_DIR=/tmp/scanscan-target npm run tauri build -- --config src-tauri/tauri.macos.conf.json`.
- macOS bundle: `/tmp/scanscan-target/release/bundle/macos/ScanScan.app` → installed to `/Applications/ScanScan.app` via `ditto`, `xattr -cr`, ad-hoc `codesign --force --deep --sign -`.
- External runtime required by installed `.app`: `~/.scanscan/sidecar-venv/bin/python3` (copied from a freshly installed `sidecar/.venv`); bundled sidecar resources live in `/Applications/ScanScan.app/Contents/Resources/sidecar/`.
- Verification commands and expected outputs are maintained in `AGENTS.md` §8.
- `scripts/` contains icon generation (`make_icons.py`), CDP screenshots (`cdp_screenshots.mjs`), Windows e2e/PDF smoke scripts, and Windows build/install/test helpers under `scripts/windows/`.
