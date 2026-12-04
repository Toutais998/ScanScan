# File_Scan.md — ScanScan 文件清单与验证快照

> 生成时间：2026-12-04 20:45（Asia/Shanghai）
> 用途：给后续维护者/Agent 一份“仓库里有什么、怎么验证、哪些还没验证”的单页索引。

## 1. 项目定位

Windows 11 本地离线桌面识别工具：**文本 → 剪贴板**、**公式 → LaTeX**、**表格 → TXT / XLSX**。Tauri 2 + Rust 外壳，React 19 前端，RapidOCR/RapidTable 与 TexTeller 长驻 Python worker。

## 2. 验证快照

| 检查项 | 命令 | 结果 |
| --- | --- | --- |
| 前端类型检查 + 构建 | `npm run build` | ✅ 通过（`tsc --noEmit` + Vite 8） |
| 后端编译 | `cargo check --manifest-path src-tauri/Cargo.toml`（vcvars64） | ✅ 通过 |
| Rust 单元测试 | `cargo test --manifest-path src-tauri/Cargo.toml --lib` | ✅ 3 passed（native OCR / TXT / XLSX） |
| Python worker 冒烟 | `sidecar\.venv\Scripts\python.exe sidecar\tools\test_workers.py` | ✅ text/table/formula/PDF info/page 均 `ok:true` |
| PDF 渲染 + OCR 冒烟 | `sidecar\.venv\Scripts\python.exe sidecar\tools\test_pdf_worker.py` | ✅ 3 页 PDF、中文路径副本、第 1 页 OCR 均 PASS |
| 全局热键端到端 | `scripts\e2e_smoke.ps1`（debug 与 release 各一次） | ✅ PASS（剪贴板图片 → OCR → 复制 → Toast；release 902 ms） |
| 三模式 UI + 截图 | `scripts\e2e_modes.ps1` | ✅ 文本 91 字/5 行，表格 5×4、公式 GPU |
| PDF UI + 分页 | `scripts\e2e_pdf.ps1` | ✅ 文件选择加载 PDF；1/3 → 2/3 → 3/3 翻页；文本/公式/表格分别识别成功 |
| Release 构建 | `scripts\windows\Build-ScanScan.ps1` | ✅ 生成 `src-tauri\target\release\scanscan.exe`（6.32 MB，已 strip） |
| Windows 本地集成 | `scripts\windows\Install-ScanScan.ps1` | ✅ 保留桌面快捷方式（哈希不变）；创建中文开始菜单快捷方式 |
| Windows 本地化验证 | `scripts\windows\Test-ScanScan.ps1 -CheckSingleInstance` | ✅ 全部 PASS；单实例仅 1 个进程；无已跟踪文件被删除；darwin 引用 41 处保留 |
| 单实例下 release E2E | `scripts\e2e_smoke.ps1 -Exe ...release...` | ✅ PASS（热键识别 + 自动复制 + Toast） |
| 冷启动/显示 | 双击 release exe | ✅ 窗口正常，无控制台窗口，托盘/热键可用 |
| TXT / XLSX 内容 | `cargo test --lib export` | ✅ TXT 分隔符正确；XLSX 为合法 ZIP 容器 |

**已验证的环境**：Ryzen 7 5800X / RTX 3070 8 GB / Windows 11 / WebView2 158 / Rust 1.98 MSVC / Node 24 / Python 3.13 sidecar / TexTeller Py3.13 + torch cu126。

**未覆盖/未自动化的验证**：真实鼠标拖放事件（PDF/图片拖放与文件选择共用 `load_input_path`/`load_input_sync`，本轮 UI 测试走文件选择）、worker 超时/崩溃注入、并发识别中换图、剪贴板竞争、设置持久化重启、125%/150% DPI、副屏 Toast、干净机器离线启动、安装包。详见 `docs/reviews/ARCH_REVIEW.md` §4。

## 3. 关键运行路径

| 内容 | 路径 |
| --- | --- |
| Release 可执行文件 | `src-tauri/target/release/scanscan.exe` |
| Debug 可执行文件 | `src-tauri/target/debug/scanscan.exe` |
| 设置文件 | `%APPDATA%\com.scanscan.desktop\settings.json`（首次修改设置后生成） |
| Worker 日志 | `%APPDATA%\com.scanscan.desktop\logs\{ocr,formula}-worker.log` |
| OCR sidecar Python | `sidecar\.venv\Scripts\python.exe` |
| OCR/表格模型 | `sidecar\models\slanet-plus.onnx`（RapidOCR 模型随 `rapidocr` wheel） |
| TexTeller Python | `D:\Code\Project\Python\TexTeller\.venv\Scripts\python.exe`（默认，可在设置中修改） |
| TexTeller 模型 | `D:\Code\Project\Python\TexTeller\hf_texteller`（默认） |
| 截图/证据 | `screenshots\ui-text-result.png`、`ui-formula-result.png`、`ui-table-result.png`、`ui-settings.png`、`ui-toast.png`、`ui-main-dark.png`、`ui-pdf*.png`、`clipboard-result.txt` |

## 4. 仓库文件清单

### 4.1 根目录 / 文档

| 文件 | 作用 |
| --- | --- |
| `README.md` | 中文用户文档：功能、架构、OCR 选型、构建、使用、故障排查 |
| `AGENTS.md` | 英文 Agent 指南：环境事实、构建/测试、运行时不变式、坑位、协作协议 |
| `File_Scan.md` | 本文件：文件索引与验证快照 |
| `docs/DESIGN.md` | 设计规格与 IPC 契约（技术真相源） |
| `docs/research/OCR_RESEARCH.md` | OCR/表格/公式候选对比、实测与风险 |
| `docs/reviews/ARCH_REVIEW.md` | 独立架构/代码审查报告（T004，替代 Codex） |
| `index.html` / `toast.html` | Vite 双入口（主窗口 / Toast 窗口） |
| `package.json` / `package-lock.json` / `tsconfig.json` / `vite.config.ts` | 前端构建配置 |
| `.gitignore` | 忽略 node_modules、target、sidecar/.venv、dist、日志等 |

### 4.2 前端 `src/`

| 文件 | 行数 | 作用 |
| --- | --- | --- |
| `main.tsx` | 16 | 主窗口 React 挂载 + 全局样式/KaTeX CSS |
| `App.tsx` | 326 | 主状态机、快捷键、拖放、识别请求身份校验、设置同步 |
| `api.ts` | 51 | Tauri invoke 封装 |
| `types.ts` | 69 | Settings/Image/Result/Runtime/Toast 类型 |
| `theme.ts` | 27 | 深色/浅色/系统主题解析与应用 |
| `toast.tsx` | 101 | 独立 Toast 窗口：3 s 进度条、事件监听、自动隐藏 |
| `icons.tsx` | 163 | 自绘 1.5px 线性 SVG 图标集 |
| `components/TitleBar.tsx` | 54 | 无边框标题栏、服务状态、窗口控制 |
| `components/ModeRail.tsx` | 62 | 三模式 Tab、roving tabindex、设置入口 |
| `components/SourceCard.tsx` | 92 | 粘贴/打开/拖放/图片预览；识别中禁用输入 |
| `components/ResultPane.tsx` | 380 | 文本/公式/表格结果、复制、编辑、导出、错误/骨架状态 |
| `components/SettingsDrawer.tsx` | 297 | 设置抽屉、路径、诊断、焦点陷阱 |
| `components/Ui.tsx` | 105 | Badge/Spinner/Switch/Segmented/StatusRow/Kbd |
| `styles/tokens.css` | 169 | 唯一颜色/字号/间距/动效 token 源 |
| `styles/app.css` | 1186 | 主窗口布局与组件样式 |
| `styles/toast.css` | 151 | Toast 卡片/进度条/关键帧 |

### 4.3 Rust 后端 `src-tauri/`

| 文件 | 行数 | 作用 |
| --- | --- | --- |
| `src/lib.rs` | 259 | Tauri builder、AppState、托盘、全局热键、窗口关闭、诊断 |
| `src/commands.rs` | 532 | invoke 命令、识别编排、自动复制、剪贴板序列号保护、热键单飞 |
| `src/workers.rs` | 455 | Python worker 生命周期、JSONL、启动/调用超时、临时图片、重启 |
| `src/native_ocr.rs` | 162 | Windows.Media.Ocr（BGRA、zh 优先、标点/空格归一化） |
| `src/images.rs` | 109 | 剪贴板/文件图片、PNG + 预览 data URL、内存图片仓库 |
| `src/settings.rs` | 118 | 设置 JSON 默认值/读写/路径推导 |
| `src/toast.rs` | 103 | Toast 位置、WS_EX_NOACTIVATE、焦点恢复、3 s 自动隐藏 |
| `src/export.rs` | 136 | TXT/XLSX 写入（含单元测试）与 rfd 保存对话框 |
| `Cargo.toml` / `Cargo.lock` | — | Rust 依赖锁定（Tauri 2.13、windows 0.62、RapidTable 无关） |
| `tauri.conf.json` | — | 窗口、CSP/devCsp、能力、构建配置（bundle.active=false） |
| `capabilities/default.json` | — | main/toast 窗口权限 |
| `icons/*` | — | 由 `scripts/make_icons.py` 生成的应用图标 |

### 4.4 Python sidecar `sidecar/`

| 文件 | 行数 | 作用 |
| --- | --- | --- |
| `ocr_worker.py` | ~300 | RapidOCR + RapidTable + PyMuPDF JSONL worker；HTML 表格归一化、PDF 分页渲染、行排序、stderr 日志重定向 |
| `formula_worker.py` | 119 | TexTeller 常驻 worker；CUDA、离线环境变量、LaTeX 清洗 |
| `requirements.txt` | — | `rapidocr==3.10.0`、`rapid-table==3.0.2`、`tqdm==4.70.1`、`pymupdf==2.2` |
| `setup_sidecar.ps1` | 45 | 创建 `sidecar\.venv`（Py3.13）、装依赖、预置表格模型、预热 |
| `models/slanet-plus.onnx` | 7.4 MB | RapidTable 表格结构模型（离线必需） |
| `tools/test_workers.py` | — | 三个 worker 的协议冒烟测试（含 PDF info/page） |
| `tools/test_pdf_worker.py` | — | 多页 PDF 渲染 + 中文路径 + 页内 OCR 测试 |
| `tools/make_samples.py` | — | 生成中文文本/表格/公式测试图 |
| `tools/make_sample_pdf.py` | — | 由样图生成 3 页 PDF 测试文件 |

### 4.5 脚本与资源 `scripts/`, `assets/`

| 文件 | 作用 |
| --- | --- |
| `assets/samples/text_zh.png` | 1000×380 中文单据样图 |
| `assets/samples/table_zh.png` | 850×460 4×5 中文表格样图 |
| `assets/samples/formula.png` | 含积分/求和的公式样图 |
| `assets/samples/sample_multipage.pdf` | 3 页 PDF（文本/公式/表格）测试文件 |
| `scripts/windows/Build-ScanScan.ps1` | Windows 本地 release 构建（自动定位 MSVC，不碰快捷方式） |
| `scripts/windows/Install-ScanScan.ps1` | Windows 本地集成：默认保留桌面快捷方式，创建中文开始菜单快捷方式 |
| `scripts/windows/Test-ScanScan.ps1` | 本地化验证：快捷方式、WebView2、sidecar、模型、单实例、Mac/跨平台内容保留 |
| `scripts/e2e_smoke.ps1` | 全局热键 + 剪贴板 + Toast 端到端测试 |
| `scripts/e2e_pdf.ps1` | PDF 文件选择、页码切换、文本/公式/表格识别 UI 测试 |
| `scripts/e2e_modes.ps1` | 驱动真实窗口完成三模式并截图 |
| `scripts/make_icons.py` | 生成 Tauri 图标 |
| `scripts/set_clipboard_image.ps1`、`send_hotkey.ps1`、`send_keys.ps1` | E2E 辅助脚本（STA 剪贴板/按键） |
| `screenshots/*` | 真实 UI 截图与热键识别结果 |

## 5. 设计与实现要点

- **默认文本引擎 RapidOCR 3.10**；Windows OCR 作为可选快路径，失败/空结果自动互相回退。
- **3 秒 Toast**：独立透明置顶窗口；CSS `scaleX(0→1) 3000ms linear`，3.0 s 完成后 120 ms 淡出；Rust 3.45 s 兜底隐藏。
- **表格**：RapidTable SLANet_plus → HTML → Python 解析成矩形 rows → 前端可编辑网格；TXT 分隔符默认 `|`；XLSX 由 `rust_xlsxwriter` 生成。
- **公式**：TexTeller 常驻 worker，首次加载约 7–10 s，之后约 2 s/张（RTX 3070）。
- **生命周期保护**：worker 启动/调用均带超时看门狗（超时 `taskkill /T /F` 整棵进程树）；重启/设置路径变更走后台线程；热键单飞；剪贴板序列号变化时跳过自动复制。
- **安全/离线**：运行时无网络请求；报告/模型本地；生产 CSP 不含 Vite dev 源（`devCsp` 单独配置）。

## 6. 协作记录

| Task | Agent/Model | 结果 |
| --- | --- | --- |
| T001 | Claude Code / claude-sonnet-5-5 | ✅ VERIFIED — UI/UX 设计规格，已落地为 tokens/布局/组件 |
| T002 | Codex / gpt-6.2-sol | ⛔ BLOCKED — provider HTTP 403 / Cloudflare；未伪造结果 |
| T003 | Claude Code / claude-sonnet-5-5 | ✅ VERIFIED — 视觉审核；P0/P1 已修复（焦点环、抽屉焦点陷阱、表格预览、公式缩放、数值对齐等） |
| T004 | DSH arch-reviewer（替代 T002） | ✅ VERIFIED — 独立架构/代码审查，报告 `docs/reviews/ARCH_REVIEW.md` |

## 7. 已知问题 / 后续 TODO

按优先级：

1. **打包分发**：`bundle.active=false`，sidecar/模型/TexTeller 未随 exe 打包；NSIS 简体中文/应用元数据已预置但未启用；`bundle.resources` + portable Python 是 v1.1 的首要工作。
2. **深度验收**：worker 卡死超时、并发换图/连按热键、设置持久化、125%/150% DPI、副屏 Toast、干净机器离线启动尚未自动化。
3. **开机自启/启动项**：未实现；单实例启动已引入（二次启动聚焦现有窗口）。
4. **窗口位置/大小持久化**：未引入 `tauri-plugin-window-state`。
5. **图片仓库淘汰**：8 张上限按 HashMap 任意淘汰（可能淘汰当前图）；建议 LRU/提高上限。
6. **设置保存竞态**：逐键保存、响应 last-write-wins；建议 debounce + revision CAS。
7. **Toast 多显示器**：当前固定主屏工作区右下；应跟随当前显示器。
8. **表格识别**：复杂合并单元格/手写表格可能错位；UI 已提供可编辑兜底。
9. **PDF 限制**：当前按页识别，不能一次识别全部页；加密 PDF 不支持；PDF 页面渲染依赖 sidecar 的 PyMuPDF。

## 8. 复现命令

```powershell
# 依赖
npm install
pwsh -ExecutionPolicy Bypass -File .\sidecar\setup_sidecar.ps1

# Windows 本地构建 + 本地集成（自动定位 MSVC）
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Build-ScanScan.ps1
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Install-ScanScan.ps1
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Test-ScanScan.ps1 -CheckSingleInstance

# 测试
& sidecar\.venv\Scripts\python.exe sidecar\tools\test_workers.py
$bat = "D:\Code\VisualStudio_Community\VC\Auxiliary\Build\vcvars64.bat"
cmd /c "call `"$bat`" >nul 2>&1 && cargo test --manifest-path src-tauri\Cargo.toml --lib"
pwsh -ExecutionPolicy Bypass -File .\scripts\e2e_smoke.ps1
pwsh -ExecutionPolicy Bypass -File .\scripts\e2e_modes.ps1
```

## 9. 平台与跨平台内容说明

- 本仓库当前**只有 Windows 运行时代码**；未发现 macOS 源码目录或 `macOS` 分支（`git ls-remote` 仅 `master`）。
- 本轮 Windows 本地化未删除任何已跟踪文件；`package-lock.json` 中的 `darwin`/跨平台可选依赖保持原样，`Test-ScanScan.ps1` 会检查（当前 41 处 darwin 引用）。
- `bundle.targets` 仍为 `all`，未收窄为仅 Windows；Tauri 跨平台配置未被删除。
- 桌面快捷方式 `C:\Users\Administrator\Desktop\scanscan.lnk` 保持原文件与 SHA-256 不变；本地化脚本仅在缺失时创建，`-RepairDesktopShortcut` 显式开启才重建。

## 10. 变更记录

- 2026-12-02：首版本地开发完成；Claude UI 规格 + 视觉复审、独立架构审查；完成 timeout/异步重启/请求身份/剪贴板序列号/热键单飞/CSP 等修复；release 构建与端到端验证。
- 2026-12-04：Windows 本地化处理；加入单实例启动、中文应用/NSIS 元数据、`scripts/windows/` 构建/安装/验证脚本；保留桌面快捷方式并创建中文开始菜单快捷方式；Git 更新。