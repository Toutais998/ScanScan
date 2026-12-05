# File_Scan.md — ScanScan 文件清单与验证快照

> 生成时间：2026-12-02 18:55（Asia/Shanghai）
> 用途：给后续维护者/Agent 一份“仓库里有什么、怎么验证、哪些还没验证”的单页索引。
>
> 最近更新：2026-12-04（拉取 macOS/PDF 合并，完成 Windows 实机构建、PDF 批次与单实例/快捷方式回归）。

## 1. 项目定位

Windows 11 / macOS 本地离线桌面识别工具：**文本 → 剪贴板**、**公式 → LaTeX**、**表格 → TXT / XLSX**。Tauri 2 + Rust 外壳，React 19 前端，RapidOCR/RapidTable 与 TexTeller 长驻 Python worker。

## 2. 验证快照

| 检查项 | 命令 | 结果 |
| --- | --- | --- |
| 前端类型检查 + 构建 | `npm run build` | ✅ 通过（`tsc --noEmit` + Vite 8） |
| 后端编译 | `cargo check --manifest-path src-tauri/Cargo.toml`（vcvars64） | ✅ 通过 |
| Rust 单元测试 | `cargo test --manifest-path src-tauri/Cargo.toml --lib` | ✅ 3 passed（native OCR / TXT / XLSX） |
| Python worker 冒烟 | `sidecar\.venv\Scripts\python.exe sidecar\tools\test_workers.py` | ✅ text/table/formula 均 `ok:true` |
| 全局热键端到端 | `scripts\e2e_smoke.ps1`（debug 与 release 各一次） | ✅ PASS（剪贴板图片 → OCR → 复制 → Toast；release 902 ms） |
| 三模式 UI + 截图 | `scripts\e2e_modes.ps1` | ✅ 文本 91 字/5 行，表格 5×4、公式 GPU |
| Release 构建 | `scripts\windows\Build-ScanScan.ps1`（vcvars64） | ✅ 生成 `src-tauri\target\release\scanscan.exe`（6.85 MB，已 strip） |
| 冷启动/显示 | 双击 release exe | ✅ 窗口正常，无控制台窗口，托盘/热键可用 |
| TXT / XLSX 内容 | `cargo test --lib export` | ✅ TXT 分隔符正确；XLSX 为合法 ZIP 容器 |
| **macOS** 前端构建 | `npm run build`（macOS 27.2.1 arm64） | ✅ 通过（tsc + Vite 8） |
| **macOS** 后端编译 | `CARGO_TARGET_DIR=/tmp/scanscan-target cargo check --manifest-path src-tauri/Cargo.toml` | ✅ 0 error / 0 warning |
| **macOS** OCR worker 冒烟 | `sidecar/.venv/bin/python3 sidecar/ocr_worker.py`（Py3.13.18 + onnxruntime 1.32.0） | ✅ text 580 ms（5 行全对）、table 458 ms（4×5 全对） |
| **macOS** `.app` 打包 | `tauri build --config src-tauri/tauri.macos.conf.json` | ✅ 生成、ad-hoc 签名并安装到 `/Applications/ScanScan.app`（14.4 MB，含 `Resources/sidecar`） |
| **macOS** 资源打包 | `bundle.resources`（map 形式） | ✅ `Contents/Resources/sidecar/{ocr_worker.py,formula_worker.py,requirements.txt,models/slanet-plus.onnx}`，未包含 `.venv` |
| **macOS** 独立运行（仓库 `sidecar` 改名） | `mv sidecar sidecar.bak` 后启动 `.app` | ✅ 文本全局热键 PASS、表格 5×4 PASS（763 ms）、公式 MPS PASS（9134 ms）；已还原 `sidecar` |
| macOS 原生标题栏 | 启动截图 / `file` | ✅ 左上角原生红黄绿交通灯、自定义右上按钮隐藏、`Mach-O 64-bit executable arm64` |
| macOS 原生菜单 | 菜单栏截图 | ✅ 显示「ScanScan / 编辑 / 窗口」，含撤销/重做/剪切/复制/粘贴/全选 |
| PDF 多页批量（12 页测试件） | 打开 PDF → 开始识别（第 1–10 页） | ✅ 10 页全部完成（470–838 ms/页），按钮转为「继续识别（第 11–12 页）」 |
| PDF 合并与剪贴板 | `pbpaste` | ✅ `--- 第 1 页 ---` … `--- 第 10 页 ---` 共 10 段，自动复制 |
| PDF 批次 2 | 继续识别 | ✅ 11–12 页完成，按钮转为「全部识别完成」（禁用） |
| PDF 旋转与 dirty | 旋转当前批次页 | ✅ 页面旋转 90°、状态回「待识别」、按钮变为「重新识别当前 10 页」 |
| PDF 就地模式切换 | 切换到表格模式 | ✅ 保留 PDF，自动以表格模式重跑当前批次并合并行 |
| **macOS** 公式 worker 冒烟 | `formula_worker.py`（TexTeller Py3.14 + torch 2.14） | ✅ `ready` device=mps（init 10.4 s）、LaTeX 正确（5.6 s） |
| **macOS** 公式离线默认模型 | `SCANSCAN_TEXTELLER_MODEL` 置空 | ✅ `load_model(None)` 从 HF 缓存加载，全程离线 |
| **macOS** 缺 TexTeller 降级 | 解释器缺失 | ✅ 公式状态 `unavailable`，标题栏不误报「服务异常」 |
| **Windows** 合并后构建 | `scripts/windows/Build-ScanScan.ps1` | ✅ MSVC x64 release 6.85 MB，pdfjs worker 打入前端 |
| **Windows** 单实例/快捷方式 | `Test-ScanScan.ps1 -CheckSingleInstance` | ✅ 全部 PASS；`scanscan.lnk` 哈希/目标不变；二次启动仅 1 进程 |
| **Windows** PDF 批次 | `scripts/windows/Test-PdfFlow.ps1` | ✅ 打开 3 页 PDF；654/577/425 ms；剪贴板含 `--- 第 1–3 页 ---` 合并文本 |
| **Windows** 公式 worker | `test_workers.py`（自动补 `SCANSCAN_TEXTELLER_MODEL`） | ✅ CUDA ready 7.1 s，LaTeX 1.9 s |
| **Windows** 热键 E2E | `scripts/e2e_smoke.ps1 -Exe ...release...` | ✅ PASS（剪贴板图片 → OCR → 自动复制 → Toast） |
| **Windows** 原生 OCR | `cargo test --lib native_ocr` | ✅ PASS |
| **Windows** 设置默认值 | `cargo test --lib settings` | ✅ 旧 `settings.json` 缺 `formulaBeams` → 4；越界 → 4 |
| **Windows** 无界面 MCP | `sidecar/tools/test_headless_mcp.py` | ✅ `SMOKE RESULT: PASS`（协议/5 工具/beams 双轨/PDF/错误码） |

**已验证的环境**：Windows 11（Ryzen 7 5800X / RTX 3070 8 GB / WebView2 158 / Rust 1.98 MSVC / Node 24 / Python 3.13 sidecar / TexTeller Py3.13 + torch cu126）；macOS 27.2.1 arm64（Apple Silicon / Py3.13 sidecar / TexTeller MPS，详见 macOS 行）。

**未覆盖/未自动化的验证**：Windows 真实鼠标拖放 PDF（文件选择/批次路径已验证，拖放复用同一 `openPath`）、worker 超时/崩溃注入、并发识别中换图、剪贴板竞争、设置持久化重启、125%/150% DPI、副屏 Toast、干净机器离线启动、安装包。详见 `docs/reviews/ARCH_REVIEW.md` §4。

## 3. 关键运行路径

| 内容 | 路径 |
| --- | --- |
| Release 可执行文件 | `src-tauri/target/release/scanscan.exe` |
| Debug 可执行文件 | `src-tauri/target/debug/scanscan.exe` |
| 设置文件 | `%APPDATA%\com.scanscan.desktop\settings.json`（首次修改设置后生成） |
| Worker 日志 | `%APPDATA%\com.scanscan.desktop\logs\{ocr,formula}-worker.log` |
| OCR sidecar Python | `sidecar\.venv\Scripts\python.exe` |
| OCR sidecar Python（macOS） | 解析顺序：`SCANSCAN_OCR_PYTHON` → `sidecar/.venv/bin/python3`（若存在）→ `~/.scanscan/sidecar-venv/bin/python3`（外部副本，仓库改名后的回退） |
| 应用内 sidecar 资源（macOS） | `/Applications/ScanScan.app/Contents/Resources/sidecar/`（脚本 + ONNX 模型） |
| macOS 应用包 | `/Applications/ScanScan.app`（ad-hoc 签名，未公证） |
| macOS 构建产物（仓库外） | `/tmp/scanscan-target/release/bundle/macos/ScanScan.app` |
| 无界面 MCP 入口 | `sidecar/tools/headless_mcp.py`（stdio JSON-RPC，由 MCP 客户端用 sidecar venv 拉起） |
| 跨平台交接文档 | `docs/handoff/HANDOFF_SUMMARY.md`、`CHANGED_FILES.md`、`Next_Step.md` |
| OCR/表格模型 | `sidecar\models\slanet-plus.onnx`（RapidOCR 模型随 `rapidocr` wheel） |
| TexTeller Python | `D:\Code\Project\Python\TexTeller\.venv\Scripts\python.exe`（默认，可在设置中修改） |
| TexTeller 模型 | `D:\Code\Project\Python\TexTeller\hf_texteller`（Windows 默认） |
| TexTeller Python（macOS） | `/Users/huzirui/Desktop/Code/Python/TexTeller/.venv/bin/python3`（自动探测） |
| TexTeller 模型（macOS） | 留空 → `~/.cache/huggingface/hub/models--OleehyO--TexTeller` |
| 公式 worker 日志 | 配置目录下 `logs/formula-worker.log` |
| 截图/证据 | `screenshots\ui-text-result.png`、`ui-formula-result.png`、`ui-table-result.png`、`ui-settings.png`、`ui-toast.png`、`ui-main-dark.png`、`clipboard-result.txt` |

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
| `docs/handoff/*` | 本次跨平台迁移的三份中文交接文档 |
| `index.html` / `toast.html` | Vite 双入口（主窗口 / Toast 窗口） |
| `package.json` / `package-lock.json` / `tsconfig.json` / `vite.config.ts` | 前端构建配置 |
| `.gitignore` | 忽略 node_modules、target、sidecar/.venv、dist、日志等 |

### 4.2 前端 `src/`

| 文件 | 行数 | 作用 |
| --- | --- | --- |
| `main.tsx` | 16 | 主窗口 React 挂载 + 全局样式/KaTeX CSS |
| `App.tsx` | 326 | 主状态机、快捷键、拖放、识别请求身份校验、设置同步 |
| `api.ts` | 51 | Tauri invoke 封装 |
| `types.ts` | 73 | Settings/Image/Result/Runtime/Toast 类型（含 `formulaBeams`） |
| `theme.ts` | 27 | 深色/浅色/系统主题解析与应用 |
| `toast.tsx` | 101 | 独立 Toast 窗口：3 s 进度条、事件监听、自动隐藏 |
| `icons.tsx` | 163 | 自绘 1.5px 线性 SVG 图标集 |
| `components/TitleBar.tsx` | 54 | 无边框标题栏、服务状态、窗口控制 |
| `components/ModeRail.tsx` | 62 | 三模式 Tab、roving tabindex、设置入口 |
| `components/SourceCard.tsx` | 92 | 粘贴/打开/拖放/图片预览；识别中禁用输入 |
| `components/ResultPane.tsx` | 396 | 文本/公式/表格结果、复制、编辑、导出、错误/骨架状态；主按钮文案可由 props 覆盖（PDF 批次） |
| `components/PdfWorkspace.tsx` | 97 | PDF 缩略图网格：页码、批次高亮、拖拽重排、单页旋转、状态标签 |
| `lib/pdf.ts` | 70 | pdfjs 加载、页面渲染为 PNG/base64、`--- 第 X 页 ---` 合并 |
| `components/SettingsDrawer.tsx` | 318 | 设置抽屉、路径、诊断、焦点陷阱、公式精度（beams 1–6） |
| `components/Ui.tsx` | 105 | Badge/Spinner/Switch/Segmented/StatusRow/Kbd |
| `styles/tokens.css` | 169 | 唯一颜色/字号/间距/动效 token 源 |
| `styles/app.css` | 1186 | 主窗口布局与组件样式 |
| `styles/toast.css` | 151 | Toast 卡片/进度条/关键帧 |

### 4.3 Rust 后端 `src-tauri/`

| 文件 | 行数 | 作用 |
| --- | --- | --- |
| `src/lib.rs` | 362 | Tauri builder、AppState、单实例插件、托盘、全局热键、窗口关闭、诊断 |
| `src/commands.rs` | 626 | invoke 命令、识别编排、PDF 文件读取、自动复制、剪贴板序列号保护、热键单飞 |
| `src/workers.rs` | 481 | Python worker 生命周期、JSONL、启动/调用超时、临时图片、重启 |
| `src/native_ocr.rs` | 162 | Windows.Media.Ocr（BGRA、zh 优先、标点/空格归一化）**仅 Windows** |
| `src/native_ocr_stub.rs` | 13 | 非 Windows 占位实现：同名 API，始终 `Err`，由 RapidOCR 兜底 |
| `src/images.rs` | 109 | 剪贴板/文件图片、PNG + 预览 data URL、内存图片仓库 |
| `src/settings.rs` | 281 | 设置 JSON 默认值/读写/路径推导、`formula_beams`（默认 4，1–6 钳制）、4 个默认值单元测试 |
| `src/toast.rs` | 103 | Toast 位置、WS_EX_NOACTIVATE、焦点恢复、3 s 自动隐藏 |
| `src/export.rs` | 136 | TXT/XLSX 写入（含单元测试）与 rfd 保存对话框 |
| `Cargo.toml` / `Cargo.lock` | — | Rust 依赖锁定（Tauri 2.13、windows 0.62、单实例插件；`Cargo.lock` 已入库） |
| `tauri.conf.json` | — | 窗口、CSP/devCsp、能力、构建配置、Windows 元数据与 NSIS 简中配置（bundle.active=false，Windows 路径不变） |
| `tauri.macos.conf.json` | — | macOS 叠加配置：`bundle.active=true`、`targets=["app"]`、`icons/icon.icns`、`bundle.resources`（sidecar 脚本与模型 → `Resources/sidecar`） |
| `icons/icon.icns` | — | macOS 应用图标（由现有 PNG 经 `iconutil` 生成） |
| `capabilities/default.json` | — | main/toast 窗口权限 |
| `icons/*` | — | 由 `scripts/make_icons.py` 生成的应用图标 |

### 4.4 Python sidecar `sidecar/`

| 文件 | 行数 | 作用 |
| --- | --- | --- |
| `ocr_worker.py` | 241 | RapidOCR + RapidTable JSONL worker；HTML 表格归一化、行排序、stderr 日志重定向 |
| `formula_worker.py` | 158 | TexTeller 常驻 worker；CUDA/MPS/CPU 设备选择、离线环境变量、模型目录解析、LaTeX 清洗 |
| `requirements.txt` | — | `rapidocr==3.10.0`、`rapid-table==3.0.2`、`tqdm==4.70.1`、`pymupdf==2.2` |
| `tools/headless_mcp.py` | 481 | 无界面 stdio MCP 服务器：双 worker 子进程监管、`ocr_formula`/`ocr_text_table`/`render_pdf_pages`/`set_formula_beams`/`get_config` |
| `tools/test_headless_mcp.py` | 169 | MCP 冒烟测试（协议、五工具、beams 双轨、PDF、错误码） |
| `setup_sidecar.ps1` | 45 | 创建 `sidecar\.venv`（Py3.13）、装依赖、预置表格模型、预热 |
| `models/slanet-plus.onnx` | 7.4 MB | RapidTable 表格结构模型（离线必需） |
| `tools/test_workers.py` | — | 三个 worker 的协议冒烟测试 |
| `tools/make_samples.py` | — | 生成中文文本/表格/公式测试图 |
| `tools/make_sample_pdf.py` | 18 | 用 PIL 把三张样图合成 `sample_multipage.pdf`（3 页） |

### 4.5 脚本与资源 `scripts/`, `assets/`

| 文件 | 作用 |
| --- | --- |
| `assets/samples/text_zh.png` | 1000×380 中文单据样图 |
| `assets/samples/table_zh.png` | 850×460 4×5 中文表格样图 |
| `assets/samples/formula.png` | 含积分/求和的公式样图 |
| `assets/samples/sample_multipage.pdf` | 3 页多页 PDF 样张（文本/公式/表格各一页），用于验证批量识别 |
| `scripts/e2e_smoke.ps1` | 全局热键 + 剪贴板 + Toast 端到端测试 |
| `scripts/e2e_modes.ps1` | 驱动真实窗口完成三模式并截图 |
| `scripts/make_icons.py` | 生成 Tauri 图标 |
| `scripts/windows/Build-ScanScan.ps1` | 自动定位 MSVC/vcvars 并构建 release/debug，不修改快捷方式 |
| `scripts/windows/Install-ScanScan.ps1` | 保留现有桌面快捷方式，按需创建中文开始菜单快捷方式 |
| `scripts/windows/Test-ScanScan.ps1` | 校验 exe、快捷方式、WebView2、sidecar/模型、跨平台内容与单实例 |
| `scripts/windows/Test-PdfFlow.ps1` | Windows PDF 原生选择 → pdfjs 工作区 → 3 页批次 → 合并剪贴板断言 |
| `scripts/set_clipboard_image.ps1`、`send_hotkey.ps1`、`send_keys.ps1` | E2E 辅助脚本（STA 剪贴板/按键） |
| `screenshots/*` | 真实 UI 截图与热键识别结果；新增 `ui-pdf-workspace-windows.png`、`ui-pdf-batch-windows.png` |

## 5. 设计与实现要点

- **默认文本引擎 RapidOCR 3.10**；Windows OCR 作为可选快路径，失败/空结果自动互相回退。
- **3 秒 Toast**：独立透明置顶窗口；CSS `scaleX(0→1) 3000ms linear`，3.0 s 完成后 120 ms 淡出；Rust 3.45 s 兜底隐藏。
- **表格**：RapidTable SLANet_plus → HTML → Python 解析成矩形 rows → 前端可编辑网格；TXT 分隔符默认 `|`；XLSX 由 `rust_xlsxwriter` 生成。
- **公式**：TexTeller 常驻 worker，首次加载约 7–10 s，之后约 2 s/张（RTX 3070）。`beams` 默认 4（1–6 可调，设置项 `formulaBeams`）；每次公式请求随 payload 下发，修改不重启模型。实测 beams=1 会把 `-\infty` 误读为 `\cdots`，故默认保持 4。
- **无界面 MCP**：`sidecar/tools/headless_mcp.py` 用 stdio JSON-RPC 暴露同一套能力；按需以各自解释器拉起 `ocr_worker` / `formula_worker` 子进程并复用其 JSONL 协议，不依赖 Tauri、不读写 `settings.json`，`beams` 为 MCP 会话内默认值（可单次覆盖）。
- **生命周期保护**：worker 启动/调用均带超时看门狗（超时 `taskkill /T /F` 整棵进程树）；重启/设置路径变更走后台线程；热键单飞；剪贴板序列号变化时跳过自动复制。
- **单实例**：`tauri-plugin-single-instance` 在二次启动时聚焦已有窗口，避免重复托盘与重复 Python worker。
- **PDF**：pdfjs 在前端按页渲染 → base64 经 `load_image_base64` 入 ImageStore，逐页识别、10 页一批、按当前页序合并；后端不引入 PyMuPDF。Windows 下 `read_file_base64` / `load_image_base64` / `pick_file_path` 已改为 blocking-pool async，避免批次阻塞 WebView。
- **安全/离线**：运行时无网络请求；报告/模型本地；生产 CSP 不含 Vite dev 源（`devCsp` 单独配置）。

## 6. 协作记录

| Task | Agent/Model | 结果 |
| --- | --- | --- |
| T001 | Claude Code / claude-sonnet-5-5 | ✅ VERIFIED — UI/UX 设计规格，已落地为 tokens/布局/组件 |
| T002 | Codex / gpt-6.2-sol | ⛔ BLOCKED — provider HTTP 403 / Cloudflare；未伪造结果 |
| T003 | Claude Code / claude-sonnet-5-5 | ✅ VERIFIED — 视觉审核；P0/P1 已修复（焦点环、抽屉焦点陷阱、表格预览、公式缩放、数值对齐等） |
| T004 | DSH arch-reviewer（替代 T002） | ✅ VERIFIED — 独立架构/代码审查，报告 `docs/reviews/ARCH_REVIEW.md` |
| T005 | DSH 4× 只读子代理 | ✅ VERIFIED — 技术栈/OS 耦合、Git 产物、文档结构、macOS 打包四路并行探查 |
| T006 | agy（Google AI Pro，1-shot 只读） | ✅ VERIFIED — macOS 移植风险与打包策略诊断（110 s 返回完整结论） |
| T007 | Codex / gpt-6.2-sol（×2 并行写入） | ✅ VERIFIED — Cargo/lib 平台门控、toast/settings/workers 可移植化 |
| T008 | Codex / gpt-6.2-sol（只读回归审计） | ✅ VERIFIED — Windows 回归 + 根目录白名单 + `/Applications` 产物审计 |
| T101 | agy（1-shot 只读） | ⛔ BLOCKED — 超过 90 s 熔断，改用 Codex 只读会诊 |
| T101R | Codex / gpt-6.2-sol（只读设计评审） | ✅ VERIFIED — 模型目录语义、MPS 回退、preload 策略、设备显式化 |
| T102A | Codex / gpt-6.2-sol（写入） | ✅ VERIFIED — `formula_worker.py` 支持 MPS/离线缓存/设备覆盖 |
| T102B | Codex / gpt-6.2-sol（写入） | ✅ VERIFIED — `settings.rs` 跨平台探测、`workers.rs` 可用性降级、`commands.rs` preload |
| T102C | Codex / gpt-6.2-sol（写入） | ✅ VERIFIED — 平台化占位符 + 结果显示 MPS |
| T103 | Codex / gpt-6.2-sol（只读审计） | PENDING — 回归审计 |
| T104 | DSH 3× 只读子代理 | ✅ VERIFIED — sidecar 可复用性、Tauri 配置持久化、设置 UI/文档三路并行探查 |
| T105a | agy（1-shot 只读） | ⛔ 超时熔断（85 s 无产出）；claude-sonnet-5-5 兜底亦超 180 s → 由 DSH 定稿规格 |
| T105b | Codex / gpt-6.2-sol（写入） | ✅ VERIFIED — `formula_beams` 前端/TS/Rust/请求 payload 全链路 |
| T106 | Codex / gpt-6.2-sol（只读审计） | ✅ 见 `.ai_handoff/T006_codex.log` 结论 |

## 7. 已知问题 / 后续 TODO

按优先级：

1. **打包分发**：Windows 侧 `bundle.active=false`，sidecar/模型/TexTeller 未随 exe 打包；`bundle.resources` + portable Python 是 Windows 侧的首要工作。macOS 侧已把 sidecar 代码与模型打进 `Contents/Resources/sidecar`，checkout 改名后仍可运行；剩余外部依赖为 `~/.scanscan/sidecar-venv` 与 TexTeller/HF 缓存。
2. **深度验收**：worker 卡死超时、并发换图/连按热键、设置持久化、125%/150% DPI、副屏 Toast、干净机器离线启动尚未自动化。
3. **单实例**：已由 `tauri-plugin-single-instance` 解决；Windows 实机已验证二次启动只保留 1 个进程并聚焦主窗。
4. **窗口位置/大小持久化**：未引入 `tauri-plugin-window-state`。
5. **图片仓库淘汰**：8 张上限按 HashMap 任意淘汰（可能淘汰当前图）；建议 LRU/提高上限。
6. **设置保存竞态**：逐键保存、响应 last-write-wins；建议 debounce + revision CAS。
7. **Toast 多显示器**：当前固定主屏工作区右下；应跟随当前显示器。
8. **表格识别**：复杂合并单元格/手写表格可能错位；UI 已提供可编辑兜底。

## 8. 复现命令

```powershell
# 依赖
npm install
pwsh -ExecutionPolicy Bypass -File .\sidecar\setup_sidecar.ps1

# 构建（Windows 本地化脚本自动定位 MSVC）
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Build-ScanScan.ps1
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Install-ScanScan.ps1
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Test-ScanScan.ps1 -CheckSingleInstance
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Test-PdfFlow.ps1

# 测试
& sidecar\.venv\Scripts\python.exe sidecar\tools\test_workers.py
cmd /c "call `"$bat`" >nul 2>&1 && cargo test --manifest-path src-tauri\Cargo.toml --lib"
pwsh -ExecutionPolicy Bypass -File .\scripts\e2e_smoke.ps1
pwsh -ExecutionPolicy Bypass -File .\scripts\e2e_modes.ps1
```

macOS 复现命令：

```bash
npm install
uv venv --python 3.13 sidecar/.venv
uv pip install --python sidecar/.venv/bin/python3 -r sidecar/requirements.txt
CARGO_TARGET_DIR=/tmp/scanscan-target cargo check --manifest-path src-tauri/Cargo.toml
printf '{"id":1,"op":"text","image":"%s"}\n' "$PWD/assets/samples/text_zh.png" | sidecar/.venv/bin/python3 sidecar/ocr_worker.py
CARGO_TARGET_DIR=/tmp/scanscan-target npm run tauri build -- --config src-tauri/tauri.macos.conf.json
codesign --force --deep --sign - /tmp/scanscan-target/release/bundle/macos/ScanScan.app
```

## 9. 变更记录

- 2026-12-04（六）：Windows 本地化回归。重新拉取并核对 `origin/master`/`master`（`96717f5`）；Windows MSVC 构建通过（release 6.85 MB）；`Test-ScanScan.ps1 -CheckSingleInstance` 全 PASS；新增 `scripts/windows/Test-PdfFlow.ps1` 并验证 3 页 PDF 批次/合并复制 PASS；`test_workers.py` 在 Windows 下自动补 TexTeller 本地模型路径；`read_file_base64` / `load_image_base64` / `pick_file_path` 改为 blocking-pool async，避免 PDF 批次阻塞 WebView；保留桌面快捷方式哈希与全部 Mac 内容。
- 2026-12-04（五）：合并 `origin/master`（Windows 本地化 + PDF 分支）。PDF 统一保留本地 pdfjs 批量方案，移除云端 PyMuPDF 分支（`pdf_info`/`pdf_page` worker 操作、`pick_input`/`load_input_path`/`load_pdf_page` 命令、`pymupdf` 依赖、`test_pdf_worker.py`、`e2e_pdf.ps1` 与旧 PDF 截图）；吸收单实例插件、`scripts/windows/` 构建/安装/测试脚本、NSIS 简中元数据、`Cargo.lock` 与 `sample_multipage.pdf`。
- 2026-12-04（四）：PDF 多页批量识别 + macOS 托盘区域截屏 + 就地模式切换 + 原生标题栏。新增 `src/lib/pdf.ts`、`src/components/PdfWorkspace.tsx`、`src/styles/pdf.css`；Rust 新增 `read_file_base64` / `load_image_base64` / `pick_file_path` 命令与 `capture_region`（`screencapture -i -c`）、macOS 原生 App/编辑/窗口菜单、托盘「区域截屏识别」；macOS 叠加配置开启原生红绿灯（`decorations:true` + `titleBarStyle:Overlay` + `hiddenTitle:true`），前端按平台隐藏自定义窗口按钮。
- 2026-12-04（三）：macOS `.app` 自包含打包。`tauri.macos.conf.json` 增加 map 形式 `bundle.resources`，把 `sidecar` 脚本与 `slanet-plus.onnx` 写入 `Contents/Resources/sidecar`；`resolve_root()` 增加 `resource_dir` / `_up_` 探测；新增外部解释器回退 `~/.scanscan/sidecar-venv`（`SCANSCAN_OCR_PYTHON` 可覆盖）；TexTeller 候选增加 `$HOME` 常见布局。以「仓库 `sidecar` 改名」方式验证文本/表格/公式三模式全部 PASS。同时清理 TexTeller 仓库 32 MB 日志与全部 `__pycache__`。
- 2026-12-04（二）：macOS 公式识别打通。`formula_worker.py` 支持 CUDA→MPS→CPU 自动设备选择、空模型目录走 HuggingFace 离线缓存、模型目录错误给出中文修复提示；`settings.rs` 新增 TexTeller 跨平台探测（仓库上级 `Python/TexTeller`、上两级、`~/TexTeller`）与旧路径迁移，`formula_model_dir` 缺省为空；`workers.rs` 在解释器缺失时降级为 `unavailable` 而非 `error`；`commands.rs` 的 `restart_workers` 改为遵循用户 preload 设置；前端占位符平台化、公式结果标注 MPS。
- 2026-12-04：macOS 跨平台移植。`windows` crate 改为 Windows 目标专属依赖；新增 `native_ocr_stub.rs`；`toast`/`settings`/`workers` 平台分支化；新增 `tauri.macos.conf.json` 与 `icon.icns`；macOS sidecar 用 CPython 3.13.18 重建并冒烟通过；`.app` 打包、ad-hoc 签名并安装到 `/Applications`；`.gitignore` 全面重写并取消跟踪 `src-tauri/gen/schemas/`；README/AGENTS 增补 macOS 章节与中文提交约定。
- 2026-12-02：首版本地开发完成；Claude UI 规格 + 视觉复审、独立架构审查；完成 timeout/异步重启/请求身份/剪贴板序列号/热键单飞/CSP 等修复；release 构建与端到端验证。