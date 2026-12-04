# HANDOFF_SUMMARY · ScanScan macOS TexTeller 集成交接

> 生成时间：2026-12-04（Asia/Shanghai）
> 上一里程碑：`27aa694`（macOS 跨平台移植，文本/表格已通）
> 本次目标：把本机 TexTeller 接入 macOS，打通公式识别，并保持 Windows 零回归

## 1. 结论

| 目标 | 状态 | 证据 |
| --- | --- | --- |
| 本机 TexTeller 可用性验证 | ✅ | Python 3.14.10 venv + torch 2.14.0（MPS 可用）+ texteller 1.0.2；权重在 HF 缓存 |
| 独立冒烟（CPU/MPS × beams） | ✅ | MPS beams=4：加载 7.8 s / 推理 6.7 s，LaTeX 全对；CPU 11.1 s |
| 离线加载（无网络） | ✅ | `SCANSCAN_TEXTELLER_MODEL` 留空 → `load_model(None)` 走 HF 缓存，7.6 s |
| worker 协议冒烟 | ✅ | `ready device=mps deviceName=Apple Silicon (MPS)` + 正确 LaTeX，5.58 s |
| Rust 构建 | ✅ | `cargo check` 0 error / 0 warning |
| 前端构建 | ✅ | `npm run build` 通过 |
| `.app` 重建 + 签名 + 安装 | ✅ | `codesign --verify --deep --strict` 通过，已覆盖 `/Applications/ScanScan.app` |
| 应用级端到端 | ✅ | UI 粘贴公式图 → 识别 → LaTeX 正确 + KaTeX 预览 + 底部 `MPS · TexTeller / 4952 ms` |
| 缺 TexTeller 时不误报 | ✅ | 解释器缺失 → 公式状态 `unavailable`，标题栏保持「服务就绪」 |
| Windows 零回归 | ✅ | `tauri.conf.json`、`native_ocr.rs`、`Cargo.toml`、全部 Win32 分支均未改动 |
| 只读回归审计（T103） | ✅ | A1–A10 中 8 项 PASS；A3 发现的 Windows 缺省值差异已修复并重建；A4 为设计预期（preload 关闭 → `idle`，非 `error`） |
| 中文提交 | ✅ | 见 `git log -1` |

## 2. 关键实现

### 2.1 Python worker（`sidecar/formula_worker.py`）

- 模型来源：`SCANSCAN_TEXTELLER_MODEL` **留空 = 使用 TexTeller 库默认仓库（`OleehyO/TexTeller`）的 HuggingFace 离线缓存**；非空且为目录 = 本地模型；否则发出中文 `fatal` 并退出（附修复提示）。
- 设备选择：`SCANSCAN_TEXTELLER_DEVICE` ∈ {`auto`,`cuda`,`mps`,`cpu`}，默认 `auto` = CUDA → MPS → CPU；`ready` 与每个结果都回传实际设备。
- 错误提示：MPS 下失败会附加「可设 `SCANSCAN_TEXTELLER_DEVICE=cpu` 强制 CPU」。
- `beams` 保持 4（实测 beams=1 会把 `-\infty` 读错）。

### 2.2 Rust 侧

| 文件 | 改动 |
| --- | --- |
| `settings.rs` | 新增 `tex_root_candidates` / `tex_root_default` / `legacy_tex_roots` / `is_legacy_tex_path`；探测顺序 `<root>/../Python/TexTeller`（macOS）→ `<root>/../../Python/TexTeller`（Windows）→ `~/TexTeller` → 平台兜底；`formula_model_dir` 仅在存在 `hf_texteller` 时填写，否则留空；`preload_formula` = `cfg!(windows) \|\| 解释器存在`；旧版错误路径自动迁移 |
| `workers.rs` | `ensure()` 在公式解释器缺失时置 `unavailable` 并返回中文错误（不再拉起进程、不再置 `error`）；透传 `SCANSCAN_TEXTELLER_DEVICE` |
| `commands.rs` | `restart_workers` 改为读取用户保存的 `preload_formula`（原为硬编码 `true`） |

### 2.3 前端

- `SettingsDrawer.tsx`：路径占位符按平台显示（macOS `…/bin/python3`、模型目录提示「留空则使用 HuggingFace 本地缓存」）。
- `ResultPane.tsx`：设备标签三态映射 `GPU · CUDA` / `MPS` / `CPU`；底部元信息显示 `MPS · TexTeller`。

## 3. 验证数据

```text
# 独立冒烟（TexTeller venv）
MODEL_LOAD_SECONDS 7.78
DEVICE mps  BEAMS 4 OK 6.73s LATEX \[\int_{- \infty}^{ \infty}e^{-x^{2}}dx= \sqrt{ \pi}, ...\]

# 离线默认仓库（HF_HUB_OFFLINE=1）
DEFAULT_REPO_LOAD_OK 7.59s NETWORK_NEEDED=false
INFER mps 5.30s

# 新 worker（空模型目录 + 自动设备）
{"type": "ready", "device": "mps", "deviceName": "Apple Silicon (MPS)", "initMs": 10400}
{"id": 1, "ok": true, "latex": "\\int_{- \\infty}^{ \\infty}...", "device": "mps", "ms": 5576}

# 应用级（截图实测）
识别结果 → LaTeX 正确；KaTeX 预览正确；底部 MPS · TexTeller / 4952 ms；标题栏 服务就绪
```

## 4. 已知限制

1. **模型依赖 HuggingFace 缓存**：若清理 `~/.cache/huggingface`，公式识别会失败；重新联网下载或在设置中指向本地 `hf_texteller` 目录即可。
2. **macOS 最长约 10 s 首次加载**：模型常驻，二次请求无加载开销；识别约 5–7 s/张。
3. **MPS 无自动 CPU 回退**：`img2latex` 会原地移动模型，失败迁移可能留下混合设备状态，故不实现进程内回退；需手动设 `SCANSCAN_TEXTELLER_DEVICE=cpu` 并以新 worker 重试。
4. **sidecar 与 TexTeller 仍未打包进 `.app`**：`.app` 依赖本机 checkout（编译期 `CARGO_MANIFEST_DIR`），移动仓库需设 `SCANSCAN_HOME`。
5. **ad-hoc 签名**：本机可用，分发需 Developer ID + 公证。
6. **Windows 未实机复编**：Windows 侧以「配置/源码未改动 + 只读审计」保证。

## 5. 回滚方式

```bash
git revert <本次提交哈希>
# 或仅回滚本轮：
git checkout 27aa694 -- sidecar/formula_worker.py src-tauri/src/settings.rs \
  src-tauri/src/workers.rs src-tauri/src/commands.rs \
  src/components/SettingsDrawer.tsx src/components/ResultPane.tsx
```

回滚后 macOS 公式功能回到「未配置」状态，文本/表格不受影响。
