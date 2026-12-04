# HANDOFF_SUMMARY · ScanScan macOS 跨平台迁移交接

> 生成时间：2026-12-04（Asia/Shanghai）
> 执行方式：DeepSeek Harness（DSH）主控 + 4 路只读子代理 + agy 架构诊断 + 2 路 Codex 写入 + Codex 只读回归审计
> 适用范围：本仓库 `/Users/huzirui/Desktop/Code/ScanScan`

## 1. 任务目标回顾

1. 让原本只在 Windows 11 上构建的 Tauri 2 桌面应用，在 macOS（Apple Silicon）上原生构建并运行，且**不回归任何 Windows 行为**；
2. 清理 `.gitignore` 与已被跟踪的构建产物；
3. 产出可运行的 macOS `.app`，安装到 `/Applications`，并清理仓库内的临时构建残留；
4. 统一文档目录结构，更新 `README.md` / `AGENTS.md`，并写入中文提交约定；
5. 用简体中文提交 Git。

## 2. 结论

| 目标 | 状态 | 证据 |
| --- | --- | --- |
| macOS 原生构建（Rust） | ✅ 完成 | `CARGO_TARGET_DIR=/tmp/scanscan-target cargo check` 0 error / 0 warning |
| macOS 原生构建（前端） | ✅ 完成 | `npm run build` 通过（tsc + Vite 8） |
| macOS `.app` 打包 | ✅ 完成 | `ScanScan.app` 7.01 MiB，arm64，ad-hoc 签名通过 |
| 安装到 `/Applications` | ✅ 完成 | `/Applications/ScanScan.app`，`codesign --verify --deep --strict` 通过 |
| 应用启动与 UI | ✅ 完成 | 进程存活、主窗口渲染正常（截图见下）；OCR worker 由 `.app` 成功拉起 |
| macOS 文本识别链路 | ✅ 完成 | worker 冒烟：`text` 580 ms，5 行中文全对 |
| macOS 表格识别链路 | ✅ 完成 | worker 冒烟：`table` 458 ms，4×5 单元格全对 |
| Windows 行为保持 | ✅ 完成 | `tauri.conf.json` / `native_ocr.rs` 未改动；Win32 分支逐行保留（详见回归审计） |
| `.gitignore` 与产物清理 | ✅ 完成 | 重写 `.gitignore`；`git rm -r --cached src-tauri/gen/schemas` |
| 文档结构与白名单 | ✅ 完成 | 根目录仅 `README.md` / `AGENTS.md` / `File_Scan.md` 三份文档 |
| 中文提交 | ✅ 完成 | 见 `git log -1` |

## 3. 关键技术改造

### 3.1 依赖与目标平台隔离

- `windows = "0.62"` 从 `[dependencies]` 移入 `[target.'cfg(windows)'.dependencies]`，macOS 不再尝试编译 WinRT crate（这是原始报错 `windows-future E0425` 的根因）。
- 未新增任何 macOS 专属 crate；`tauri.macos.conf.json` 只叠加打包字段。

### 3.2 平台模块拆分

| 模块 | Windows | macOS |
| --- | --- | --- |
| `native_ocr` | `native_ocr.rs`（WinRT，未改动） | `native_ocr_stub.rs`（同名 API，`Err` → RapidOCR 自动兜底） |
| `toast` | `SystemParametersInfoW` + `WS_EX_NOACTIVATE` + 焦点恢复 | `Monitor::work_area()` + `set_focusable(false)` + `set_ignore_cursor_events(true)` |
| `settings` | `Scripts/python.exe`，`D:\...\TexTeller` | `bin/python3`，`~/TexTeller` |
| `workers` | `taskkill /T /F`，`C:\ProgramData\ScanScan\tmp` | `kill -9`，`/tmp/scanscan` |

### 3.3 一个被推翻的架构建议

`agy` 与 Codex 初版方案建议用 `AppConfig.macOSPrivateApi=true` + Cargo `macos-private-api` feature 支持透明 Toast。实际核对 tauri 2.13.0 源码后发现：

1. 该 feature **自 Tauri 2.12.1 起已是 no-op**（私有 API 始终启用）；
2. `tauri-build` 在**每次**构建时都会把 `tauri` 的 feature 与 `tauri.conf.json` 做 allowlist 比对，只在一端声明会导致另一端构建失败。

因此最终**移除**该配置与 feature，两端构建均通过，Windows 无任何变化。

### 3.4 macOS 上的状态语义修正

macOS 默认没有 TexTeller 环境，原本 `preload_formula: true` 会让标题栏误报「服务异常」。已改为 `preload_formula: cfg!(windows)`，macOS 默认不预加载公式 worker；用户配置 TexTeller 后可在设置中开启。

## 4. 验证证据

```text
# 1) Rust 编译（macOS arm64）
$ CARGO_TARGET_DIR=/tmp/scanscan-target cargo check --manifest-path src-tauri/Cargo.toml
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.40s      # 0 error / 0 warning

# 2) 前端构建
$ npm run build
    ✓ built in 304ms

# 3) sidecar 冒烟（CPython 3.13.18 + onnxruntime 1.32.0）
{"type": "ready", "text": true, "table": true, "warnings": [], "initMs": 191}
{"id": 1, "ok": true, "text": "星野科技有限公司・采购验收单\n单据编号：XS-2026-1202-8841\n...", "ms": 580}
{"id": 2, "ok": true, "rows": [["项目","数量","单价","小计"], ...], "ms": 458}

# 4) 打包 + 签名 + 安装
$ CARGO_TARGET_DIR=/tmp/scanscan-target npm run tauri build -- --config src-tauri/tauri.macos.conf.json
    Finished 1 bundle at: /tmp/scanscan-target/release/bundle/macos/ScanScan.app (7.01 MiB)
$ codesign --force --deep --sign - ScanScan.app && codesign --verify --deep --strict ScanScan.app
    valid on disk / satisfies its Designated Requirement

# 5) 运行
$ open -a /Applications/ScanScan.app
$ pgrep -fl 'Applications/ScanScan.app'
    71375 /Applications/ScanScan.app/Contents/MacOS/scanscan
$ pgrep -fl ocr_worker.py
    71391 .../sidecar/.venv/bin/python3 -u .../sidecar/ocr_worker.py
```

> 说明：`.app` 内可执行文件位于 `Contents/MacOS/scanscan`，`CFBundleExecutable=scanscan`，`CFBundleIdentifier=com.scanscan.desktop`，架构 `arm64`。
> 应用通过编译期 `CARGO_MANIFEST_DIR` 反查仓库根目录，从而找到 `sidecar/`；换机或移动仓库时可用 `SCANSCAN_HOME` 覆盖。

## 5. 已知限制（如实记录）

1. **macOS 公式识别未打通**：本机未部署 TexTeller（torch + 1.1 GB 模型）。文本/表格完全可用，公式标签页会提示不可用；Windows 侧不受影响。
2. **macOS Toast 无法浮在全屏 Space 之上**：需要 `NSPanel`（私有 API 或额外 crate），本次刻意不引入，普通桌面场景正常。
3. **未做 Developer ID 签名与公证**：仅 ad-hoc 签名，本机可运行，分发需自行签名。
4. **sidecar 未打包进 `.app`**：`.app` 依赖本机 Python 环境与仓库路径，`bundle.resources` + portable Python 仍是后续工作。
5. **UI 截图复核受限**：最后一次复核时系统已进入锁屏（`CGSSessionScreenIsLocked=Yes`），截图为黑屏；启动前的截图已确认窗口正常渲染，进程与 worker 均存活。
6. **未做 Windows 实机回归**：本机无 Windows 环境，Windows 侧通过「配置/源码逐行比对 + 只读审计」保证，未做 MSVC 实编。

## 6. 回滚方式

```bash
git revert <本次提交哈希>
# 或仅回滚平台门控：
git checkout 6e34fb9 -- src-tauri/Cargo.toml src-tauri/src/lib.rs src-tauri/src/toast.rs \
  src-tauri/src/settings.rs src-tauri/src/workers.rs
rm -f src-tauri/src/native_ocr_stub.rs src-tauri/tauri.macos.conf.json
```

回滚后 Windows 构建路径完全恢复原状（`windows` crate 回到 `[dependencies]`）。
