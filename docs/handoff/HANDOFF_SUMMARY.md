# HANDOFF_SUMMARY · PDF 多页识别 + 托盘截屏 + macOS 原生体验

> 生成时间：2026-12-04（Asia/Shanghai）· 基线 `a24c982`
> 本轮目标：① PDF 多页批量 OCR（重排 / 旋转 / 10 页批次）；② macOS 托盘区域截屏；③ 就地模式切换；④ macOS 原生标题栏与系统级体验

## 1. 结论

| 目标 | 状态 | 证据 |
| --- | --- | --- |
| PDF 打开与缩略图 | ✅ | 12 页测试 PDF：页码 1–12、当前批次高亮、`PDF · 12 页 当前批次 第 1–10 页` |
| 批次 1（1–10 页） | ✅ | 10 页全部「已完成」（470–838 ms/页）；按钮转「继续识别（第 11–12 页）」 |
| 合并与自动复制 | ✅ | `pbpaste` 为 `--- 第 1 页 ---` … `--- 第 10 页 ---` 共 10 段 |
| 批次 2（11–12 页） | ✅ | 两页完成，按钮转「全部识别完成」（禁用） |
| 旋转 → dirty | ✅ | 批次内旋转后页面转 90°、状态回「待识别」、按钮变「重新识别当前 10 页」 |
| 重新识别当前批次 | ✅ | 重跑后按钮回「全部识别完成」，旋转结果参与 OCR |
| 就地模式切换 | ✅ | PDF 保持，切到表格模式自动重跑当前批次并合并行（5 行 × 5 列，1277 ms） |
| macOS 托盘截屏 | ⚠️ 部分验证 | 托盘左键触发 `screencapture -i -c`、菜单项「区域截屏识别」、`capture:ready/cancelled` 事件链已实现；交互式框选无法自动化，未做完整截图→识别实拍 |
| 原生红绿灯 | ✅ | 左上角红黄绿交通灯、右上自定义按钮隐藏、标题栏 76px 左内边距 |
| 原生菜单 | ✅ | 菜单栏「ScanScan / 编辑 / 窗口」，含撤销重做剪切复制粘贴全选 |
| Apple Silicon | ✅ | `file Contents/MacOS/scanscan` → `Mach-O 64-bit executable arm64` |
| `.app` 打包 | ✅ | 14.97 MiB，ad-hoc 签名，`Contents/Resources/sidecar` 保留 |
| Windows 零回归 | ✅ | `tauri.conf.json` / `native_ocr.rs` / `Cargo.toml` 逐字节未改（审计确认） |
| 中文提交 | ✅ | 见 `git log -1` |

## 2. 实现要点

### 2.1 PDF 多页工作区
- 新增 `src/lib/pdf.ts`：pdfjs 6.5 加载/渲染，`OCR_SCALE=2` 输出 PNG base64，`mergePageText()` 生成 `--- 第 X 页 ---` 分页文本。
- 新增 `src/components/PdfWorkspace.tsx` + `src/styles/pdf.css`：缩略图网格、页码徽标、批次高亮、HTML5 拖拽重排、单页 `↺/↻` 旋转（旋转烘焙进缩略图，避免双重旋转）。
- `src/App.tsx`：批次状态机（initial / dirty / batch-done / all-done）、逐页渲染→`load_image_base64`→识别、批次结束合并并复制；`ResultPane` 主按钮改为 props 驱动。
- 逐页串行识别，`ImageStore` 8 张上限不会被突破。

### 2.2 macOS 托盘与原生体验
- `lib.rs`：托盘右键菜单首项「区域截屏识别」；macOS 左键单击触发截屏（tray-icon 0.27 在 macOS 永不发送 `DoubleClick`，故采用单击回退，Windows 左键仍为显示窗口）；`#[cfg(target_os="macos")]` 注册原生 App/编辑/窗口菜单。
- `commands.rs`：`capture_region` 后台执行 `/usr/sbin/screencapture -i -c`，读剪贴板图像 → 显示并聚焦主窗 → `capture:ready`；Esc 取消 → `capture:cancelled`；另新增 `read_file_base64` / `load_image_base64` / `pick_file_path`。
- `tauri.macos.conf.json`：主窗口 `decorations:true` + `titleBarStyle:"Overlay"` + `hiddenTitle:true`，toast 配置不变；`bundle.resources` map 保留。
- `TitleBar.tsx`：`IS_MAC` 隐藏自定义窗口按钮并加 `.titlebar--macos`（左内边距 76px），`data-tauri-drag-region` 保留。

## 3. 验证节选

```text
# 批次 1（12 页测试件，pages 1–10）
已完成 838 / 635 / 536 / 536 / 620 / 500 / 470 / 540 / 464 / 505 ms
按钮 → 继续识别（第 11–12 页）
pbpaste → --- 第 1 页 --- ... --- 第 10 页 ---（10 段）

# 批次 2 + 旋转 + 重识别 + 模式切换
11/12 完成 → 全部识别完成；批次内旋转 → 重新识别当前 10 页；表格模式重跑 → 5 行 × 5 列 / 1277 ms

# 平台
file Contents/MacOS/scanscan → Mach-O 64-bit executable arm64
codesign --verify --deep --strict → OK；Resources: icon.icns, sidecar
```

## 3.1 只读回归审计（T306）

| 检查 | 结果 | 说明 |
| --- | --- | --- |
| A1 基线字节一致 | PASS | `tauri.conf.json` / `native_ocr.rs` / `Cargo.toml` 与 `a24c982` 逐字节一致 |
| A2 Windows 分支 | PASS | `workers.rs` / `toast.rs` / `settings.rs` 未改；`commands.rs`、`lib.rs` 的 Windows 分支保持原样 |
| A3 macOS 叠加配置 | PASS | 仅 main 启用原生装饰与 Overlay，toast 与资源映射不变 |
| A4 PDF 流程 | 修复后通过 | 缺陷①「继续识别需两次点击」已改为一次点击即推进并开跑；合并包含所有已完成页属规范要求 |
| A5 托盘截屏 | 修复后通过 | 缺陷②「截图工具启动失败被误报为取消」已拆分 `capture:failed` |
| A6 模式切换 | 修复后通过 | 缺陷③「忙碌时切换模式丢失重跑」已改为排队（`pendingMode` 对所有来源生效），并放宽 PDF 重跑条件 |
| A7 macOS 菜单门控 | PASS | 定义与注册均在 `#[cfg(target_os = "macos")]` 下 |
| A8 包完整性 | PASS | `Contents/Resources/sidecar` 存在，签名通过，arm64 |
| A9 根目录白名单 + 链接 | PASS | 仅三份根文档；9 个 Markdown / 16 条相对链接全部可解析 |
| A10 卫生 | PASS | 无构建产物入库、无凭据、文档已覆盖新功能 |

> 修复后已重新 `npm run build` + `cargo check`（均通过）并重建安装 `.app`；「一次点击继续识别」的运行时复验受系统授权弹窗干扰未取得干净截图，代码路径已按审计建议修改。

## 4. 已知限制

1. **托盘截屏未做完整实拍验证**：macOS 交互式框选需要人工拖拽选区，自动化只能验证触发与取消路径；`screencapture` 需要「屏幕录制」权限。
2. **PDF 每批固定 10 页**，不支持自定义批大小；表格/公式页按所选模式识别，不做版面分析。
2.1 **一次点击「继续识别」的运行时复验不完整**：自动化过程中被系统 TCC 授权弹窗打断，未能取得干净的第二次点击截图；代码已按审计缺陷修复。
3. **拖拽重排**已实现，但自动化脚本无法可靠模拟 HTML5 拖放，仅通过代码审查与旋转路径间接验证状态机。
4. **已保存设置**仍会锁定绝对解释器路径（沿用上轮说明）。
5. **Windows 未实机复编**：以字节级未改动 + 只读审计保证。

## 5. 回滚

```bash
git revert <本次提交哈希>
# 或仅回滚本轮代码
git checkout a24c982 -- src/ src-tauri src/styles package.json package-lock.json
```
