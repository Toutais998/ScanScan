# CHANGED_FILES · 本轮改动清单（PDF + 托盘截屏 + macOS 原生体验）

> 基准 `a24c982`。新增 3 个前端文件，修改 10 个文件；`src-tauri/tauri.conf.json`、`native_ocr.rs`、`Cargo.toml` 未改。

## 1. 新增

| 文件 | 说明 |
| --- | --- |
| `src/lib/pdf.ts` | pdfjs 加载、页面渲染 PNG/base64、`--- 第 X 页 ---` 合并 |
| `src/components/PdfWorkspace.tsx` | PDF 缩略图网格（页码、批次高亮、拖拽重排、单页旋转、状态） |
| `src/styles/pdf.css` | PDF 工作区样式（仅使用 tokens 变量） |

## 2. 修改

| 文件 | 改动 |
| --- | --- |
| `package.json` / `package-lock.json` | 新增依赖 `pdfjs-dist@6.5.438` |
| `src/App.tsx` | PDF 批次状态机、逐页识别与合并复制、就地模式切换、`capture:ready/cancelled/failed` 事件、打开文件改走 `pick_file_path` |
| `src/api.ts` | 新增 `pickFile` / `readFileBase64` / `loadImageBase64` / `quitApp` |
| `src/types.ts` | 新增 `PdfSource` / `PdfBatchPhase` |
| `src/components/ResultPane.tsx` | 主按钮支持 `primaryLabel` / `onPrimary` / `primaryDisabled` |
| `src/components/TitleBar.tsx` | macOS 隐藏自定义窗口按钮、`.titlebar--macos`、禁用双击最大化 |
| `src/styles/app.css` | macOS 标题栏左内边距、控件 `user-select:none`、`pane-header` 允许换行避免长按钮溢出 |
| `src-tauri/src/lib.rs` | 托盘「区域截屏识别」菜单项、macOS 左键截屏、`#[cfg(target_os="macos")]` 原生 App/编辑/窗口菜单、注册 3 个新命令 |
| `src-tauri/src/commands.rs` | `read_file_base64` / `load_image_base64` / `pick_file_path` / `capture_region` |
| `src-tauri/tauri.macos.conf.json` | `app.windows` 覆盖（原生红绿灯 + hiddenTitle；toast 不变），保留 `bundle.resources` |

## 3. 文档

| 文件 | 改动 |
| --- | --- |
| `README.md` | 功能新增 PDF/托盘截屏、目录结构、PDF 使用流程、快捷键（⌘W/⌘Q）、已知限制、故障排查 |
| `AGENTS.md` | 运行时不变式（PDF 批次/截屏事件/macOS chrome）、坑位 16/17、UI 规则、完成定义新增 5 项 |
| `File_Scan.md` | 验证快照新增 8 行、文件清单新增 3 个前端文件、变更记录 |
| `docs/DESIGN.md` | 新增 §6.1 PDF 工作区、§6.2 托盘截屏与原生 chrome |
| `docs/handoff/*` | 三份中文交接文档重写 |

## 4. 明确未改动（Windows 契约）

`src-tauri/tauri.conf.json`（`decorations:false` 等原样）、`src-tauri/src/native_ocr.rs`、`src-tauri/Cargo.toml`、所有既有 `#[cfg(windows)]` 分支与 Windows 默认路径。

## 5. 产物

| 产物 | 路径 |
| --- | --- |
| 已安装应用 | `/Applications/ScanScan.app`（14.97 MiB，ad-hoc 签名，arm64，含 `Contents/Resources/sidecar`） |
| 构建产物 | `/tmp/scanscan-target/release/bundle/macos/ScanScan.app` |
| 测试 PDF（临时） | `/tmp/scanscan-test.pdf`（12 页，sips + pypdf 生成，未入库） |
