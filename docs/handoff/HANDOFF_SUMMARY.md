# HANDOFF_SUMMARY · 双仓库维护与 `.app` 自包含打包

> 生成时间：2026-12-04（Asia/Shanghai）
> 上一里程碑：`76795fe`（macOS 集成 TexTeller 公式识别）
> 本轮目标：① 清理 TexTeller 仓库冗余产物；② 把 ScanScan `sidecar` 打包进 `.app` 实现独立运行

## 1. 结论

| 目标 | 状态 | 证据 |
| --- | --- | --- |
| TexTeller 目录清理 | ✅ | 删除 32 MB `texteller-launch.log`、`.DS_Store`、12 个 `__pycache__`（324 KB）；无可删的 `.app/.dmg/dist/build/*.spec` |
| `.venv` 保护 | ✅ | 清理前后同为 1,648,704 KB；`import texteller, torch` 正常 |
| HF 缓存保护 | ✅ | `~/.cache/huggingface/hub/models--OleehyO--TexTeller` 仍为 1.1 GB，未触碰 |
| 终端推理冒烟 | ✅ | 加载 8.21 s，MPS 推理 5.12 s，LaTeX 全对（`SMOKE_RESULT PASS`） |
| Web UI 启停 | ✅ | HTTP **200**，停止后 `ORPHANS=0`、`PORT_LISTEN=0` |
| TexTeller README | ✅ | 新增「🧹 本地维护说明（简体中文）」：目录布局、终端用法、Web UI、HF 离线缓存 |
| TexTeller Git | ➖ | **该目录不是 Git 仓库**，无 `.git`/`.gitignore`，故按约定不做提交 |
| ScanScan 资源打包 | ✅ | `.app` 14.42 MiB，`Contents/Resources/sidecar/{ocr_worker.py,formula_worker.py,requirements.txt,models/slanet-plus.onnx}`，无 `.venv` |
| `resolve_root()` | ✅ | `SCANSCAN_HOME` → `resource_dir` → `resource_dir/_up_` → 可执行文件祖先 → `CARGO_MANIFEST_DIR` |
| 独立运行测试 | ✅ | 仓库 `sidecar` 改名期间：文本热键 PASS、表格 5×4 PASS（763 ms）、公式 MPS PASS（9134 ms） |
| 仓库还原 | ✅ | `sidecar.bak` → `sidecar`，`.venv` 可执行、Git 工作区正常 |
| Windows 零回归 | ✅ | `tauri.conf.json`、`native_ocr.rs`、`Cargo.toml` 逐字节未改；Windows 分支与默认路径保持 |
| 中文提交 | ✅ | 见 `git log -1` |

## 2. 关键实现

### 2.1 资源打包（仅 macOS 叠加配置）

`src-tauri/tauri.macos.conf.json` 使用 **map 形式** `bundle.resources`：

```json
"resources": {
  "../sidecar/ocr_worker.py": "sidecar/ocr_worker.py",
  "../sidecar/formula_worker.py": "sidecar/formula_worker.py",
  "../sidecar/requirements.txt": "sidecar/requirements.txt",
  "../sidecar/models": "sidecar/models"
}
```

map 形式会把目标路径重映射，因此产物是 `Resources/sidecar/...` 而不是 `Resources/_up_/sidecar/...`；Rust 侧仍同时兼容两种布局。`tauri.conf.json`（Windows）未改动。

### 2.2 路径解析与外部运行时

| 项 | 逻辑 |
| --- | --- |
| `resolve_root(app)` | `SCANSCAN_HOME`（校验 `sidecar/ocr_worker.py`）→ `resource_dir` → `resource_dir/_up_` → 可执行文件祖先 → 编译期 `CARGO_MANIFEST_DIR` |
| OCR 解释器（macOS） | `SCANSCAN_OCR_PYTHON` → `<root>/sidecar/.venv/bin/python3` → `~/.scanscan/sidecar-venv/bin/python3` |
| OCR 解释器（Windows） | 仍为 `<root>/sidecar/.venv/Scripts/python.exe`，逐字节保持 |
| TexTeller 根目录（macOS） | 原有仓库相对布局 + `$HOME/Desktop/Code/Python/TexTeller`、`$HOME/Code/...`、`$HOME/Projects/...`、`$HOME/TexTeller` |

外部运行时准备（一次性）：

```bash
mkdir -p ~/.scanscan && cp -a sidecar/.venv ~/.scanscan/sidecar-venv
```

## 3. 验证证据

```text
# TexTeller 终端冒烟
MODEL_LOAD_SECONDS 8.21
DEVICE mps INFER_SECONDS 5.12
LATEX \[\int_{- \infty}^{ \infty}e^{-x^{2}}dx= \sqrt{ \pi}, \sum_{n=1}^{ \infty} \frac{1}{n^{2}}= \frac{ \pi^{2}}{6}\]
SMOKE_RESULT PASS

# TexTeller Web UI
HTTP_STATUS=200
ORPHANS=0
PORT_LISTEN=0

# ScanScan 独立运行（仓库 sidecar 已改名为 sidecar.bak）
98189 ~/.scanscan/sidecar-venv/bin/python3 -u /Applications/ScanScan.app/Contents/Resources/sidecar/ocr_worker.py
98190 ...Python -u /Applications/ScanScan.app/Contents/Resources/sidecar/formula_worker.py
[RapidTable] Using /Applications/ScanScan.app/Contents/Resources/sidecar/models/slanet-plus.onnx
TEXT_RESULT: PASS            # 全局热键 → 剪贴板「星野科技有限公司・采购验收单…」
表格：5 行 × 4 列，763 ms     # 单元格全对
公式：MPS · TexTeller，9134 ms # LaTeX 与 KaTeX 预览正确
```

## 4. 已知限制

1. **Python 运行时仍是外部依赖**：`~/.scanscan/sidecar-venv` 与 TexTeller venv/HF 缓存不在包内；换机需重新准备（可用 `SCANSCAN_OCR_PYTHON` / 设置覆盖）。
2. **资源是构建快照**：修改 `sidecar/*.py` 后必须重新构建并覆盖 `/Applications/ScanScan.app` 才生效。
3. **外部 venv 不是可移植 venv**：其 `bin/python3` 指向本机 uv CPython，仅同机可用；换机请用 `uv venv` 重建。
4. **已保存的设置会覆盖默认探测**：`settings.json` 一旦写入绝对路径（用户改过任意设置），仓库改名后需清空该文件或在设置中重选解释器。
4. **ad-hoc 签名**：本机可用，跨机分发需 Developer ID + 公证。
5. **Windows 未实机复编**：仍以「配置/源码未改动 + 只读审计」保证。

## 5. 回滚方式

```bash
# ScanScan
git revert <本次提交哈希>
# 或仅回滚本轮
git checkout 76795fe -- src-tauri/tauri.macos.conf.json src-tauri/src/lib.rs src-tauri/src/settings.rs
# TexTeller（非 Git 仓库）：清理项均为可再生成的缓存/日志，无需回滚
```

回滚后 `.app` 会重新依赖 checkout 的 `sidecar/`，功能不受影响。
