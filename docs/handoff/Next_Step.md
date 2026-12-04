# Next_Step · 后续工作建议

> 本轮完成 PDF 多页批量识别、macOS 托盘区域截屏、就地模式切换、macOS 原生标题栏与菜单。

## P0 · 必须尽快处理

### 1. 托盘截屏的人工验收

- 现状：触发/取消链路已实现并静态审计通过，但交互式框选无法自动化，未完成「真实框选 → 自动识别」实拍。
- 建议：手动单击菜单栏托盘图标 → 框选一段带文字的屏幕区域 → 确认主窗口自动聚焦并出现识别结果；同时确认未授权「屏幕录制」时的兜底提示。

### 2. 代码签名与公证

- 现状：ad-hoc 签名，仅本机可用。
- 建议：Developer ID → `bundle.macOS.signingIdentity` → `notarytool` → `stapler`。

## P1 · 体验与稳健性

### 3. PDF 批次可配置与取消

- 现状：固定 10 页/批，无「取消当前批次」按钮。
- 建议：设置中提供批大小（5/10/20），并在批次运行时提供取消入口（中断后保留已完成页）。

### 4. PDF 性能

- 现状：串行渲染 + 串行识别，10 页文本约 5–6 s；公式模式每页 ~6 s，10 页约 1 分钟。
- 建议：预渲染下一页（overlap），公式模式给出预计耗时提示。

### 5. 拖拽重排的可测性

- 现状：HTML5 DnD 无法被自动化脚本可靠模拟。
- 建议：补充键盘重排（如 ⌥↑/⌥↓ 移动选中页），既提升可达性也便于回归测试。

### 6. Windows 实机回归（已完成 2026-12-04）

- Windows release 已重新构建（MSVC x64，6.85 MB）；`e2e_smoke.ps1` 热键链路 PASS；`scripts/windows/Test-ScanScan.ps1 -CheckSingleInstance` 全部 PASS；`scripts/windows/Test-PdfFlow.ps1` 打开 3 页 PDF、批次识别并合并复制 PASS。
- Windows 侧额外把 `read_file_base64` / `load_image_base64` / `pick_file_path` 改为 blocking-pool async，避免 PDF 批次阻塞 WebView；`test_workers.py` 在 Windows 下自动传入 `SCANSCAN_TEXTELLER_MODEL`。
- 仍未覆盖：Windows 125%/150% DPI、副屏 Toast 与干净机器离线启动。

## P2 · 长期演进

### 7. PDF 版面分析

- 目前 PDF 页按整页当图片识别；可引入版面检测，自动区分文本/表格/公式区域后分别送对应引擎。

### 8. 双平台 CI

- GitHub Actions matrix（windows-latest + macos-latest）：`npm run build`、`cargo check`、worker 冒烟、PDF 批次脚本化回归。

### 9. 文档持续同步

- 任何行为变化同步 `README.md` / `AGENTS.md` / `File_Scan.md` 与 `docs/handoff/`；提交信息必须使用简体中文（`AGENTS.md` §12）。

## 复现本轮验收

```bash
cd /Users/huzirui/Desktop/Code/ScanScan
npm run build
CARGO_TARGET_DIR=/tmp/scanscan-target cargo check --manifest-path src-tauri/Cargo.toml
CARGO_TARGET_DIR=/tmp/scanscan-target npm run tauri build -- --config src-tauri/tauri.macos.conf.json
codesign --force --deep --sign - /tmp/scanscan-target/release/bundle/macos/ScanScan.app
rm -rf /Applications/ScanScan.app && cp -R /tmp/scanscan-target/release/bundle/macos/ScanScan.app /Applications/
open -a /Applications/ScanScan.app   # 打开 12 页 PDF → 开始识别（第 1–10 页）→ pbpaste 检查分页文本
```
