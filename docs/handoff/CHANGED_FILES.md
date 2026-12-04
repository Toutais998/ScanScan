# CHANGED_FILES · 本轮改动清单（双仓库）

> 基准：ScanScan `76795fe` → 本轮提交；TexTeller 非 Git 仓库，只做文件级清理与 README 更新。

## A. ScanScan `/Users/huzirui/Desktop/Code/ScanScan`

### A.1 代码 / 配置（3 个文件）

| 文件 | 类型 | 改动 |
| --- | --- | --- |
| `src-tauri/tauri.macos.conf.json` | 修改 | `bundle.resources`（map 形式）把 `../sidecar/{ocr_worker.py,formula_worker.py,requirements.txt,models}` 重映射到 `Resources/sidecar/...`；其余 bundle 配置不变 |
| `src-tauri/src/lib.rs` | 修改 | `resolve_root()` 改为 `resolve_root(app)`：新增 `is_sidecar_root()`，在 macOS 上探测 `app.path().resource_dir()` 与 `resource_dir/_up_`；调用点改为 `resolve_root(app.handle())` |
| `src-tauri/src/settings.rs` | 修改 | 新增 `ocr_python_default()`（Windows 保持原路径；非 Windows 依次尝试 `SCANSCAN_OCR_PYTHON`、`<root>/sidecar/.venv`、`~/.scanscan/sidecar-venv`）与 `tex_root_home_candidates()`（macOS 增加 `$HOME` 常见 TexTeller 布局） |

### A.2 文档（7 个文件）

| 文件 | 类型 | 改动 |
| --- | --- | --- |
| `README.md` | 修改 | 目录结构、macOS 构建产物说明（含 `bundle.resources` 与 `Resources/sidecar` 布局）、已知限制（sidecar 已打包但运行时仍外部）、故障排查（解释器查找顺序、仓库移动后的处理） |
| `AGENTS.md` | 修改 | 仓库布局、macOS 构建与解析链、外部运行时说明、TexTeller 候选路径、坑位 14/15（bundle 快照语义）、完成定义新增独立运行项 |
| `File_Scan.md` | 修改 | 验证快照新增资源打包与独立运行结论；路径表补 `Resources/sidecar` 与外部 venv；叠加配置说明；打包 TODO 更新；变更记录 |
| `docs/DESIGN.md` | 修改 | 仓库布局注释；新增 §9.1「macOS self-contained bundle」说明资源映射与外部运行时边界 |
| `docs/handoff/HANDOFF_SUMMARY.md` | 重写 | 双仓库本轮目标、结论表、实现要点、验证证据、限制、回滚 |
| `docs/handoff/CHANGED_FILES.md` | 重写 | 本文件 |
| `docs/handoff/Next_Step.md` | 重写 | 更新后续优先级（打包项收尾，签名/CI 提前） |

### A.3 明确未改动（Windows 契约）

| 文件 | 说明 |
| --- | --- |
| `src-tauri/tauri.conf.json` | 逐字节未改，`bundle.active` 仍为 `false` |
| `src-tauri/src/native_ocr.rs` / `native_ocr_stub.rs` | 未改 |
| `src-tauri/Cargo.toml` / `Cargo.lock` | 未改，未新增依赖 |
| 所有 `#[cfg(windows)]` 分支 | Win32 调用、常量、顺序保持不变；Windows 的 OCR/TexTeller 默认路径保持 |

### A.4 仓库外产物（不纳入版本控制）

| 产物 | 路径 | 说明 |
| --- | --- | --- |
| 已安装应用 | `/Applications/ScanScan.app` | 14.4 MB，ad-hoc 签名，含 `Contents/Resources/sidecar` |
| 构建产物 | `/tmp/scanscan-target/release/bundle/macos/ScanScan.app` | 仓库外构建目录 |
| 外部 OCR 解释器 | `~/.scanscan/sidecar-venv` | 231 MB，`sidecar/.venv` 的副本，供 `.app` 独立运行 |

## B. TexTeller `/Users/huzirui/Desktop/Code/Python/TexTeller`（非 Git 仓库）

| 路径 | 类型 | 说明 |
| --- | --- | --- |
| `texteller-launch.log` | 删除 | 32 MB 历史 Streamlit 日志（含 7,750 条 PermissionError） |
| `.DS_Store` | 删除 | 8 KB macOS 目录元数据 |
| `__pycache__/`（12 个目录，324 KB） | 删除 | `tests/` 与 `texteller/` 下的字节码缓存 |
| `README.md` | 修改 | 新增「🧹 本地维护说明（简体中文）」：清理后目录布局、终端离线推理、CLI、Web UI 启停、与 ScanScan 的关系、维护约定 |
| `.venv/` | **未改动** | 1,648,704 KB，CPython 3.14.10 + torch 2.14.0 + texteller 1.0.2 |
| `~/.cache/huggingface/...` | **未触碰** | 1.1 GB 模型权重 |
| `texteller/ assets/ examples/ tests/ docs/ pyproject.toml` | 未改动 | 核心源码、文档与示例 |

> TexTeller 目录无 `.git`，因此没有 `.gitignore`/提交动作；如需纳入版本控制，建议先 `git init` 并忽略 `.venv/`、`__pycache__/`、`*.log`。
