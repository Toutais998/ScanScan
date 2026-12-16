# HANDOFF_SUMMARY.md — macOS 构建、部署与仓库最小化

## 1. 任务目标与完成状态

本次任务在 macOS（Apple Silicon arm64）上完成：远程同步 → 并行只读审计 → 原生 `.app` 构建 → 安装到 `/Applications` 并冷启动冒烟 → 仓库最小化清理 → 文档同步 → 验证门 → 简体中文提交与推送。

| 阶段 | 状态 | 摘要 |
| --- | --- | --- |
| Phase 0 远程同步 | 已完成 | `git fetch` 后 `git pull --ff-only`，`96717f5..a10e82a` 快进 3 个提交；本地仅有未跟踪 `.pi/`，未触发 stash |
| Phase 1 并行审计 | 已完成 | 3 个只读子代理并行完成构建栈、清理/`.gitignore`、文档审计 |
| Phase 2 macOS 构建 | 已完成 | 安装缺失工具链并重建依赖；`npm run build` 与 `tauri build` 均通过 |
| Phase 3 部署与冒烟 | 已完成 | `ditto` 安装至 `/Applications/ScanScan.app`、去隔离、ad-hoc 签名、冷启动存活，OCR/表格 worker 冒烟通过 |
| Phase 4 最小化清理 | 已完成 | 仓库由 541 MB（构建后峰值）/ 413 MB（初始）缩减至 **18 MB** |
| Phase 5 文档同步 | 已完成 | 根目录仅保留 `README.md` / `AGENTS.md` / `File_Scan.md`；文档目录统一为 `Docs/` 并扁平化交接文档 |
| Phase 6 验证、提交与推送 | 已完成 | 自检门通过后执行简体中文提交与 `git push`（无 `--force`；最终 commit hash 见终端汇总） |

## 2. Git 同步与工具链修复

- 远端：`origin https://github.com/Toutais998/ScanScan`，分支 `master` 跟踪 `origin/master`。
- 拉取前：`master` 落后 3 个提交，工作区干净（仅未跟踪 `.pi/`）；`git pull --ff-only` 快进至 `a10e82a`（新增无界面 MCP 服务器、公式 `beams` 双轨配置、`Test-PdfFlow.ps1` 等），无冲突。
- 环境缺口修复（均位于仓库外用户目录，不进入 Git）：
  - 通过 rustup 安装 Rust `1.100.1`（`aarch64-apple-darwin`，`~/.cargo/bin`）。
  - 通过官方安装脚本安装 `uv 0.13.16`（`~/.local/bin`），并 `uv python install 3.13`（CPython `3.13.18`）。
  - 原 `node_modules/` 原生模块 `@rolldown/binding-darwin-arm64` 因代码签名/隔离策略无法加载；删除后 `npm ci` 重建，`npm run build` 通过。
  - 原 `sidecar/.venv` 指向已不存在的 `/Users/huzirui/...` 解释器且缺少 `pymupdf`；使用 `uv venv --clear --python 3.13 sidecar/.venv` 重建，安装 `requirements.txt` 全部 28 个包（含 `pymupdf==2.2`、`rapidocr==3.10.0`、`rapid-table==3.0.2`）。
  - 通过 `cp -a` 生成外部运行时 `~/.scanscan/sidecar-venv`（约 350 MB），确保清理仓库 `sidecar/.venv` 后已安装应用仍可运行。

## 3. macOS 构建与 `/Applications` 冒烟证据

- 构建命令：`CARGO_TARGET_DIR=/tmp/scanscan-target npm run tauri build -- --config src-tauri/tauri.macos.conf.json`。
- 构建结果：Rust release 编译耗时约 **3 分 19 秒**；bundle 成功，产物 `/tmp/scanscan-target/release/bundle/macos/ScanScan.app`（**15.02 MiB**）。
- 二进制架构：`file Contents/MacOS/scanscan` → `Mach-O 64-bit executable arm64`。
- 安装流程：
  1. `pkill -x ScanScan` 后删除旧 `/Applications/ScanScan.app`；
  2. `ditto` 复制新包，保留符号链接与权限；
  3. `xattr -cr /Applications/ScanScan.app` 清除隔离属性；
  4. `codesign --force --deep --sign - /Applications/ScanScan.app`，随后 `codesign --verify --deep --strict` 返回 **codesign ok**。
- 应用包内置资源：`Contents/Resources/sidecar/{ocr_worker.py,formula_worker.py,requirements.txt,models/slanet-plus.onnx}` 存在；`sidecar/tools/` 按设计不打包。
- 冷启动冒烟：`open -a /Applications/ScanScan.app` 后等待 4 秒以上：
  - 主进程存活：`36110 /Applications/ScanScan.app/Contents/MacOS/scanscan`；
  - OCR worker 存活：`36129 /Users/toutais/.scanscan/sidecar-venv/bin/python3 -u /Applications/ScanScan.app/Contents/Resources/sidecar/ocr_worker.py`；
  - 日志显示 RapidOCR 与 RapidTable 成功加载内置 `slanet-plus.onnx`；无 `DiagnosticReports` 崩溃记录。
- 独立 worker 冒烟（使用外部 `~/.scanscan/sidecar-venv`）：
  - 握手：`{"type":"ready","text":true,"table":true,"warnings":[],"initMs":969}`；
  - 文本：`ok:true`、`ms:763`，正确输出「星野科技有限公司・采购验收单」等 5 行（含「星野 / 采购 / 验收」）；
  - 表格：`ok:true`、`ms:2316`，输出 4×5 网格且单元格内容匹配样本。

## 4. 清理前后磁盘占用

| 时点 | `du -sh .` | 说明 |
| --- | --- | --- |
| 清理前（初始检出） | 413 MB | 含旧 `node_modules` 159 MB、`sidecar/.venv` 231 MB、`dist` 4.3 MB、`.git` 9.2 MB |
| 构建后峰值 | 541 MB | 重建 `sidecar/.venv` 355 MB、新 `node_modules` 164 MB、`dist` 4.3 MB、`src-tauri/gen` 324 KB |
| 清理后 | **18 MB** | 仅源码、配置、锁文件、图标、样本、内置 ONNX 模型、脚本与文档 |

- 相对初始节省 **395 MB（约 95.6%）**；相对构建峰值节省 **523 MB（约 96.7%）**。
- 已删除（全部为可重建缓存/过期本地文件）：
  - `node_modules/`（约 164 MB）、`sidecar/.venv/`（约 355 MB）、`dist/`（约 4.3 MB）、`src-tauri/gen/`（约 324 KB）；
  - `.pi/`（本地代理状态）、空 `screenshots/`、`__pycache__/`、`.DS_Store`；
  - `.ai_handoff/` 中超过 7 天保留期的旧包（27 个文件 → 仅 `INDEX.md`）。
- 严格保留：`src/`、`src-tauri/src/`、`src-tauri/icons/`、`sidecar/*.py`、`sidecar/tools/`、`sidecar/models/slanet-plus.onnx`（7.4 MB，离线必需）、`assets/samples/`、`scripts/`（含 Windows 脚本）、`Docs/`、锁文件（`package-lock.json`、`src-tauri/Cargo.lock`）与 `.git/`。
- `.gitignore` 增补：`src-tauri/gen/`（整目录）、`.pi/`、`.claude/`、`.codex/`、`.cursor/`、`.cache/`、`.turbo/`、`.eslintcache`、`.vite-temp/`、`*.pid`、`screenshots/`。
- 可重建性：新克隆后按 `README.md` 的五步命令（`npm ci` → `uv` sidecar → `tauri build` → `cp -a` 外部运行时 → `ditto`/`codesign`）即可重新生成 `.app`。

## 5. 文档同步

- 根目录文档白名单通过：仅 `README.md`（简体中文简版）、`AGENTS.md`（英文规则/契约/验证/陷阱，删除大段目录树重复）、`File_Scan.md`（英文架构/目录树/入口与行号索引）。
- 文档目录由 `docs/` 统一为 `Docs/`，并将 `Docs/handoff/{HANDOFF_SUMMARY,CHANGED_FILES,Next_Step}.md` 移至 `Docs/` 根目录；所有内部引用同步更新。
- `README.md` 删除失效的 `screenshots/*.png` 引用与重复细节，补充 macOS 构建、外部运行时准备、`/Applications` 安装及清理命令。
- `Docs/DESIGN.md`、`Docs/research/OCR_RESEARCH.md`、`Docs/reviews/ARCH_REVIEW.md` 顶部增加「历史快照」说明，避免与当前行为冲突。
- `.ai_handoff/INDEX.md` 重写为 100% 英文，保留强制遥测表头并清理旧包。

## 6. 外部 CLI 熔断与降级审计

| Task ID | Timestamp | Target Agent | Model | Duration(s) | Breaker | Reason | Fallback | Status | File |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| — | 2026-12-16 | 无外部 CLI 调用（DSH 直接完成） | deepseek-v4.1-flash | 0 | NO | NONE | — | N/A | — |

- 本次 macOS 构建一次通过，全流程未调用 `agy` / `claude` / `codex` 外部 CLI，未触发任何超时、限流、API 错误或命令拒绝，无降级/升级事件（`Breaker=NO`、`Reason=NONE`）。
- Phase 1 仅使用 3 个内部只读 DSH 子代理并行审计，不消耗外部 CLI 配额。

## 7. 已知风险与待办

1. **TexTeller 外部公式环境当前不可用**：`$HOME/Desktop/Code/Python/TexTeller/.venv/bin/python` 指向不存在的 `/opt/homebrew/opt/python@3.14/bin/python3.14`，且该 venv 内 50,496 个文件带 `com.apple.quarantine`，导致 `torch/lib/libtorch_global_deps.dylib` 被系统策略拒绝加载。应用启动时公式状态因此为 `unavailable`，**不影响文本/表格/PDF**；本次未改动外部 TexTeller 部署（遵守工作区边界），修复步骤见 `Docs/Next_Step.md`。
2. **签名与分发**：`/Applications/ScanScan.app` 为本地 ad-hoc 签名，未公证，不可直接对外分发。
3. **Python 运行时在外部**：`~/.scanscan/sidecar-venv`（约 350 MB）为已安装应用运行所需，清理仓库不会影响它，但删除后需重新从 `sidecar/.venv` 复制或重装依赖。
4. **MCP 未入包**：`sidecar/tools/headless_mcp.py` 不在 `.app` 的 `bundle.resources` 中，需从仓库以 `sidecar/.venv` / `~/.scanscan/sidecar-venv` 运行。
5. **Windows 回归未在 macOS 执行**：本次仅改文档、`.gitignore` 与清理缓存，未改动任何 Windows 配置/脚本；仍建议在 Windows 上复跑 `Test-ScanScan.ps1` 与 `Test-PdfFlow.ps1`。
6. **旧研究/复审文档**：已标记为历史快照，后续可考虑归档或重写。
7. **仓库外的工具链变更**：`~/.cargo`、`~/.local/bin/uv`、`~/.local/share/uv` 为本次安装，不属于 Git 仓库；换机需按 README 重新安装。
8. **截图**：`screenshots/` 已清空并加入 `.gitignore`；如发布需要视觉证据，应通过 E2E 脚本重新生成后另行决定是否入库。
