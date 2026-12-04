# Next_Step · 后续工作建议

> 按优先级排列。P0 = 影响交付可用性，P1 = 体验与稳健性，P2 = 长期演进。
> 本轮已完成原 P0 #1「macOS 公式识别（TexTeller）」，其余项顺延。

## P0 · 必须尽快处理

### 1. sidecar / TexTeller 打包进 `.app`

- 现状：`.app` 通过编译期 `CARGO_MANIFEST_DIR` 反查本机 checkout 找 `sidecar/`，并依赖本机 `/Users/huzirui/Desktop/Code/Python/TexTeller` 与 `~/.cache/huggingface`。移动仓库或换机即失效。
- 建议：
  - 用 `bundle.resources` 把 `sidecar/`（含 `models/slanet-plus.onnx`）打进 `Contents/Resources`；
  - `resolve_root()` 增加 `app.path().resource_dir()` 候选；
  - TexTeller 模型改为随包或显式指向本地目录，避免依赖用户 HF 缓存；
  - Python 运行时改用 python-build-standalone，避免依赖系统/Homebrew Python。
- 迁移期兜底：`SCANSCAN_HOME` 环境变量指向 sidecar 根目录。

### 2. 代码签名与公证

- 现状：ad-hoc 签名（`codesign --sign -`），仅本机可用；其他机器会被 Gatekeeper 拦截。
- 建议：Developer ID Application 证书 → `bundle.macOS.signingIdentity` → `notarytool` 公证 → `stapler`。

## P1 · 体验与稳健性

### 3. Windows 实机回归

- 本轮 Windows 侧仅通过「`tauri.conf.json` / `native_ocr.rs` / `Cargo.toml` 未改 + Win32 分支保留 + 只读审计」保证。
- 建议在 Windows 机器执行：`vcvars64` → `npm run tauri build` → `test_workers.py` → `e2e_smoke.ps1` → `e2e_modes.ps1`，确认 `E2E RESULT: PASS`。

### 4. 双平台 CI

- GitHub Actions matrix：`windows-latest`（MSVC）+ `macos-latest`（arm64），至少跑 `npm run build`、`cargo check`、两边 worker 冒烟。
- 收益：防止平台专属改动再次污染公共依赖或默认路径。

### 5. 单实例与窗口状态

- 未引入 `tauri-plugin-single-instance`，多次 `open -a` 可能产生多实例（本轮调试已观察到）。
- 未引入 `tauri-plugin-window-state`，窗口位置不持久化。

### 6. macOS Toast 全屏 Space

- 现状：普通桌面可用；全屏 Space 下不显示（需 `NSPanel`）。

## P2 · 长期演进

### 7. 公式设备可配置化

- 当前设备覆盖依赖进程环境变量 `SCANSCAN_TEXTELLER_DEVICE`；可考虑在设置面板加下拉（自动 / MPS / CPU），写入 `settings.json` 并透传给 worker。

### 8. worker 协议集成测试

- 为 `workers.rs` 的 JSONL 协议补集成测试：启动 → ready → 请求/响应超时 → 崩溃重启，纳入 CI。

### 9. 文档持续同步

- 任何平台行为变化都要同步 `README.md` / `AGENTS.md` / `File_Scan.md` 与 `docs/handoff/`。
- 提交信息必须使用简体中文（`AGENTS.md` §12）。

## 复现本轮验收的最短路径

```bash
cd /Users/huzirui/Desktop/Code/ScanScan
npm run build
CARGO_TARGET_DIR=/tmp/scanscan-target cargo check --manifest-path src-tauri/Cargo.toml
# 公式 worker 冒烟（空模型目录 = HF 离线缓存，自动 MPS）
printf '{"id":1,"op":"formula","image":"%s","beams":4}\n' "$PWD/assets/samples/formula.png" | \
  SCANSCAN_TEXTELLER_MODEL= HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1 \
  /Users/huzirui/Desktop/Code/Python/TexTeller/.venv/bin/python -u sidecar/formula_worker.py
# 打包 / 安装
CARGO_TARGET_DIR=/tmp/scanscan-target npm run tauri build -- --config src-tauri/tauri.macos.conf.json
codesign --force --deep --sign - /tmp/scanscan-target/release/bundle/macos/ScanScan.app
rm -rf /Applications/ScanScan.app && cp -R /tmp/scanscan-target/release/bundle/macos/ScanScan.app /Applications/
open -a /Applications/ScanScan.app
```
