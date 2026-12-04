# Next_Step · 后续工作建议

> 按优先级排列。P0 = 影响可用性/交付，P1 = 体验与稳健性，P2 = 长期演进。

## P0 · 必须尽快处理

### 1. macOS 公式识别（TexTeller）

- 现状：macOS 未部署 TexTeller，公式标签页不可用；`preload_formula` 已默认关闭，不会误报「服务异常」。
- 建议：在 macOS 上单独建 TexTeller 环境（CPU/MPS），把路径填入设置：
  - `TexTeller Python`：`.../TexTeller/.venv/bin/python3`
  - `TexTeller 模型目录`：`.../TexTeller/hf_texteller`
- 注意：`formula_worker.py` 中仍有 CUDA/`device` 相关逻辑，macOS 需回退到 CPU 或 MPS 并验证 2–5 s/张的可用性。

### 2. sidecar 打包进 `.app`

- 现状：`.app` 通过编译期 `CARGO_MANIFEST_DIR` 反查本机仓库路径找 `sidecar/`；移动仓库或换机即失效。
- 建议：使用 `bundle.resources` 把 `sidecar/` 与模型打进 `Contents/Resources`，`resolve_root()` 增加 `resource_dir()` 候选；或引入便携 Python（python-build-standalone）+ 预装依赖。
- 迁移期兜底：用 `SCANSCAN_HOME` 环境变量指向 sidecar 所在根目录。

### 3. 代码签名与公证

- 现状：ad-hoc 签名（`codesign --sign -`），仅本机可用；其他机器会被 Gatekeeper 拦截。
- 建议：申请 Developer ID Application 证书 → `bundle.macOS.signingIdentity` → `notarytool` 公证 → staple。

## P1 · 体验与稳健性

### 4. macOS Toast 全屏 Space 支持

- 现状：普通桌面可用；全屏 Space 下不显示（`NSWindow` 无法跨 Space 浮于全屏之上）。
- 建议：若确有必要，引入 `tauri-nspanel` 或在 `toast.rs` 的 macOS 分支使用 `NSPanel` + `NSWindowStyleMaskNonactivatingPanel`；需评估新依赖与维护成本。

### 5. Windows 实机回归

- 本次在 macOS 上完成移植，Windows 侧仅通过源码/配置逐行比对与只读审计保证。
- 建议在 Windows 机器上执行一次完整验收：`vcvars64` → `npm run tauri build` → `test_workers.py` → `e2e_smoke.ps1` → `e2e_modes.ps1`，确认 `E2E RESULT: PASS`。

### 6. 双平台 CI

- 建议加 GitHub Actions matrix：`windows-latest`（MSVC）+ `macos-latest`（arm64），至少跑 `npm run build` 与 `cargo check`；macOS 上额外跑 worker 冒烟。
- 收益：防止后续改动再次把平台专属依赖写回公共 `[dependencies]`。

### 7. 单实例与窗口状态

- 现状：未引入 `tauri-plugin-single-instance`，`open -a` 多次可能产生多实例（本次调试中已观察到两个进程）。
- 建议：引入 `tauri-plugin-single-instance` + `tauri-plugin-window-state`，改善 macOS 体验。

## P2 · 长期演进

### 8. Oracle 化 worker 协议

- `workers.rs` 的 JSONL 协议目前靠约定，建议补集成测试（启动 worker → 发请求 → 断言 ready/响应超时/崩溃重启），在 CI 中跑。

### 9. 设置项平台化

- `preload_formula` 已平台化；后续 `text_engine` 也可在 macOS 上隐藏「本机 OCR」选项，避免用户选到不可用引擎（当前有自动回退，可用但不直观）。

### 10. 文档持续同步

- 任何平台行为变化都要同步 `README.md` / `AGENTS.md` / `File_Scan.md` 与本 `docs/handoff/`。
- 提交信息必须使用简体中文（见 `AGENTS.md` §12）。

## 复现本次验收的最短路径

```bash
cd /Users/huzirui/Desktop/Code/ScanScan
npm run build
CARGO_TARGET_DIR=/tmp/scanscan-target cargo check --manifest-path src-tauri/Cargo.toml
printf '{"id":1,"op":"text","image":"%s"}\n' "$PWD/assets/samples/text_zh.png" | sidecar/.venv/bin/python3 sidecar/ocr_worker.py
CARGO_TARGET_DIR=/tmp/scanscan-target npm run tauri build -- --config src-tauri/tauri.macos.conf.json
codesign --force --deep --sign - /tmp/scanscan-target/release/bundle/macos/ScanScan.app
rm -rf /Applications/ScanScan.app && cp -R /tmp/scanscan-target/release/bundle/macos/ScanScan.app /Applications/
open -a /Applications/ScanScan.app
```
