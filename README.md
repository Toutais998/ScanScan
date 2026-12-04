# ScanScan · 本地离线识别工作台

> Windows 11 · Tauri 2 / Rust · React 19 · 文本 / 公式 / 表格三合一
>
> 文件在：D:\Code\Project\Parttime_Project\ScanScan\src-tauri\target\release\scanscan.exe

ScanScan 是一个完全本地运行的桌面识别工具。截图、粘贴或拖入**图片/PDF**，即可完成**中文文本识别**、**公式转 LaTeX** 和**表格转 TXT / Excel**。识别完成后默认自动写入 Windows 剪贴板，并在屏幕右下角弹出 **3 秒**进度提示。

![文本识别结果](screenshots/ui-text-result.png)

## 目录

- [功能](#功能)
- [截图](#截图)
- [技术架构](#技术架构)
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

- 支持 **粘贴剪贴板图片**、**拖放图片/PDF**、**打开本地图片/PDF** 三种输入方式；PDF 会按页渲染，可切换页码后识别当前页；
- 默认使用 **RapidOCR 3.10（PP-OCRv6 small，ONNX Runtime，CPU）**，对中文混排、标点、数字的准确率明显优于系统 OCR；
- 可在设置中切换到 **Windows 本机 OCR** 快路径（约 0.1 秒，但中文准确率较低）；任一引擎失败/空结果会自动回退到另一引擎；
- 识别完成后默认自动复制到 Windows 剪贴板，并弹出 **3 秒**提示窗；进度条从左到右匀速填满，恰好 3 秒后自动消失；
- 结果可在文本框内直接编辑、复制。

### 2. 公式识别

- 调用本机已部署的 **TexTeller**（ViT + TrOCR）与本地 `hf_texteller` 模型；
- 图片 → LaTeX；支持 GPU（CUDA）优先、CPU 回退；
- LaTeX 源码可编辑，右侧用 KaTeX 实时渲染预览，可一键复制；
- 公式 worker 常驻进程，模型只加载一次，后续识别约 2 秒/张（RTX 3070）。

### 3. 表格识别

- 使用 **RapidTable 3.0.2（SLANet_plus，ONNX）** 识别裁剪后的表格图片；
- 识别结果以可编辑网格展示，可直接修改单元格；
- 支持按设置的分隔符（默认 `|`）导出 **TXT**，或直接导出 **XLSX**（带表头样式、边框、列宽、冻结首行）；
- 内置表格模型，离线可用。

### 4. 桌面集成

- 全局热键 **`Alt+Shift+O`**：不打开主窗口，直接识别剪贴板图片 → 自动复制 → 弹出 3 秒提示；
- 托盘菜单：打开主窗口、识别剪贴板图片、退出；关闭主窗口默认最小化到托盘；
- 无边框主窗口、深色/浅色/跟随系统主题、可拖拽、可调整大小；
- 所有识别均为本地推理，不上传图片/PDF，不需要登录。
- **PDF 拖入**：拖入或选择 PDF 后自动渲染第 1 页；原图卡片右上角可切换上一页/下一页，识别始终针对当前页。PDF 渲染使用 sidecar 内置的 PyMuPDF（200 DPI），加密 PDF 会给出提示。

## 截图

| 文本识别                                | 公式识别                                   |
| --------------------------------------- | ------------------------------------------ |
| ![文本](screenshots/ui-text-result.png) | ![公式](screenshots/ui-formula-result.png) |

| 表格识别                                 | 设置与诊断                           |
| ---------------------------------------- | ------------------------------------ |
| ![表格](screenshots/ui-table-result.png) | ![设置](screenshots/ui-settings.png) |

| PDF 分页（第 2 页） | PDF 表格页 |
| --- | --- |
| ![PDF 分页](screenshots/ui-pdf-page2.png) | ![PDF 表格](screenshots/ui-pdf-table.png) |

![3 秒复制提示](screenshots/ui-toast.png)

## 技术架构

```text
┌──────────────────── ScanScan.exe (Tauri 2 / Rust) ────────────────────┐
│  React 19 WebView  ◄──── invoke / events ────►  Rust core            │
│  主窗口 · 3 秒 Toast      ├─ 图片内存缓存 / 剪贴板（arboard）          │
│                           ├─ Windows.Media.Ocr（可选快路径）          │
│                           ├─ 托盘 / 全局热键 / 窗口 / 设置             │
│                           ├─ TXT / XLSX 导出（rust_xlsxwriter / rfd）  │
│                           └─ Python worker 管理器（JSONL over stdio）  │
└───────────────┬───────────────────────────────────────────────────────┘
                │
    ┌───────────┴────────────┐
    │ ocr_worker.py          │         ┌──────────────────────────────┐
    │ sidecar/.venv（Py3.13）│         │ formula_worker.py            │
    │ RapidOCR + RapidTable  │         │ TexTeller .venv（Py3.13）    │
    │ ONNX Runtime（CPU）     │         │ torch cu126 + RTX 3070       │
    └────────────────────────┘         └──────────────────────────────┘
```

- 前后端通过 Tauri `invoke` 命令通信；图片只在前端与 Rust 之间传一次预览，识别时由 Rust 写入 ASCII 临时文件交给 Python，避免大图反复 base64。
- Python worker 长驻、模型只加载一次；请求带自增 `id`，Rust 串行等待对应响应；进程崩溃后下次请求自动重启。
- OCR/表格 worker 与公式 worker 分离：一个负责 ONNX CPU，一个负责 CUDA，互不阻塞。
- PDF 由 OCR worker 内的 PyMuPDF 在本地按页渲染成 PNG（默认 200 DPI），再走与图片相同的文本/表格/公式识别链路；Rust 只维护 PDF 路径、总页数和文档 ID，页面按需加载。

## OCR 选型（2026-12 实测）

| 方案                               | 运行方式                            | 本机实测                                     | 结论                     |
| ---------------------------------- | ----------------------------------- | -------------------------------------------- | ------------------------ |
| **RapidOCR 3.10 / PP-OCRv6 small** | Python + ONNX Runtime，模型随 wheel | 1000×380 中文单据 ≈ **0.65–0.8 s**，识别全对 | **默认文本引擎**         |
| Windows.Media.Ocr                  | Rust `windows` crate，系统语言包    | ≈ 0.10 s，但中文有错字、标点被改写           | 可选快路径               |
| RapidTable 3.0.2 / SLANet_plus     | Python + ONNX Runtime               | 4×5 表格 ≈ **0.45–0.65 s**，单元格全对       | 表格默认                 |
| **TexTeller**                      | PyTorch CUDA，本地 1.1 GB 模型      | 首次加载 ≈ 7–10 s，单张公式 ≈ **2.0 s**      | 公式默认（复用已有部署） |
| PaddleOCR                          | PaddlePaddle 运行时                 | 未集成；安装大、首启下载多                   | 不纳入 v1                |
| Tesseract / EasyOCR / Surya        | 独立引擎                            | 中文复杂版面弱或体积过大                     | 不纳入 v1                |

更完整的候选对比、体积与许可说明见 [`docs/research/OCR_RESEARCH.md`](docs/research/OCR_RESEARCH.md)。

## 快速开始

### 环境要求

| 组件          | 版本 / 说明                                                                   |
| ------------- | ----------------------------------------------------------------------------- |
| Windows       | Windows 10/11 x64，建议 Windows 11                                            |
| WebView2      | 已随 Edge 安装（本机 158.x）                                                  |
| Node.js       | 24.x（仅构建前端需要）                                                        |
| Rust          | 1.98+，`x86_64-pc-windows-msvc`                                               |
| Visual Studio | VS 2022 C++ 生成工具（MSVC 14.52）；本机位于 `D:\Code\VisualStudio_Community` |
| Python        | 3.13（sidecar 使用；不要用系统 3.14 建 sidecar）                              |
| TexTeller     | 已部署在 `D:\Code\Project\Python\TexTeller`，含 `.venv` 与 `hf_texteller`     |

### 1. 安装前端依赖

```powershell
npm install
```

### 2. 准备 OCR/表格 sidecar

在仓库根目录运行：

```powershell
pwsh -ExecutionPolicy Bypass -File .\sidecar\setup_sidecar.ps1
```

脚本会：创建 `sidecar\.venv`（Python 3.13）→ 安装 `rapidocr==3.10.0`、`rapid-table==3.0.2`、`tqdm`、`pymupdf` → 预下载并复制 `slanet-plus.onnx` 到 `sidecar\models\` → 预热 OCR 模型并验证 PDF 支持。首次执行需要联网下载 Python 包。

### 3. 配置 TexTeller（公式功能）

默认会自动按相对路径寻找 `..\..\Python\TexTeller`，找不到则使用 `D:\Code\Project\Python\TexTeller`。如果目录不同，打开 ScanScan → 设置 → 路径，填写：

- `TexTeller Python`：`...\TexTeller\.venv\Scripts\python.exe`
- `TexTeller 模型目录`：`...\TexTeller\hf_texteller`

worker 会设置 `HF_HUB_OFFLINE=1` / `TRANSFORMERS_OFFLINE=1`，不会联网下载。

### 4. 构建

在 **x64 Native Tools Command Prompt for VS 2022**（或先执行 `vcvars64.bat` 的终端）中：

```powershell
npm run tauri build
```

如果当前 PowerShell 没有 MSVC 环境，可以：

```powershell
$bat = "D:\Code\VisualStudio_Community\VC\Auxiliary\Build\vcvars64.bat"
cmd /c "call `"$bat`" >nul 2>&1 && npm run tauri build"
```

产物：`src-tauri\target\release\scanscan.exe`。当前 `bundle.active=false`，只生成可执行文件；NSIS 安装包配置已按简体中文预置，但尚未启用。

### 5. Windows 本地化部署（推荐）

本机使用无需安装器，直接使用 Windows 本地化脚本即可：

```powershell
# 1) 自动找到 MSVC、构建 release
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Build-ScanScan.ps1

# 2) 创建中文开始菜单快捷方式；默认原样保留桌面快捷方式
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Install-ScanScan.ps1

# 3) 校验快捷方式、WebView2、sidecar、模型以及 Mac/跨平台内容未被删除
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Test-ScanScan.ps1 -CheckSingleInstance
```

本地化说明：

- 现有的 `C:\Users\Administrator\Desktop\scanscan.lnk` 会被**原样保留**；脚本只在快捷方式缺失时创建，只有显式传入 `-RepairDesktopShortcut` 才会重建它。
- 生成中文开始菜单快捷方式 `ScanScan 本地识别.lnk`，不覆盖/删除其他快捷方式。
- 已启用**单实例启动**：再次双击 exe/快捷方式只会聚焦已有窗口，不会再启动第二套托盘和 Python worker。
- Windows 应用元数据（发布者、版权、简短/详细描述）和 NSIS 简体中文语言配置已写入 `tauri.conf.json`；当前仍只产出 exe，安装包留待后续启用。
- **跨平台内容保留**：未删除任何 macOS/Linux 文件或配置，`package-lock.json` 中的 `darwin` 可选依赖保持原样；本仓库运行时仍以 Windows 为目标。

开发调试：

```powershell
npm run tauri dev
```

> 注意：`cargo build` 直接编译前需要 MSVC 环境；这是 Windows Rust 的常见前置条件。

## 使用方式

1. 打开 ScanScan；左侧选择「文本 / 公式 / 表格」。
2. 点击「粘贴」读取剪贴板图片，或拖放/打开图片、PDF；PDF 在原图卡片右上角切换页码；
3. 点击「识别」，或按 `Ctrl+Enter`；
4. 文本模式：自动复制 + 3 秒右下角提示；结果可编辑后再次复制；
5. 公式模式：检查 LaTeX 与预览后复制；
6. 表格模式：修正单元格 → 设置分隔符 → 导出 TXT 或 XLSX；
7. 任何时候按 `Alt+Shift+O`，都会直接识别当前剪贴板图片（无需主窗口）。

### 关于 3 秒提示

Toast 是独立的透明置顶窗口：文字内容 + 底部 3px 进度条。进度条 `scaleX(0 → 1)` 使用 `3000ms linear` 动画，3.0 秒时完成，随后 120ms 淡出并自动隐藏；再次触发会从头开始，不堆叠。Toast 使用 `WS_EX_NOACTIVATE`，尽量不抢当前窗口焦点。

## 快捷键

| 快捷键           | 作用                                                       |
| ---------------- | ---------------------------------------------------------- |
| `Alt+Shift+O`    | 全局：识别剪贴板图片 → 自动复制 → 弹出提示（可在设置查看） |
| `Ctrl+V`         | 窗口内粘贴剪贴板图片（焦点不在输入框时）                   |
| `Ctrl+O`         | 打开图片文件                                               |
| `Ctrl+Enter`     | 开始识别                                                   |
| `Ctrl+1 / 2 / 3` | 切换文本 / 公式 / 表格                                     |
| `Ctrl+,`         | 打开设置                                                   |
| `PageUp/PageDown` | 加载 PDF 后切换上一页/下一页                               |
| `Esc`            | 关闭设置                                                   |

## 设置与配置文件

- 配置文件：`%APPDATA%\com.scanscan.desktop\settings.json`（修改设置后创建）；
- 日志：`%APPDATA%\com.scanscan.desktop\logs\ocr-worker.log`、`formula-worker.log`；
- 主题：深色 / 浅色 / 跟随系统；
- 文本引擎：RapidOCR（默认）/ 本机 OCR；
- 表格分隔符：默认 `|`；
- OCR Python、TexTeller Python、TexTeller 模型目录均可在设置中浏览并即时保存；路径变化会自动重启 worker。

## 实测性能

测试环境：Ryzen 7 5800X / RTX 3070 8 GB / Windows 11 / WebView2 158。

| 项目                    | 结果                                                   |
| ----------------------- | ------------------------------------------------------ |
| 应用冷启动到窗口可见    | < 2 s（模型后台加载）                                  |
| RapidOCR 首张           | 约 0.6–3.1 s（冷启动/调度有关）                        |
| RapidOCR 预热后         | **≈ 0.65–0.8 s**（1000×380 中文单据）                  |
| 表格识别                | **≈ 0.45–0.65 s**（4×5 合成表格，单元格全对）          |
| 公式识别                | **≈ 2.0 s**（单张，RTX 3070）；模型加载 7–10 s，仅一次 |
| 文本识别（Windows OCR） | ≈ 0.1 s，但准确率低于 RapidOCR                         |

## 已知限制

- **没有区域截图功能**：当前依赖截图工具/系统截图进入剪贴板，或拖入文件；
- **没有批量队列**：PDF 当前按页识别，不能一次性识别全部页；v1 聚焦单图/单页三模式；
- **加密 PDF**：暂不支持密码保护的 PDF；
- **未生成安装包**：`bundle.active=false`，仅提供 exe（NSIS 中文配置已预置）；PyInstaller/portable sidecar 打包是后续工作；
- **TexTeller 与 sidecar 未打进 exe**：当前依赖本机 Python 环境；换机部署需按上文准备 sidecar 与 TexTeller；
- **Windows 本机 OCR** 依赖系统 zh-CN 语言包；缺失时自动回退 RapidOCR；
- **复杂表格**（严重合并单元格、手写表格）识别可能错位，UI 提供可编辑单元格兜底；
- 首次 `setup_sidecar.ps1` 需要联网安装 Python 包（含 PyMuPDF）；安装完成后识别全程离线。

## 故障排查

1. **提示 worker 启动失败**：查看 `%APPDATA%\com.scanscan.desktop\logs\ocr-worker.log`；确认 `sidecar\.venv\Scripts\python.exe` 存在，并在设置中重新选择路径。
2. **公式一直加载/失败**：确认 TexTeller `.venv\Scripts\python.exe` 与 `hf_texteller` 路径；查看 `formula-worker.log`；在 TexTeller 目录运行 `debug_infer.py` 冒烟测试。
3. **全局热键无反应**：检查是否被其他软件占用；设置 → 诊断中重启 Worker；确保托盘中的 ScanScan 仍在运行。
4. **导出 Excel 打不开**：确认选择的是 `.xlsx` 后缀；文件由 `rust_xlsxwriter` 生成，Excel/WPS/LibreOffice 均可打开。
5. **构建时报找不到 link.exe**：请在 MSVC x64 开发者终端运行，或先执行 `vcvars64.bat`。

## 项目文档与协作

- 设计规格：[`docs/DESIGN.md`](docs/DESIGN.md)
- OCR 选型调研：[`docs/research/OCR_RESEARCH.md`](docs/research/OCR_RESEARCH.md)
- 独立架构/代码复审：[`docs/reviews/ARCH_REVIEW.md`](docs/reviews/ARCH_REVIEW.md)
- Agent 指南：[`AGENTS.md`](AGENTS.md)（English）
- 文件清单与验证快照：[`File_Scan.md`](File_Scan.md)

按项目全局 Agent 协议，UI 设计由 Claude Code 产出并在实现后复审；架构评审原计划由 Codex（gpt-6.2-sol）执行，但本机 Codex 供应商返回 HTTP 403 / Cloudflare 拦截，已改由独立 DSH 审查代理完成替代审查，详见 `.ai_handoff/INDEX.md`。

## 第三方组件与许可

- [Tauri](https://tauri.app/)（Apache-2.0 / MIT）
- [RapidOCR](https://github.com/RapidAI/RapidOCR)（Apache-2.0）
- [RapidTable](https://github.com/RapidAI/RapidTable)（Apache-2.0）
- [TexTeller](https://github.com/OleehyO/TexTeller)（Apache-2.0）
- [KaTeX](https://katex.org/)（MIT）
- [rust_xlsxwriter](https://github.com/jmcnamara/rust_xlsxwriter)（MIT / Apache-2.0）

本仓库自身代码用于个人/学习用途；第三方模型与权重请遵循各自许可证。
