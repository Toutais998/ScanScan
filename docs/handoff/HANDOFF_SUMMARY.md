# ScanScan 无界面 MCP 服务器 + 公式 `beams` 双轨设置 — 交接总结

> 日期：2026-12-05 · 分支：`master` · 执行者：DSH 主控（3 只读子代理 + Codex `gpt-6.2-sol`）

## 1. 本次目标

1. 新增一个**轻量、无界面**的 MCP 服务器入口 `sidecar/tools/headless_mcp.py`，复用现有 `ocr_worker.py` / `formula_worker.py`，不依赖 Tauri 命令、图像仓库或任何窗口逻辑。
2. 实现**公式 `beams` 双轨配置**：
   - **GUI 默认轨**：普通用户默认值必须保持 `beams = 4`（最高单张准确率），同时在「设置」中提供 `1–6`、默认 `4` 的可调项，持久化到应用设置并随请求下发给 sidecar；
   - **MCP 覆盖轨**：MCP 客户端可**单次调用**覆盖（`ocr_formula(..., beams=1)`），也可**动态修改 MCP 会话默认值**（`set_formula_beams(beams)` / `get_config()`），且**绝不改动用户的 GUI 默认值**。

## 2. 交付内容

### 2.1 无界面 MCP 服务器（新增）

- `sidecar/tools/headless_mcp.py`：stdio JSON-RPC 2.0（NDJSON），实现 `initialize` / `notifications/initialized` / `tools/list` / `tools/call` / `ping`，错误码 `-32700` / `-32601` / `-32603`。
- 工具清单：`ocr_formula`、`ocr_text_table`、`render_pdf_pages`、`set_formula_beams`、`get_config`。
- 复用策略：**不 import worker 模块**，而是按需以各自虚拟环境的解释器把 `ocr_worker.py`（sidecar venv）与 `formula_worker.py`（TexTeller venv）作为子进程拉起，沿用其“一行一个 JSON 对象”的既有协议；两个 venv 互相不包含对方依赖，这是唯一不破坏现有部署的复用方式。
- 输入：图片支持**绝对路径 / 原始 base64 / `data:` URL**；CJK 路径会先复制到 ASCII 临时目录（沿用仓库既有约束）。
- `render_pdf_pages(pdf_path, dpi=200, pages=None)` 使用 PyMuPDF 渲染，`pages` 支持 `"1-3,5"`、`[1,2,3]`、单页整数，单次上限 50 页，`dpi` 限制在 50–600。
- 生命周期：懒加载、启动握手超时（OCR 90 s / 公式 300 s）、单请求超时（text 90 s / table 150 s / formula 300 s）、进程退出后下次调用自动重启、stdout 只输出协议 JSON。
- `sidecar/requirements.txt` 补充 `pymupdf==2.2`（此前 venv 已装但未声明，属于不可复现缺口）。

### 2.2 GUI `formula_beams` 全链路（修改）

| 层 | 变更 |
| --- | --- |
| `src-tauri/src/settings.rs` | 新增 `formula_beams: u32`（JSON 键 `formulaBeams`），`#[serde(default = "default_formula_beams")]` = 4；`load()` 中 `1..=6` 越界回退 4；新增 4 个单元测试 |
| `src-tauri/src/commands.rs` | `recognize_formula` 读取当前设置并下发 `"beams": settings.formula_beams`（不再硬编码 4）；`update_settings` 钳制 1–6 |
| `src/types.ts` | `Settings.formulaBeams: number` |
| `src/components/Ui.tsx` | `Segmented<T extends string>` → `Segmented<T extends string \| number>`（向后兼容） |
| `src/components/SettingsDrawer.tsx` | 通用区新增「公式精度」行：6 段分段控件 1–6，提示「1 最快，4 为默认高精度，6 最精确但更慢。」 |
| `src/styles/app.css` | 新增 `.beams-settings .segment` 紧凑样式（无新增颜色/hex，沿用 token） |

**关键约束**：`beams` 是**逐请求**下发的，修改设置**不会重启** TexTeller worker（避免 7–10 s 重新加载）；旧 `settings.json` 缺少该键时按 4 加载，不会触发整份配置回退。

## 3. 验证证据（本机实测，Windows 11 / RTX 3070）

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| 前端类型检查 + 构建 | `npm run build` | ✅ PASS（`tsc --noEmit` + vite build，3.84 s） |
| Rust 编译 | `cargo check --manifest-path src-tauri/Cargo.toml`（vcvars64） | ✅ PASS（45 s） |
| 设置默认值单测 | `cargo test --lib settings` | ✅ 4 passed（缺文件 / 旧 JSON 无键 → 4；`9` → 4；`2` → 2） |
| MCP 冒烟 | `sidecar\.venv\Scripts\python.exe sidecar\tools\test_headless_mcp.py` | ✅ `SMOKE RESULT: PASS` |

MCP 冒烟覆盖：`initialize` 握手、`tools/list` 五工具与 `inputSchema`、`get_config` 默认 `beams=4` 与边界 `1..6`、`set_formula_beams(1)`、越界 `9 → 6` 钳制、`ocr_formula` 以 `beams=1` 与 `beams=4` 各识别一次、base64/`data:` 输入、`ocr_text_table`（中文文本 + 5×4 表格）、`render_pdf_pages`（3 页 PDF 取 1–2 页，120 dpi → 800×304）、未知方法 `-32601`、非法图片返回工具级错误。

### 3.1 `beams` 实测（`assets/samples/formula.png`，CUDA）

```text
beams=1 -> \int_{ \cdots \infty}^{ \infty} ...      <- -\infty 被误读为 \cdots（印证默认 4 的必要性）
beams=4 -> \int_{- \infty}^{ \infty}e^{-x^{2}}dx= \sqrt{\pi}, ...   <- 正确
首张（含模型加载）57.7 s；预热后 beams=4 单张 4.2 s（worker 4.16 s）
```

## 4. 目标与偏差说明（如实记录）

- **行数**：`headless_mcp.py` 实际 **481 行**，高于任务给出的 `~150–250` 行目标。原因是同时满足如下硬性要求：双解释器 worker 监管（约 100 行）、5 个工具的 JSON Schema（约 40 行）、PDF 渲染 + 页码范围 + base64/路径双输入（约 90 行）、协议与错误处理（约 90 行）。若严格压到 250 行需削减健壮性（超时、崩溃重启、边界校验），因此选择保留质量并在本节说明。
- **agy 规格会诊**：`agy`（85 s `--print-timeout`）超时无产出，按熔断规则立即回退 `claude-sonnet-5-5`，其亦超过 180 s 熔断被终止；最终由 DSH 主控定稿 MCP schema 与设置 UI 规格（已落在 `.ai_handoff/INDEX.md` 记录），未使用 `--resume` 重试。
- **未执行**：GUI 手动点击验证（本机无交互桌面会话）、`e2e_smoke.ps1` / `e2e_modes.ps1` 截图回归、macOS 实机复测。这些列在 `Next_Step.md`。

## 5. 复现方式

```powershell
# 1) 前端
npm run build

# 2) Rust（vcvars64 环境内）
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml --lib settings -- --nocapture

# 3) MCP 冒烟（末行应为 SMOKE RESULT: PASS）
& sidecar\.venv\Scripts\python.exe sidecar\tools\test_headless_mcp.py
```

## 6. 回归安全说明

- 未修改 `src-tauri/tauri.conf.json`、`tauri.macos.conf.json`、`native_ocr*.rs`、`toast.rs`、`workers.rs`；Windows 无边框窗口、macOS 原生左上角红绿灯布局、macOS 托盘/截屏逻辑均未触碰。
- `beams` 全链路为平台无关的整数透传，无新增 `#[cfg]` 分支。
- 无新增网络调用、无遥测、无外部服务；MCP 服务器同样完全离线。
