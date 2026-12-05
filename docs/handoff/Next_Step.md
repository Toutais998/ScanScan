# 后续行动项（Next Steps）

> 本次（2026-12-05）已交付：无界面 MCP 服务器 + 公式 `beams` 双轨设置（GUI 默认 4 / MCP 覆盖）。以下按优先级排列。

## P0 — 建议尽快在真机 GUI 上确认（本次未能交互验证）

1. **设置界面视觉回归**：启动 `npm run tauri dev`（vcvars64 环境）→ `Ctrl+,` 打开设置 → 确认「通用 → 公式精度」行在 400px 抽屉内不换行、不挤压标签；1–6 六段按钮的选中态/焦点环（Tab 键）正常；深色/浅色主题与 125%/150% DPI 下均正常。
2. **设置持久化闭环**：把公式精度改为 `2` → 关闭再打开设置确认仍为 2 → 检查 `%APPDATA%\com.scanscan.desktop\settings.json` 中 `"formulaBeams": 2` → 删掉该键重启应用，确认回落为 4 且其他路径设置未丢失。
3. **公式请求实际带参**：在公式模式识别一张图，确认 `logs/formula-worker.log` 无异常、结果与修改前一致（`beams=4` 时）；改为 `1` 时应能复现 `-\infty → \cdots` 的误读（说明参数确实生效）。注意本机实测 `beams=1` 并未更快（GPU 单图场景解码不是瓶颈），主要影响准确率。
4. **UI 截图更新**：运行 `pwsh -ExecutionPolicy Bypass -File .\scripts\e2e_modes.ps1` 重新生成 `screenshots/ui-settings.png` 等截图，确认无视觉回归。

## P1 — 跨平台与集成

5. **macOS 复测**：`npm run build` + `CARGO_TARGET_DIR=/tmp/scanscan-target cargo check`；用 `sidecar/.venv/bin/python3 sidecar/tools/test_headless_mcp.py` 跑一遍 MCP 冒烟（预期 `device=mps`；若 `hf_texteller` 不存在，MCP 会自动留空模型目录走离线 HF 缓存）。
6. **MCP 客户端接入实测**：在 Claude Desktop / Cursor 的 MCP 配置中加入 README「无界面 MCP 服务器」章节的 JSON，确认 `tools/list` 可见 5 个工具，并实跑一次 `ocr_formula`；注意 Windows JSON 路径需双反斜杠。
7. **MCP 打包一致性**：macOS `.app` 的 `Resources/sidecar/` 是构建期快照，`headless_mcp.py` 若要随包分发，需重新构建 `.app`；当前 MCP 推荐直接从仓库运行（`sidecar/tools/headless_mcp.py`）。

## P2 — 可选增强

8. **MCP 工具扩展**：如需纯文本工具，可加 `ocr_text`（只跑 text op，省掉表格推理）；如需批量，可加 `ocr_pdf_pages(pdf_path, op, beams)` 组合渲染+识别。
9. **`retry_beams` 策略细化**：当前仅在结果为空/明显无效时用 `retry_beams` 重试一次；可考虑“beams=1 结果与 beams=4 结果不一致时升级重试”的启发式（会增加耗时，需评估）。
10. **MCP 并发**：当前串行处理请求（worker 单实例）。若需并发，需要在每个 worker 前加请求队列，并明确 GPU 显存竞争策略。
11. **`headless_mcp.py` 体积收敛**：如团队更看重 150–250 行目标，可将 worker 监管与路径解析拆到 `sidecar/tools/worker_bridge.py`，主入口只保留协议与工具层；本次为“单文件零依赖”保留了 481 行实现。

## 已知限制（与本次实现相关）

- MCP 服务器启动时不预热模型，首次公式调用约 7–10 s（CUDA 首次实测含初始化 57.7 s，之后 4.2 s/张）；如需更快可设置环境变量预热（后续可加 `SCANSCAN_MCP_PRELOAD=1`）。
- `render_pdf_pages` 单次最多 50 页，超出会截断；渲染结果落在系统临时目录（`%TEMP%\scanscan-mcp`，CJK 系统则 `C:\ProgramData\ScanScan\tmp\mcp`）。
- MCP 会话默认 `beams` 只存在于进程内存，客户端重连后回到 4（符合“不改用户 GUI 设置”的要求）。
