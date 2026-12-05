# 变更文件清单（2026-12-05）

基线：`master` @ `3bbbb53 12.04`。以下均为本次“无界面 MCP + 公式 beams 双轨”变更。

## 新增文件

| 文件 | 行数 | 说明 |
| --- | --- | --- |
| `sidecar/tools/headless_mcp.py` | 481 | 无界面 stdio JSON-RPC（MCP）服务器：`initialize` / `tools/list` / `tools/call` / `ping`；按需以各自解释器拉起 OCR 与 TexTeller worker 子进程；工具 `ocr_formula`、`ocr_text_table`、`render_pdf_pages`、`set_formula_beams`、`get_config`；懒加载、超时、崩溃重启、CJK 路径转 ASCII 临时目录、base64/data URL 输入 |
| `sidecar/tools/test_headless_mcp.py` | 169 | MCP 冒烟测试：协议握手、五工具、`get_config` 默认 4、`set_formula_beams` 与钳制、`beams=1` vs `beams=4` 实测 latex/耗时、base64 输入、文本+表格、PDF 渲染、错误码；末行输出 `SMOKE RESULT: PASS/FAIL` |

## 修改文件

| 文件 | 变更前 → 后（行数） | 说明 |
| --- | --- | --- |
| `sidecar/requirements.txt` | 4 → 6 | 新增 `pymupdf==2.2`（PDF 页渲染；此前 venv 内已装但未声明） |
| `src-tauri/src/settings.rs` | 118 → 281 | 新增 `formula_beams: u32`（`#[serde(default = "default_formula_beams")]` = 4）；`defaults()` 补默认值；`load()` 越界回退 4；新增 `#[cfg(test)] mod tests` 四个默认值用例 |
| `src-tauri/src/commands.rs` | 602 → 626 | `recognize_formula` 克隆当前设置并下发 `"beams": settings.formula_beams`（原硬编码 4）；`update_settings` 增加 1–6 钳制 |
| `src/types.ts` | 69 → 73 | `Settings.formulaBeams: number` |
| `src/components/Ui.tsx` | 105 | `Segmented<T extends string>` → `Segmented<T extends string \| number>`（向后兼容，无行为变化） |
| `src/components/SettingsDrawer.tsx` | 297 → 318 | 通用区新增「公式精度」行：1–6 分段控件，提示「1 最快，4 为默认高精度，6 最精确但更慢。」；`ariaLabel="公式识别束数"` |
| `src/styles/app.css` | 1186 → 1212 | 新增 `.beams-settings .segment { padding: 0 9px; min-width: 26px; }`（无新增颜色/hex） |
| `README.md` | — | 功能列表补 `beams` 说明；设置章节补「公式精度」；新增「无界面 MCP 服务器（可选）」章节（启动命令、客户端 JSON 配置、工具表、双轨说明、冒烟命令）；故障排查第 8 条由“beams 固定为 4”改为“默认 4、可调 1–6” |
| `AGENTS.md` | — | 布局补 `sidecar/tools/`；§2/§9 的 beams 约束改为“GUI 默认保持 4，设置项与 MCP 可覆盖”；§6 增 MCP 架构条目；§7 增 `formula_beams`；§8 增 MCP 冒烟与 settings 单测命令；§13 DoD 增对应条目 |
| `File_Scan.md` | — | 验证快照增 settings 单测/MCP 冒烟两行；关键路径增 MCP 入口；§4.2/4.3/4.4 行数与文件清单更新；§5 增公式 beams 与 MCP 要点；§6 协作记录补 T104–T106 |
| `docs/handoff/HANDOFF_SUMMARY.md` | 重写 | 本次任务中文交接总结（目标、交付、验证证据、偏差、复现） |
| `docs/handoff/CHANGED_FILES.md` | 重写 | 本文件 |
| `docs/handoff/Next_Step.md` | 重写 | 后续中文行动项 |

## 未触碰（回归安全）

- `src-tauri/tauri.conf.json`、`src-tauri/tauri.macos.conf.json`、`src-tauri/capabilities/default.json`
- `src-tauri/src/native_ocr.rs`、`native_ocr_stub.rs`、`toast.rs`、`workers.rs`、`lib.rs`、`images.rs`、`export.rs`
- `src/components/TitleBar.tsx`、`ModeRail.tsx`、`ResultPane.tsx`、`PdfWorkspace.tsx`、`SourceCard.tsx`、`lib/pdf.ts`
- `sidecar/ocr_worker.py`、`sidecar/formula_worker.py`（未改一行，MCP 通过既有 JSONL 协议复用）
- `src-tauri/Cargo.toml` / `Cargo.lock`、`package.json` / `package-lock.json`（无新增依赖）

## 构建产物（不应提交）

`dist/`、`src-tauri/target/`、`.ai_handoff/`、`.temp/`、`sidecar/.venv/` 均已在 `.gitignore` 内。
