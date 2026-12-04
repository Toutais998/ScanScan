# Next_Step · 后续工作建议

> 本轮已完成原 P0 #1「sidecar 打包进 `.app`」。剩余项按优先级排列。

## P0 · 必须尽快处理

### 1. 代码签名与公证

- 现状：ad-hoc 签名（`codesign --sign -`），仅本机可用。
- 建议：Developer ID Application 证书 → `bundle.macOS.signingIdentity` → `notarytool` 公证 → `stapler`。

### 2. 外部运行时的一键准备脚本

- 现状：`~/.scanscan/sidecar-venv` 需手动 `cp -a`，TexTeller venv 需自行部署。
- 建议：新增 `scripts/setup_macos_runtime.sh`：创建 `~/.scanscan/sidecar-venv`（或用 `uv venv` 重建）、校验 TexTeller 路径与 HF 缓存、打印诊断结果。

## P1 · 体验与稳健性

### 3. 资源版本校验

- 现状：`Resources/sidecar` 是构建快照；若只替换 `.app` 未重建，脚本可能过期。
- 建议：构建时注入 `sidecar` 内容哈希（`build.rs` → `env!`），启动时与运行中的 worker 脚本比对并提示。

### 4. Windows 实机回归

- Windows 侧仍以「`tauri.conf.json` / `native_ocr.rs` / `Cargo.toml` 逐字节未改 + Win32 分支保留 + 只读审计」保证。
- 建议在 Windows 机器执行 `vcvars64` → `npm run tauri build` → `test_workers.py` → `e2e_smoke.ps1` → `e2e_modes.ps1`。

### 5. 双平台 CI

- GitHub Actions matrix：`windows-latest`（MSVC）+ `macos-latest`（arm64），跑 `npm run build`、`cargo check`、worker 冒烟。

### 6. 单实例与窗口状态

- 未引入 `tauri-plugin-single-instance` / `tauri-plugin-window-state`。

## P2 · 长期演进

### 7. TexTeller 仓库纳入 Git

- 当前非 Git 仓库，无法追踪文档与本地改动。建议 `git init` + `.gitignore`（`.venv/`、`__pycache__/`、`*.log`、`.DS_Store`）后首次提交（简体中文）。

### 8. 完整可移植打包

- 若要跨机分发：python-build-standalone 或 PyInstaller 打包 sidecar 运行时；TexTeller 模型随包或首次运行提示下载。

### 9. 文档持续同步

- 任何平台行为变化都要同步 `README.md` / `AGENTS.md` / `File_Scan.md` 与 `docs/handoff/`。
- 提交信息必须使用简体中文（`AGENTS.md` §12）。

## 复现本轮验收的最短路径

```bash
cd /Users/huzirui/Desktop/Code/ScanScan
mkdir -p ~/.scanscan && cp -a sidecar/.venv ~/.scanscan/sidecar-venv
CARGO_TARGET_DIR=/tmp/scanscan-target npm run tauri build -- --config src-tauri/tauri.macos.conf.json
codesign --force --deep --sign - /tmp/scanscan-target/release/bundle/macos/ScanScan.app
rm -rf /Applications/ScanScan.app && cp -R /tmp/scanscan-target/release/bundle/macos/ScanScan.app /Applications/
# 独立运行验证
mv sidecar sidecar.bak && open -a /Applications/ScanScan.app && mv sidecar.bak sidecar
```
