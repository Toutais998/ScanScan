# ScanScan · 本地离线识别工作台

> Windows 11 / macOS · Tauri 2 / Rust · React 19 · 文本 / 公式 / 表格 / PDF

ScanScan 是一款完全本地运行的桌面识别工具：粘贴、拖入或打开图片/PDF，即可完成中文文本识别、公式转 LaTeX、表格转 TXT/XLSX，以及 PDF 多页批量识别。识别结果默认自动写入系统剪贴板，并弹出 3 秒进度提示；全程离线，不上传图片、不需要登录。

## 功能概览

- **文本识别**：RapidOCR（默认）或 Windows 本机 OCR（可选，macOS 自动回退 RapidOCR）；失败/空结果自动回退另一引擎。
- **公式识别**：复用本机 TexTeller 部署，输出 LaTeX 与 KaTeX 实时预览；设备自动选择 CUDA → Apple MPS → CPU；`beams` 默认 4，可在设置中调整 1–6。
- **表格识别**：RapidTable（内置 `slanet-plus.onnx`），可编辑网格，导出 TXT（默认分隔符 `|`）或 XLSX。
- **PDF 批量识别**：pdfjs 本地渲染缩略图，支持拖拽重排与单页旋转，按 10 页/批顺序识别并合并为 `--- 第 X 页 ---` 文本。
- **桌面集成**：全局热键 `Alt+Shift+O`（macOS `⌥+Shift+O`）、托盘菜单、单实例运行、关闭到托盘；macOS 使用原生标题栏红绿灯并支持托盘框选截屏。
- **无界面 MCP 服务器**：`sidecar/tools/headless_mcp.py` 提供离线 stdio JSON-RPC 能力，可脱离 Tauri 独立运行。

## 快速开始

### 环境要求

| 组件 | 说明 |
| --- | --- |
| Node.js | 20+（已验证 26.x），npm |
| Rust | 1.98+（`rustup` 安装，macOS 目标 `aarch64-apple-darwin`） |
| Python | 3.13（推荐 `uv python install 3.13`；sidecar 必须使用 3.13） |
| Xcode CLT | macOS 构建需要 `xcode-select --install` |
| MSVC | Windows 构建需要 VS 2022 C++ 生成工具与 `vcvars64.bat` |
| TexTeller | 公式功能可选外部依赖；未部署时文本/表格/PDF 正常工作 |

### 1. 安装前端与 sidecar 依赖

```bash
npm ci
uv venv --python 3.13 sidecar/.venv
uv pip install --python sidecar/.venv/bin/python3 -r sidecar/requirements.txt
```

Windows 也可直接运行：

```powershell
pwsh -ExecutionPolicy Bypass -File .\sidecar\setup_sidecar.ps1
```

sidecar 依赖包含 `rapidocr==3.10.0`、`rapid-table==3.0.2`、`tqdm==4.70.1`、`pymupdf==2.2`（MCP 渲染 PDF 用）；内置模型 `sidecar/models/slanet-plus.onnx` 随仓库提供。首次安装需要联网，之后识别全程离线。

### 2. macOS 构建并部署到 `/Applications`

```bash
# 产物构建在仓库外，避免 target/ 与 bundle/ 污染仓库
CARGO_TARGET_DIR=/tmp/scanscan-target \
  npm run tauri build -- --config src-tauri/tauri.macos.conf.json

# 准备应用外部 Python 运行时（应用包内只带 sidecar 代码与模型）
mkdir -p ~/.scanscan
rm -rf ~/.scanscan/sidecar-venv
cp -a sidecar/.venv ~/.scanscan/sidecar-venv

# 替换安装、去隔离属性、ad-hoc 签名并启动
pkill -x ScanScan 2>/dev/null || true
rm -rf /Applications/ScanScan.app
ditto "/tmp/scanscan-target/release/bundle/macos/ScanScan.app" /Applications/ScanScan.app
xattr -cr /Applications/ScanScan.app
codesign --force --deep --sign - /Applications/ScanScan.app
open -a /Applications/ScanScan.app
```

产物为 `/tmp/scanscan-target/release/bundle/macos/ScanScan.app`（约 15 MB，arm64）。应用包内含 `Contents/Resources/sidecar/`（`ocr_worker.py`、`formula_worker.py`、`requirements.txt`、`models/slanet-plus.onnx`）；Python 运行时与 TexTeller 保持外部依赖。安装完成后可删除仓库内可重建缓存，保持最小工作区：

```bash
rm -rf node_modules dist sidecar/.venv
```

本地 ad-hoc 签名仅用于本机；对外分发需要 Developer ID 签名与公证。

### 3. Windows 构建

在 x64 Native Tools 命令提示符（或先执行 `vcvars64.bat`）中：

```powershell
npm run tauri build
```

或使用本地化脚本：

```powershell
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Build-ScanScan.ps1
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Install-ScanScan.ps1
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Test-ScanScan.ps1
```

产物：`src-tauri\target\release\scanscan.exe`。基础配置 `bundle.active=false`，不生成 MSI/NSIS 安装包；macOS 专用配置位于 `src-tauri/tauri.macos.conf.json`，不要修改基础 `tauri.conf.json` 来适配 macOS。

### 4. 配置 TexTeller（公式功能，可选）

应用按以下顺序探测 TexTeller 根目录（取第一个存在 `.venv` 的候选）：`<root>/../Python/TexTeller`、`<root>/../../Python/TexTeller`、`$HOME/Desktop/Code/Python/TexTeller`、`$HOME/Code/Python/TexTeller`、`$HOME/Projects/Python/TexTeller`、`$HOME/TexTeller`，最后回退平台默认路径。也可在「设置 → 路径」手动指定：

- `TexTeller Python`：`.../TexTeller/.venv/bin/python3`（Windows 为 `Scripts\python.exe`）
- `TexTeller 模型目录`：可留空，表示使用离线 HuggingFace 缓存中的 `OleehyO/TexTeller`；Windows 若存在 `hf_texteller/` 会自动填入。

公式 worker 强制 `HF_HUB_OFFLINE=1` / `TRANSFORMERS_OFFLINE=1`，不会联网下载。

### 5. 无界面 MCP 服务器（可选）

`sidecar/tools/headless_mcp.py` 不依赖 Tauri 窗口，可直接由支持 MCP 的客户端拉起（注意：`.app` 不打包 `sidecar/tools/`，请从仓库运行）：

```bash
# macOS
sidecar/.venv/bin/python3 sidecar/tools/headless_mcp.py
```

```powershell
# Windows
sidecar\.venv\Scripts\python.exe sidecar\tools\headless_mcp.py
```

提供 `ocr_formula`、`ocr_text_table`、`render_pdf_pages`、`set_formula_beams`、`get_config` 五个工具；MCP 侧默认 `beams` 独立于 GUI 设置，不会写入 `settings.json`。

## 使用方式

1. 打开应用，在左侧选择「文本 / 公式 / 表格」。
2. 粘贴剪贴板图片、拖放/打开图片或 PDF；按 `Ctrl+Enter`（macOS `⌘+Enter`）开始识别。
3. 文本结果自动复制并弹出 3 秒提示；公式可编辑 LaTeX 并预览；表格可编辑单元格后导出 TXT/XLSX。
4. PDF 按当前页面顺序每批 10 页识别，合并为分页文本并复制；批次内旋转/重排后按钮变为「重新识别当前 10 页」。
5. 全局热键 `Alt+Shift+O`（macOS `⌥+Shift+O`）直接识别剪贴板图片；macOS 单击托盘图标可框选截屏并自动识别（需授予「屏幕录制」权限）。

## 配置与日志

- 配置文件：`%APPDATA%\com.scanscan.desktop\settings.json`（Windows）/ `~/Library/Application Support/com.scanscan.desktop/settings.json`（macOS）
- 日志：配置目录下 `logs/ocr-worker.log`、`logs/formula-worker.log`
- 主题、文本引擎、表格分隔符、公式 `beams` 修改后立即生效；修改 OCR/TexTeller 路径会重启 worker。
- macOS OCR 解释器查找顺序：`SCANSCAN_OCR_PYTHON` → `<root>/sidecar/.venv/bin/python3` → `~/.scanscan/sidecar-venv/bin/python3`。

## 已知限制

- 公式功能依赖本机 TexTeller 部署与可用 Python 环境；未配置时标题栏显示「unavailable」，不影响文本/表格/PDF。
- macOS 托盘区域截屏依赖系统「屏幕录制」权限；拒绝授权后需到「系统设置 → 隐私与安全性 → 屏幕录制」手动开启。
- macOS 全屏 Space 下 Toast 不会浮在全屏应用之上。
- 仓库不包含截图证据与构建缓存；如需 UI 截图请运行相应脚本重新生成到已忽略的 `screenshots/`。
- `.app` 为本地 ad-hoc 签名，未公证。

## 文档

- Agent 协作规则与接口契约：[`AGENTS.md`](AGENTS.md)（English）
- 架构、目录树与关键行号索引：[`File_Scan.md`](File_Scan.md)（English）
- 设计与 IPC 契约：[`Docs/DESIGN.md`](Docs/DESIGN.md)
- OCR 选型调研（历史）：[`Docs/research/OCR_RESEARCH.md`](Docs/research/OCR_RESEARCH.md)
- 独立架构复审（历史）：[`Docs/reviews/ARCH_REVIEW.md`](Docs/reviews/ARCH_REVIEW.md)
- 交接汇总：[`Docs/HANDOFF_SUMMARY.md`](Docs/HANDOFF_SUMMARY.md) · [`Docs/CHANGED_FILES.md`](Docs/CHANGED_FILES.md) · [`Docs/Next_Step.md`](Docs/Next_Step.md)

**提交约定（强制）**：每次更新都必须使用简体中文撰写提交信息并提交 Git；跨代理协作统一通过 `.ai_handoff/`（已 gitignore）与 `.ai_handoff/INDEX.md` 登记。

## 第三方组件与许可

Tauri（Apache-2.0 / MIT）、RapidOCR（Apache-2.0）、RapidTable（Apache-2.0）、TexTeller（Apache-2.0）、KaTeX（MIT）、rust_xlsxwriter（MIT / Apache-2.0）。第三方模型与权重请遵循各自许可证。
