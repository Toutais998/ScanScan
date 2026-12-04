# CHANGED_FILES · 本次改动清单

> 统计基准：提交 `6e34fb9`（Windows 端构建）→ 本次 macOS 跨平台迁移提交。
> 共 10 个文件修改、3 个文件新增、4 个文件取消跟踪（保留本地磁盘）。

## 1. Rust / Tauri 后端

| 文件 | 类型 | 改动 |
| --- | --- | --- |
| `src-tauri/Cargo.toml` | 修改 | `windows = "0.62"` 由 `[dependencies]` 移入 `[target.'cfg(windows)'.dependencies]`，macOS 不再编译 WinRT crate |
| `src-tauri/src/lib.rs` | 修改 | `native_ocr` 改为 `#[cfg]` 模块切换；`spawn_diagnostics` 的平台分支化（非 Windows 置 `unavailable` 状态、GPU 置 `Apple Silicon`，不再调用 `nvidia-smi`） |
| `src-tauri/src/native_ocr_stub.rs` | **新增** | 非 Windows 占位模块：`available_language()` / `recognize()` 同名同签名，返回 `Err`，由既有 RapidOCR 回退逻辑接管 |
| `src-tauri/src/toast.rs` | 修改 | Win32 相关 `use`、`work_area`、`make_no_activate`、焦点恢复全部加 `#[cfg(windows)]`；新增 macOS 分支：`Monitor::work_area()` 定位 + `set_focusable(false)` + `set_ignore_cursor_events(true)` + `set_visible_on_all_workspaces(true)` |
| `src-tauri/src/settings.rs` | 修改 | 新增 `python_in_venv()`（`Scripts/python.exe` ↔ `bin/python3`）与 `tex_root_fallback()`（`D:\Code\...` ↔ `~/TexTeller`）；`preload_formula` 默认改为 `cfg!(windows)` |
| `src-tauri/src/workers.rs` | 修改 | `with_temp_image` 的非 ASCII 回退目录按平台选择（`C:\ProgramData\ScanScan\tmp` ↔ `/tmp/scanscan`）；`taskkill` / `kill -9` 分支保持原样 |
| `src-tauri/src/native_ocr.rs` | **未改动** | WinRT OCR 实现保持逐字节不变（Windows 契约） |
| `src-tauri/src/commands.rs` | **未改动** | 调用方零改动，验证了 stub 的 API 兼容性 |
| `src-tauri/tauri.conf.json` | **未改动** | Windows/通用配置保持逐字节不变，`bundle.active` 仍为 `false` |

## 2. 打包与资源

| 文件 | 类型 | 说明 |
| --- | --- | --- |
| `src-tauri/tauri.macos.conf.json` | **新增** | macOS 叠加配置：`bundle.active=true`、`bundle.targets=["app"]`、`bundle.icon=["icons/icon.icns"]`、`minimumSystemVersion=10.15` |
| `src-tauri/icons/icon.icns` | **新增** | 由仓库现有 PNG 经 `sips` + `iconutil` 生成的 macOS 图标（57 KB），未修改任何 Windows 图标 |

## 3. 仓库治理

| 文件 | 类型 | 改动 |
| --- | --- | --- |
| `.gitignore` | 修改 | 重写：新增 Windows 产物（`*.exe/*.msi/*.pdb/*.dll/x64/Release/Debug/.vs/`）、macOS 产物（`*.app/*.dmg/*.dSYM/DerivedData/`）、Python 缓存（`__pycache__`、`*.py[cod]`、`.venv/`）、前端产物（`dist/`、`*.tsbuildinfo`）、Rust 产物（`target/`、`src-tauri/gen/schemas/`）、`.DS_Store`、`.ai_handoff/` |
| `src-tauri/gen/schemas/acl-manifests.json` | **取消跟踪** | `tauri-build` 自动生成，已加入 `.gitignore`；磁盘文件保留并由构建重建 |
| `src-tauri/gen/schemas/capabilities.json` | **取消跟踪** | 同上 |
| `src-tauri/gen/schemas/desktop-schema.json` | **取消跟踪** | 同上 |
| `src-tauri/gen/schemas/windows-schema.json` | **取消跟踪** | 同上 |

## 4. 文档

| 文件 | 类型 | 改动 |
| --- | --- | --- |
| `README.md` | 重写 | 新增「跨平台支持」「目录结构」章节；环境要求拆为 Windows / macOS 两表；构建章节补 macOS `.app` 全流程（含 `CARGO_TARGET_DIR`、`--config`、`codesign`、安装 `/Applications`）；设置路径、快捷键（`⌘` 映射）、性能、已知限制、故障排查均补充 macOS 条目 |
| `AGENTS.md` | 重写 | 新增「§4 跨平台守卫（强制）」九条铁律；构建/测试章节拆双平台；新增「§12 Git 流程与提交约定（强制）」写入中文提交规则；已知坑位补充 Tauri feature allowlist 与 `.app` 路径解析 |
| `File_Scan.md` | 修改 | 验证快照新增 4 行 macOS 结果；路径表补 macOS 条目；后端文件表补 `native_ocr_stub.rs` / `tauri.macos.conf.json` / `icon.icns`；协作记录补 T005–T008；复现命令补 macOS 段；变更记录补 2026-12-04 |
| `docs/DESIGN.md` | 修改 | 非目标列表移除 macOS/Linux 中的 macOS，并加迁移说明指回本交接文档 |
| `docs/handoff/HANDOFF_SUMMARY.md` | **新增** | 迁移总结：目标、结论表、关键改造、验证证据、已知限制、回滚方式 |
| `docs/handoff/CHANGED_FILES.md` | **新增** | 本文件：逐文件改动清单 |
| `docs/handoff/Next_Step.md` | **新增** | 后续工作建议（按优先级） |

## 5. 未纳入版本控制（按约定）

| 路径 | 原因 |
| --- | --- |
| `.ai_handoff/` | 跨代理交接包，按全局协议本地留存并 gitignore |
| `node_modules/` | 前端依赖缓存，gitignore |
| `sidecar/.venv/` | macOS sidecar 虚拟环境（CPython 3.13.18，233 MB），gitignore |
| `/tmp/scanscan-target/` | 仓库外构建目录，macOS 打包产物与中间对象 |
| `/Applications/ScanScan.app` | 已安装的可运行应用（仓库外） |

## 6. 产出物位置

| 产出 | 路径 |
| --- | --- |
| macOS 应用包（构建产物） | `/tmp/scanscan-target/release/bundle/macos/ScanScan.app` |
| macOS 应用包（已安装） | `/Applications/ScanScan.app` |
| 提交记录 | `git log -1`（简体中文提交信息） |
