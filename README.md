# ScanScan · 本地离线识别工作台

> Windows 11 / macOS · Tauri 2 / Rust · React 19 · 文本 / 公式 / 表格三合一

ScanScan 是一个完全本地运行的桌面识别工具。截图、粘贴或拖入图片，即可完成**中文文本识别**、**公式转 LaTeX** 和**表格转 TXT / Excel**。识别完成后默认自动写入系统剪贴板，并在屏幕右下角弹出 **3 秒**进度提示。

![文本识别结果](screenshots/ui-text-result.png)

## 目录

- [功能](#功能)
- [截图](#截图)
- [技术架构](#技术架构)
- [跨平台支持](#跨平台支持windows--macos)
- [目录结构](#目录结构)
- [OCR 选型（2026-12 实测）](#ocr-选型2026-12-实测)
- [快速开始](#快速开始)
- [使用方式](#使用方式)
- [快捷键](#快捷键)
- [设置与配置文件](#设置与配置文件)
- [实测性能](#实测性能)
- [已知限制](#已知限制)
- [故障排查](#故障排查)
- [项目文档与协作](#项目文档与协作)

## 功能

### 1. 文本识别

- 支持 **粘贴剪贴板图片**、**拖放图片**、**打开本地图片**三种输入方式；
- 默认使用 **RapidOCR 3.10（PP-OCRv6 small，ONNX Runtime，CPU）**，对中文混排、标点、数字的准确率明显优于系统 OCR；
- 可在设置中切换到 **Windows 本机 OCR** 快路径（约 0.1 秒，但中文准确率较低；macOS 不适用，自动回退 RapidOCR）；任一引擎失败/空结果会自动回退到另一引擎；
- 识别完成后默认自动复制到系统剪贴板，并弹出 **3 秒**提示窗；进度条从左到右匀速填满，恰好 3 秒后自动消失；
- 结果可在文本框内直接编辑、复制。

### 2. 公式识别

- 调用本机已部署的 **TexTeller**（ViT + TrOCR）；Windows 复用本地 `hf_texteller`，macOS 默认使用 HuggingFace 缓存中的同一份权重；
- 图片 → LaTeX；设备自动选择 CUDA → Apple Silicon **MPS** → CPU，可用 `SCANSCAN_TEXTELLER_DEVICE=cpu` 强制指定；
- LaTeX 源码可编辑，右侧用 KaTeX 实时渲染预览，可一键复制；
- 公式 worker 常驻进程，模型只加载一次；Windows（RTX 3070）约 2 秒/张，macOS（MPS）约 5–7 秒/张；
- 公式精度（`beams`）在设置中可调 **1–6，默认 4**：默认值优先保证准确率；实测 `beams=1` 会把 `-\infty` 误读为 `\cdots`，因此不建议调低。

### 3. 表格识别

- 使用 **RapidTable 3.0.2（SLANet_plus，ONNX）** 识别裁剪后的表格图片；
- 识别结果以可编辑网格展示，可直接修改单元格；
- 支持按设置的分隔符（默认 `|`）导出 **TXT**，或直接导出 **XLSX**（带表头样式、边框、列宽、冻结首行）；
- 内置表格模型，离线可用。

### 4. 桌面集成

- 全局热键 **`Alt+Shift+O`**：不打开主窗口，直接识别剪贴板图片 → 自动复制 → 弹出 3 秒提示；
- **macOS 托盘区域截屏**：单击菜单栏托盘图标呼出系统框选截图（等同 `Cmd+Shift+4` 到剪贴板），截图完成后自动聚焦主窗口并开始识别；右键菜单首项「区域截屏识别」为备用入口；
- **PDF 多页批量识别**：拖入或打开 PDF 后生成页面缩略图，支持拖拽重排、单页 90° 旋转，按 **10 页/批** 顺序识别，自动合并为 `--- 第 X 页 ---` 分页文本并复制到剪贴板；
- 托盘菜单：打开主窗口、识别剪贴板图片、退出；关闭主窗口默认最小化到托盘；
- **单实例运行**：再次双击 exe 或快捷方式只聚焦已有窗口，不会启动第二套托盘与 Python worker；
- 无边框主窗口、深色/浅色/跟随系统主题、可拖拽、可调整大小；
- 所有识别均为本地推理，不上传图片，不需要登录。

## 截图

| 文本识别                                | 公式识别                                   |
| --------------------------------------- | ------------------------------------------ |
| ![文本](screenshots/ui-text-result.png) | ![公式](screenshots/ui-formula-result.png) |

| 表格识别                                 | 设置与诊断                           |
| ---------------------------------------- | ------------------------------------ |
| ![表格](screenshots/ui-table-result.png) | ![设置](screenshots/ui-settings.png) |

| Windows PDF 工作区 | Windows PDF 批次结果 |
| --- | --- |
| ![Windows PDF 工作区](screenshots/ui-pdf-workspace-windows.png) | ![Windows PDF 批次结果](screenshots/ui-pdf-batch-windows.png) |

![3 秒复制提示](screenshots/ui-toast.png)

## 技术架构

```text
┌────────────── ScanScan (Tauri 2 / Rust) ──────────────┐
│  React 19 WebView  ◄──── invoke / events ────►  Rust core            │
│  主窗口 · 3 秒 Toast      ├─ 图片内存缓存 / 剪贴板（arboard）          │
│                           ├─ Windows.Media.Ocr（可选快路径，仅 Windows）│
│                           ├─ 托盘 / 全局热键 / 窗口 / 设置             │
│                           ├─ TXT / XLSX 导出（rust_xlsxwriter / rfd）  │
│                           └─ Python worker 管理器（JSONL over stdio）  │
└───────────────┬───────────────────────────────────────────────────────┘
                │
    ┌───────────┴────────────┐
    │ ocr_worker.py          │         ┌──────────────────────────────┐
    │ sidecar/.venv（Py3.13）│         │ formula_worker.py            │
    │ RapidOCR + RapidTable  │         │ TexTeller .venv（Py3.13）    │
    │ ONNX Runtime（CPU）     │         │ torch CUDA / Apple MPS       │
    └────────────────────────┘         └──────────────────────────────┘
```

- 前后端通过 Tauri `invoke` 命令通信；图片只在前端与 Rust 之间传一次预览，识别时由 Rust 写入 ASCII 临时文件交给 Python，避免大图反复 base64。
- Python worker 长驻、模型只加载一次；请求带自增 `id`，Rust 串行等待对应响应；进程崩溃后下次请求自动重启。
- OCR/表格 worker 与公式 worker 分离：一个负责 ONNX CPU，一个负责 CUDA/MPS，互不阻塞。

## 跨平台支持（Windows / macOS）

仓库同时支持 Windows 与 macOS，两套构建路径互不干扰：Windows 行为与配置保持原样，macOS 通过独立的 `src-tauri/tauri.macos.conf.json` 叠加配置构建。

| 能力 | Windows | macOS（Apple Silicon） |
| --- | --- | --- |
| 主窗口 / 托盘 / 全局热键 / 设置 | ✅ | ✅ |
| 文本识别（RapidOCR） | ✅ | ✅ |
| 表格识别（RapidTable） | ✅ | ✅ |
| 公式识别（TexTeller） | ✅ CUDA 优先 | ✅ MPS 优先（需本机已部署 TexTeller） |
| 本机系统 OCR 快路径 | ✅ Windows.Media.Ocr | ➖ 不适用，自动回退 RapidOCR |
| 剪贴板图片 / 文本 | ✅ | ✅ |
| 3 秒 Toast | ✅ `WS_EX_NOACTIVATE` 不抢焦点 | ✅ 置顶浮层（macOS 全屏 Space 下不显示） |

平台差异全部通过 `#[cfg(windows)]` / `#[cfg(not(windows))]` 隔离，不引入运行时分支：

- `src-tauri/Cargo.toml`：`windows` crate 位于 `[target.'cfg(windows)'.dependencies]`，macOS 不会拉取；
- `src-tauri/src/native_ocr.rs`：WinRT OCR 仅在 Windows 编译；macOS 编译 `native_ocr_stub.rs`，接口保持一致；
- `src-tauri/src/toast.rs`：Win32 焦点恢复仅 Windows 生效；macOS 用 `Monitor::work_area()` 定位 + `set_focusable(false)`；
- `src-tauri/src/settings.rs`：venv Python 路径按平台解析（`Scripts/python.exe` ↔ `bin/python3`）；
- `src-tauri/src/workers.rs`：非 ASCII 临时目录回退按平台选择（`C:\ProgramData\ScanScan\tmp` ↔ `/tmp/scanscan`）。

> 说明：Tauri 自 2.12.1 起 macOS 透明窗口私有 API 始终启用，因此无需 `macOSPrivateApi` 配置项。

## 目录结构

```text
ScanScan/
├─ README.md / AGENTS.md / File_Scan.md   根目录仅保留这三份文档
├─ docs/                                  设计规格、OCR 调研、架构复审、交付交接
│  └─ handoff/                            HANDOFF_SUMMARY / CHANGED_FILES / Next_Step
├─ index.html / toast.html                Vite 多页入口
├─ src/                                   React 前端（组件、图标、样式、tokens）
│  ├─ lib/pdf.ts                          pdfjs 渲染与分页合并工具
│  └─ components/PdfWorkspace.tsx         PDF 缩略图网格（重排 / 旋转 / 批次）
├─ src-tauri/                             Rust / Tauri 后端
│  ├─ src/                                commands · workers · toast · native_ocr · export
│  ├─ tauri.conf.json                     Windows / 通用配置（保持不变）
│  └─ tauri.macos.conf.json               macOS `.app` 叠加配置（含 bundle.resources）
├─ sidecar/                               ocr_worker.py、formula_worker.py、模型、依赖清单、.venv
├─ assets/samples/                        中文文本 / 表格 / 公式样例图
├─ scripts/                               图标生成与 E2E 脚本
└─ screenshots/                           E2E 截图与验证产物
```

## OCR 选型（2026-12 实测）

| 方案                               | 运行方式                            | 本机实测                                     | 结论                     |
| ---------------------------------- | ----------------------------------- | -------------------------------------------- | ------------------------ |
| **RapidOCR 3.10 / PP-OCRv6 small** | Python + ONNX Runtime，模型随 wheel | 1000×380 中文单据 ≈ **0.65–0.8 s**，识别全对 | **默认文本引擎**         |
| Windows.Media.Ocr                  | Rust `windows` crate，系统语言包    | ≈ 0.10 s，但中文有错字、标点被改写           | 可选快路径（仅 Windows） |
| RapidTable 3.0.2 / SLANet_plus     | Python + ONNX Runtime               | 4×5 表格 ≈ **0.45–0.65 s**，单元格全对       | 表格默认                 |
| **TexTeller**                      | PyTorch CUDA / MPS，1.1 GB 模型     | 加载 ≈ 7–10 s；单张 ≈ **2.0 s**（RTX 3070）/ **5–7 s**（MPS） | 公式默认（复用已有部署） |
| PaddleOCR                          | PaddlePaddle 运行时                 | 未集成；安装大、首启下载多                   | 不纳入 v1                |
| Tesseract / EasyOCR / Surya        | 独立引擎                            | 中文复杂版面弱或体积过大                     | 不纳入 v1                |

更完整的候选对比、体积与许可说明见 [`docs/research/OCR_RESEARCH.md`](docs/research/OCR_RESEARCH.md)。

## 快速开始

### 环境要求

**Windows**

| 组件          | 版本 / 说明                                                                   |
| ------------- | ----------------------------------------------------------------------------- |
| Windows       | Windows 10/11 x64，建议 Windows 11                                            |
| WebView2      | 已随 Edge 安装（本机 158.x）                                                  |
| Node.js       | 24.x（仅构建前端需要）                                                        |
| Rust          | 1.98+，`x86_64-pc-windows-msvc`                                               |
| Visual Studio | VS 2022 C++ 生成工具（MSVC 14.52）；本机位于 `D:\Code\VisualStudio_Community` |
| Python        | 3.13（sidecar 使用；不要用系统 3.14 建 sidecar）                              |
| TexTeller     | 已部署在 `D:\Code\Project\Python\TexTeller`，含 `.venv` 与 `hf_texteller`     |

**macOS**

| 组件     | 版本 / 说明                                                       |
| -------- | ----------------------------------------------------------------- |
| macOS    | 12+（Apple Silicon 已验证；Intel 未验证）                         |
| Xcode CLT| `xcode-select --install`（提供 SDK 与 `codesign`）                |
| Node.js  | 24.x（构建前端）                                                  |
| Rust     | 1.98+，`aarch64-apple-darwin`（`rustup target add` 通常已就绪）     |
| Python   | 3.13（推荐 `uv python install 3.13`，系统自带 3.14/3.15 不可用）   |
| TexTeller| 已部署在 `/Users/huzirui/Desktop/Code/Python/TexTeller`（Py3.14 venv + torch 2.14，MPS 可用） |

### 1. 安装前端依赖

```bash
npm install
```

### 2. 准备 OCR/表格 sidecar

**Windows**（在仓库根目录运行）：

```powershell
pwsh -ExecutionPolicy Bypass -File .\sidecar\setup_sidecar.ps1
```

**macOS**：

```bash
uv venv --python 3.13 sidecar/.venv
uv pip install --python sidecar/.venv/bin/python3 -r sidecar/requirements.txt
```

脚本会：创建 `sidecar/.venv`（Python 3.13）→ 安装 `rapidocr==3.10.0`、`rapid-table==3.0.2`、`tqdm` → 使用已内置的 `sidecar/models/slanet-plus.onnx` → 预热 OCR 模型。首次执行需要联网下载 Python 包；之后识别全程离线。

### 3. 配置 TexTeller（公式功能，可选）

默认按以下顺序自动探测 TexTeller 根目录，取第一个存在 `.venv` 的候选：

1. `<仓库上级>/Python/TexTeller`（macOS 布局，本机命中 `/Users/huzirui/Desktop/Code/Python/TexTeller`）
2. `<仓库上两级>/Python/TexTeller`（Windows 布局，即 `D:\Code\Project\Python\TexTeller`）
3. `~/TexTeller`

如果目录不同，打开 ScanScan → 设置 → 路径，填写：

- `TexTeller Python`：`.../TexTeller/.venv/Scripts/python.exe`（macOS 为 `.../TexTeller/.venv/bin/python3`）
- `TexTeller 模型目录`：**可留空**。留空时使用 HuggingFace 本地缓存中的默认模型（`OleehyO/TexTeller`，离线可用）；Windows 若存在 `hf_texteller` 目录则自动填入。

> 设备策略：默认 `auto`（CUDA → MPS → CPU）。如需强制 CPU 排查问题，启动应用前设置 `SCANSCAN_TEXTELLER_DEVICE=cpu`。

worker 会设置 `HF_HUB_OFFLINE=1` / `TRANSFORMERS_OFFLINE=1`，不会联网下载。

### 4. 构建

**Windows** — 在 **x64 Native Tools Command Prompt for VS 2022**（或先执行 `vcvars64.bat` 的终端）中：

```powershell
npm run tauri build
```

如果当前 PowerShell 没有 MSVC 环境，可以：

```powershell
$bat = "D:\Code\VisualStudio_Community\VC\Auxiliary\Build\vcvars64.bat"
cmd /c "call `"$bat`" >nul 2>&1 && npm run tauri build"
```

也可以直接使用 Windows 本地化脚本（自动定位 MSVC，不修改任何快捷方式）：

```powershell
# 1) 构建 release
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Build-ScanScan.ps1
# 2) 创建中文开始菜单快捷方式；已存在的桌面快捷方式原样保留
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Install-ScanScan.ps1
# 3) 校验 exe、快捷方式、WebView2、sidecar/模型与跨平台内容
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Test-ScanScan.ps1
# 4) 验证 Windows PDF 打开、批次识别与合并复制
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Test-PdfFlow.ps1
```

产物：`src-tauri\target\release\scanscan.exe`。当前 `bundle.active=false`，只生成可执行文件，不生成 MSI/NSIS 安装包；NSIS 简体中文语言配置已预置，待打包 sidecar 与 TexTeller 后再启用。

**macOS** — 在仓库根目录：

```bash
CARGO_TARGET_DIR=/tmp/scanscan-target \
  npm run tauri build -- --config src-tauri/tauri.macos.conf.json
```

产物：`/tmp/scanscan-target/release/bundle/macos/ScanScan.app`（约 14 MB）。`tauri.macos.conf.json` 只叠加 macOS 所需字段（`bundle.active=true`、`targets=["app"]`、`icons/icon.icns`、`bundle.resources`），Windows 配置 `tauri.conf.json` 保持不变。

打包会把 sidecar **代码与模型**复制进应用包：`Contents/Resources/sidecar/{ocr_worker.py,formula_worker.py,requirements.txt,models/slanet-plus.onnx}`，因此应用启动后不再依赖 checkout 里的 `sidecar/` 目录；Python 解释器与 TexTeller 仍为外部依赖（见「故障排查」）。未签名构建需 ad-hoc 签名后才能稳定启动：

```bash
codesign --force --deep --sign - "/tmp/scanscan-target/release/bundle/macos/ScanScan.app"
cp -R "/tmp/scanscan-target/release/bundle/macos/ScanScan.app" /Applications/
open "/Applications/ScanScan.app"
```

开发调试：

```bash
npm run tauri dev                                            # 两端通用
# Windows 需先在 MSVC 环境；macOS 直接可跑
```

> 注意：Windows 上 `cargo build` 直接编译前需要 MSVC 环境；这是 Windows Rust 的常见前置条件，macOS 无此要求。

## 使用方式

1. 打开 ScanScan；左侧选择「文本 / 公式 / 表格」。
2. 点击「粘贴」读取剪贴板图片，或拖放/打开文件；
3. 点击「识别」，或按 `Ctrl+Enter`（macOS 为 `⌘+Enter`）；
4. 文本模式：自动复制 + 3 秒右下角提示；结果可编辑后再次复制；
5. 公式模式：检查 LaTeX 与预览后复制；
6. 表格模式：修正单元格 → 设置分隔符 → 导出 TXT 或 XLSX；
7. 任何时候按 `Alt+Shift+O`（macOS 为 `⌥+Shift+O`），都会直接识别当前剪贴板图片（无需主窗口）。
8. macOS：单击菜单栏托盘图标框选截屏 → 自动识别截图内容；右键菜单首项「区域截屏识别」等效。

### PDF 多页批量识别

1. 把 `.pdf` 拖入窗口，或「打开文件」选择 PDF；左侧生成带页码的缩略图网格。仓库自带 `assets/samples/sample_multipage.pdf`（3 页）可直接用于验证。
2. 批次固定 10 页：首批按钮为「开始识别（第 1–10 页）」。
3. 拖拽缩略图可重排，悬停卡片点 `↺` / `↻` 可单页旋转；当前批次内发生改动后按钮变为「重新识别当前 10 页」。
4. 一批完成后按钮变为「继续识别（第 X–Y 页）」，按顺序处理下一批；全部完成后显示「全部识别完成」。
5. 每批结束后按**当前页面顺序**合并为 `--- 第 1 页 ---` 分页文本并自动复制到剪贴板；表格模式合并行、公式模式合并 LaTeX。
6. 切换文本 / 表格 / 公式模式会保留图片或 PDF；单图会立即按新模式重跑识别，PDF 在当前批次已识别时会按新模式重跑该批。

### 关于 3 秒提示

Toast 是独立的透明置顶窗口：文字内容 + 底部 3px 进度条。进度条 `scaleX(0 → 1)` 使用 `3000ms linear` 动画，3.0 秒时完成，随后 120ms 淡出并自动隐藏；再次触发会从头开始，不堆叠。Windows 下 Toast 使用 `WS_EX_NOACTIVATE`，尽量不抢当前窗口焦点；macOS 下使用不可聚焦的置顶浮层。

## 快捷键

| 快捷键（Windows） | 快捷键（macOS） | 作用                                                       |
| ---------------- | --------------- | ---------------------------------------------------------- |
| `Alt+Shift+O`    | `⌥+Shift+O`     | 全局：识别剪贴板图片 → 自动复制 → 弹出提示（可在设置查看） |
| `Ctrl+V`         | `⌘+V`           | 窗口内粘贴剪贴板图片（焦点不在输入框时）                   |
| `Ctrl+O`         | `⌘+O`           | 打开图片 / PDF 文件                                        |
| `Ctrl+Enter`     | `⌘+Enter`       | 开始识别                                                   |
| `Ctrl+1 / 2 / 3` | `⌘+1 / 2 / 3`   | 切换文本 / 公式 / 表格                                     |
| `Ctrl+,`         | `⌘+,`           | 打开设置                                                   |
| `Esc`            | `Esc`           | 关闭设置                                                   |
| —                | `⌘+W`           | 隐藏主窗口到托盘（应用不退出）                             |
| —                | `⌘+Q`           | 退出应用（原生 App 菜单）                                  |

## 设置与配置文件

- 配置文件：`%APPDATA%\com.scanscan.desktop\settings.json`（Windows）/ `~/Library/Application Support/com.scanscan.desktop/settings.json`（macOS），修改设置后创建；
- 日志：配置目录下 `logs/ocr-worker.log`、`logs/formula-worker.log`；
- 主题：深色 / 浅色 / 跟随系统；
- 文本引擎：RapidOCR（默认）/ 本机 OCR（仅 Windows）；
- 表格分隔符：默认 `|`；
- 公式精度（`beams`）：`1`–`6`，默认 `4`；数值越大解码搜索越充分（通常更慢、更稳），修改后对后续请求立即生效，不重启公式模型；
- OCR Python、TexTeller Python、TexTeller 模型目录均可在设置中浏览并即时保存；路径变化会自动重启 worker；
- TexTeller 模型目录留空表示使用 HuggingFace 本地缓存的默认模型；
- TexTeller 未配置时公式状态为「unavailable」，不会让标题栏误报「服务异常」，文本/表格不受影响。

## 无界面 MCP 服务器（可选）

除 GUI 之外，仓库还提供 `sidecar/tools/headless_mcp.py`：一个**不依赖 Tauri/窗口**的 stdio JSON-RPC（MCP）服务器。Claude Desktop、Codex、Cursor 等支持 MCP 的客户端可据此直接调用本机公式/文本/表格/PDF 能力，复用同一套 `ocr_worker.py` / `formula_worker.py`（模型常驻，全程离线，不上传图片）。

启动方式（由 MCP 客户端自动拉起，无需手动运行）：

```powershell
# Windows
sidecar\.venv\Scripts\python.exe sidecar\tools\headless_mcp.py
```

```bash
# macOS
sidecar/.venv/bin/python3 sidecar/tools/headless_mcp.py
```

MCP 客户端配置示例（`claude_desktop_config.json` 或项目内 `.mcp.json`）：

```json
{
  "mcpServers": {
    "scanscan": {
      "command": "D:\\Code\\Project\\Parttime_Project\\ScanScan\\sidecar\\.venv\\Scripts\\python.exe",
      "args": ["D:\\Code\\Project\\Parttime_Project\\ScanScan\\sidecar\\tools\\headless_mcp.py"]
    }
  }
}
```

macOS 把 `command` 换成 `.../sidecar/.venv/bin/python3`。Windows 路径在 JSON 中必须写成双反斜杠。

| 工具 | 作用 | 关键参数 |
| --- | --- | --- |
| `ocr_formula` | 公式图片 → LaTeX | `image`（绝对路径或 base64/data URL）、`beams`（1–6，缺省用 MCP 会话默认值）、`retry_beams`（结果为空/无效时的一次回退） |
| `ocr_text_table` | 文本 + 表格识别 | `image` |
| `render_pdf_pages` | PDF 页 → PNG 文件 | `pdf_path`、`dpi`（默认 200）、`pages`（如 `"1-3,5"`，单次最多 50 页） |
| `set_formula_beams` | 修改 **MCP 会话**默认 `beams` | `beams`（1–6） |
| `get_config` | 查看会话配置与 worker 状态 | — |

- **双轨 `beams`**：GUI 默认值固定为 `4`（`settings.json` 中的 `formulaBeams`，可在设置界面调整）；MCP 侧可通过 `set_formula_beams` 或单次调用的 `beams` 参数覆盖，**不会修改用户的 GUI 设置**。
- 公式工具首次调用需加载 TexTeller 模型（约 7–10 s，之后常驻）；`SCANSCAN_MCP_LOG` 指定 worker 日志文件，`SCANSCAN_MCP_DEBUG=1` 输出调度细节。
- 冒烟测试：`sidecar\.venv\Scripts\python.exe sidecar\tools\test_headless_mcp.py`，末行应为 `SMOKE RESULT: PASS`。

## 实测性能

测试环境（Windows）：Ryzen 7 5800X / RTX 3070 8 GB / Windows 11 / WebView2 158。

| 项目                    | 结果                                                   |
| ----------------------- | ------------------------------------------------------ |
| 应用冷启动到窗口可见    | < 2 s（模型后台加载）                                  |
| RapidOCR 首张           | 约 0.6–3.1 s（冷启动/调度有关）                        |
| RapidOCR 预热后         | **≈ 0.65–0.8 s**（1000×380 中文单据）                  |
| 表格识别                | **≈ 0.45–0.65 s**（4×5 合成表格，单元格全对）          |
| 公式识别                | **≈ 2.0 s**（单张，RTX 3070）；模型加载 7–10 s，仅一次 |
| 文本识别（Windows OCR） | ≈ 0.1 s，但准确率低于 RapidOCR                         |

macOS（Apple Silicon，CPU / ONNX Runtime）实测：

| 项目            | 结果                                              |
| --------------- | ------------------------------------------------- |
| RapidOCR 预热后 | **≈ 0.58 s**（1000×380 中文单据，5 行全部正确）   |
| 表格识别        | **≈ 0.46 s**（4×5 合成表格，单元格全对）          |
| worker 初始化   | ≈ 0.19 s（模型常驻，二次请求无加载开销）          |
| 公式识别        | **≈ 5.3–6.7 s**（MPS，beams=4）；模型加载 ≈ 7.6–9.2 s，仅一次 |

## 已知限制

- **没有区域截图功能**：当前依赖截图工具/系统截图进入剪贴板，或拖入文件；
- **PDF 仅支持逐页 OCR**：不做版面分析，公式/表格页按所选模式识别；单批固定 10 页；
- **macOS 区域截屏需要系统「屏幕录制」权限**：首次触发会弹窗申请，拒绝后需到「系统设置 → 隐私与安全性 → 屏幕录制」手动开启；
- **未生成安装包**：Windows 侧 `bundle.active=false`，仅提供 exe；macOS 侧生成 `.app`（未公证）；PyInstaller/portable sidecar 打包是后续工作；
- **sidecar 代码与模型已打包，但 Python 运行时仍是外部依赖**：macOS 的 `.app` 自带 `Contents/Resources/sidecar/`（脚本 + `slanet-plus.onnx`），但 OCR 解释器来自 `~/.scanscan/sidecar-venv`（或 `SCANSCAN_OCR_PYTHON`），TexTeller 与 HF 缓存也仍在外部；换机需重新准备这两处运行时；
- **macOS 公式识别依赖本机 TexTeller 部署**：未部署时公式页会提示未配置，文本/表格不受影响；
- **Windows 本机 OCR** 依赖系统 zh-CN 语言包；缺失时自动回退 RapidOCR；macOS 无此引擎；
- **复杂表格**（严重合并单元格、手写表格）识别可能错位，UI 提供可编辑单元格兜底；
- **macOS 全屏 Space**：Toast 不会浮在全屏应用之上（NSPanel 才能做到），普通桌面不受影响；
- 首次安装 sidecar 依赖需要联网；安装完成后识别全程离线。

## 故障排查

1. **提示 worker 启动失败**：查看配置目录下 `logs/ocr-worker.log`。解释器查找顺序（macOS）：`SCANSCAN_OCR_PYTHON` → `<root>/sidecar/.venv/bin/python3` → `~/.scanscan/sidecar-venv/bin/python3`；Windows 仍为 `sidecar\.venv\Scripts\python.exe`。缺失时可在设置中手动指定，或复制一份：`cp -a sidecar/.venv ~/.scanscan/sidecar-venv`。注意：**已保存过设置的用户**，`settings.json` 里可能留存旧的绝对路径，仓库改名后需要清空该文件或在设置中重新选择解释器（也可用 `SCANSCAN_OCR_PYTHON` 覆盖）。
2. **公式一直加载/失败**：查看配置目录下 `logs/formula-worker.log`。先确认 TexTeller Python 路径存在（`.../.venv/bin/python3`），再确认模型：留空表示用 HuggingFace 缓存，自定义目录必须含 `config.json`。可用命令行单独冒烟：`printf '{"id":1,"op":"formula","image":"<图片>"}\n' | <TexTellerPython> -u sidecar/formula_worker.py`。
3. **全局热键无反应**：检查是否被其他软件占用；设置 → 诊断中重启 Worker；确保托盘中的 ScanScan 仍在运行。
3.1 **macOS 托盘截屏无反应**：确认已授予「屏幕录制」权限；取消框选（Esc）时应用只提示「截图已取消」，不会中断识别；
4. **导出 Excel 打不开**：确认选择的是 `.xlsx` 后缀；文件由 `rust_xlsxwriter` 生成，Excel/WPS/LibreOffice 均可打开。
5. **构建时报找不到 link.exe**：请在 MSVC x64 开发者终端运行，或先执行 `vcvars64.bat`（仅 Windows）。
6. **macOS 提示应用已损坏 / 无法打开**：本地 ad-hoc 签名构建请执行 `xattr -dr com.apple.quarantine /Applications/ScanScan.app`；分发需 Developer ID 签名与公证。
7. **macOS 移动/重命名仓库后无法识别**：`.app` 已自带 sidecar 脚本与模型，正常无需仓库；若仍失败，多为解释器/TexTeller 路径失效——按上面第 1、2 条检查 `~/.scanscan/sidecar-venv` 与 TexTeller 位置，或用 `SCANSCAN_HOME` 指向含 `sidecar/ocr_worker.py` 的目录。
8. **macOS 公式很慢或报 MPS 错误**：默认已自动选 MPS（比 CPU 快约 1.6×）。若遇 MPS 算子不支持，启动前设置 `SCANSCAN_TEXTELLER_DEVICE=cpu` 改用 CPU；`beams` 默认 4，可在「设置 → 通用 → 公式精度」中调整（1 最快但准确率下降，macOS 建议保持 4）。

## 项目文档与协作

- 设计规格：[`docs/DESIGN.md`](docs/DESIGN.md)
- OCR 选型调研：[`docs/research/OCR_RESEARCH.md`](docs/research/OCR_RESEARCH.md)
- 独立架构/代码复审：[`docs/reviews/ARCH_REVIEW.md`](docs/reviews/ARCH_REVIEW.md)
- Agent 指南：[`AGENTS.md`](AGENTS.md)（English）
- 文件清单与验证快照：[`File_Scan.md`](File_Scan.md)
- 本次跨平台迁移交接：[`docs/handoff/HANDOFF_SUMMARY.md`](docs/handoff/HANDOFF_SUMMARY.md) · [`CHANGED_FILES.md`](docs/handoff/CHANGED_FILES.md) · [`Next_Step.md`](docs/handoff/Next_Step.md)

**提交约定（强制）**：每次更新后都必须使用简体中文撰写提交信息并提交 Git。

按项目全局 Agent 协议，跨代理协作统一走 `.ai_handoff/`（已 gitignore），登记表为 `.ai_handoff/INDEX.md`。

## 第三方组件与许可

- [Tauri](https://tauri.app/)（Apache-2.0 / MIT）
- [RapidOCR](https://github.com/RapidAI/RapidOCR)（Apache-2.0）
- [RapidTable](https://github.com/RapidAI/RapidTable)（Apache-2.0）
- [TexTeller](https://github.com/OleehyO/TexTeller)（Apache-2.0）
- [KaTeX](https://katex.org/)（MIT）
- [rust_xlsxwriter](https://github.com/jmcnamara/rust_xlsxwriter)（MIT / Apache-2.0）

本仓库自身代码用于个人/学习用途；第三方模型与权重请遵循各自许可证。
