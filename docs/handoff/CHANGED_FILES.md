# CHANGED_FILES · 本次改动清单（macOS TexTeller 集成）

> 统计基准：提交 `27aa694`（macOS 跨平台移植）→ 本次提交（TexTeller 集成）。
> 共 11 个文件修改、3 个交接文档重写；**未改动** `src-tauri/tauri.conf.json`、`src-tauri/src/native_ocr.rs`、`src-tauri/Cargo.toml`。

## 1. Python 侧

| 文件 | 类型 | 改动 |
| --- | --- | --- |
| `sidecar/formula_worker.py` | 修改 | 新增 `resolve_model_dir()`（空=HF 离线默认仓库、目录=本地模型、否则中文 `fatal`）与 `resolve_device()` / `device_label()`（auto=CUDA→MPS→CPU，可由 `SCANSCAN_TEXTELLER_DEVICE` 覆盖）；`ready` 与响应回传实际设备；MPS 失败附加 CPU 覆盖提示；删除硬编码 `D:\Code\...\hf_texteller` 默认值 |
| `sidecar/tools/test_workers.py` | 修改 | `ROOT` 改为从 `__file__` 推导；TexTeller Python 支持 `SCANSCAN_TEXTELLER_PYTHON` 覆盖并自动探测 macOS/Windows 布局 |

## 2. Rust 侧

| 文件 | 类型 | 改动 |
| --- | --- | --- |
| `src-tauri/src/settings.rs` | 修改 | 新增 TexTeller 根目录候选与旧路径迁移；`formula_python` 按平台解析；`formula_model_dir` 在非 Windows 且无 `hf_texteller` 时缺省为空（=HF 缓存），Windows 仍保持历史默认路径；`preload_formula = cfg!(windows) || 解释器存在` |
| `src-tauri/src/workers.rs` | 修改 | `ensure()` 增加公式解释器可用性检查（缺失→状态 `unavailable`，返回中文错误，不再拉起进程置 `error`）；透传 `SCANSCAN_TEXTELLER_DEVICE` |
| `src-tauri/src/commands.rs` | 修改 | `restart_workers` 读取 `settings.preload_formula`，不再硬编码 `true` |

## 3. 前端

| 文件 | 类型 | 改动 |
| --- | --- | --- |
| `src/components/SettingsDrawer.tsx` | 修改 | 新增 `PATH_PLACEHOLDER`（按 `navigator.userAgent` 判断平台）；三个路径输入占位符平台化；说明文案改为「模型目录留空 → HuggingFace 缓存」 |
| `src/components/ResultPane.tsx` | 修改 | 底部元信息与顶部徽标均改为三态设备映射（`GPU · CUDA` / `MPS` / `CPU`） |

## 4. 文档

| 文件 | 类型 | 改动 |
| --- | --- | --- |
| `README.md` | 修改 | 公式功能、架构图、跨平台能力表、OCR 选型表、macOS 环境要求、TexTeller 配置章节（自动探测顺序 + 模型目录留空语义 + 设备覆盖）、设置说明、性能表（新增 macOS 公式行）、已知限制、故障排查 #2/#7 |
| `AGENTS.md` | 修改 | §2 macOS 环境事实（TexTeller 部署/无 `hf_texteller`/延迟数据）、§7 配置（探测顺序、模型目录、preload 策略）、§9 坑位（MPS 设备策略、beams=4）、§13 完成定义新增 macOS 公式验收项 |
| `File_Scan.md` | 修改 | 验证快照新增 macOS 公式结论；路径表补 macOS TexTeller 与日志；`formula_worker.py` 职责更新；协作记录补 T101–T103；变更记录补本轮 |
| `docs/DESIGN.md` | 修改 | 公式管线描述改为跨平台；`Settings` 中 `preloadFormula` 说明更新；环境事实补 macOS TexTeller/MPS |
| `docs/handoff/HANDOFF_SUMMARY.md` | 重写 | 本轮目标、结论表、实现要点、验证数据、已知限制、回滚方式 |
| `docs/handoff/CHANGED_FILES.md` | 重写 | 本文件 |
| `docs/handoff/Next_Step.md` | 重写 | 更新后续优先级（公式项关闭，打包与签名升为 P0） |

## 5. 明确未改动（Windows 契约）

| 文件 | 说明 |
| --- | --- |
| `src-tauri/tauri.conf.json` | 逐字节未改，`bundle.active` 仍为 `false` |
| `src-tauri/src/native_ocr.rs` | WinRT OCR 实现未改 |
| `src-tauri/src/native_ocr_stub.rs` | 未改 |
| `src-tauri/Cargo.toml` / `Cargo.lock` | 未改，未新增依赖 |
| `src-tauri/tauri.macos.conf.json` | 未改 |
| 所有 `#[cfg(windows)]` 分支 | Win32 调用、常量、顺序保持不变 |

## 6. 产出物

| 产出 | 路径 |
| --- | --- |
| macOS 应用包（构建产物） | `/tmp/scanscan-target/release/bundle/macos/ScanScan.app` |
| macOS 应用包（已安装） | `/Applications/ScanScan.app` |
| TexTeller 部署（未纳入版本控制） | `/Users/huzirui/Desktop/Code/Python/TexTeller` |
| 模型权重（未纳入版本控制） | `~/.cache/huggingface/hub/models--OleehyO--TexTeller`（1.1 GB） |
