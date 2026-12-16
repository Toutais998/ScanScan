# Next_Step.md — 后续建议

## 1. 修复外部 TexTeller 公式环境（优先级最高）

当前 `$HOME/Desktop/Code/Python/TexTeller/.venv` 的 Python 符号链接指向已不存在的 `/opt/homebrew/opt/python@3.14/bin/python3.14`，且 venv 内 50,496 个文件携带 `com.apple.quarantine`，`torch` 动态库被 macOS 策略拒绝加载。建议：

1. 清除隔离属性：`xattr -dr com.apple.quarantine "$HOME/Desktop/Code/Python/TexTeller/.venv"`。
2. 将 `.venv/bin/python` 指向现有 Python 3.14（例如 `~/.local/share/uv/python/cpython-3.14.6-macos-aarch64-none/bin/python3.14`），或在确认不破坏 `texteller==1.0.2` / `transformers==4.47.0` 版本组合的前提下重建该 venv。
3. 验证公式冒烟：

```bash
printf '{"id":1,"op":"formula","image":"%s","beams":4}\n' \
  "$PWD/assets/samples/formula.png" | \
  "$HOME/Desktop/Code/Python/TexTeller/.venv/bin/python3" -u sidecar/formula_worker.py
```

期望 `ready` 中 `device=mps`，并在 15 秒内返回正确 LaTeX（含 `-\infty`）。

## 2. 补充自动化脚本与可复现性

- 将 README 中的 macOS 构建 → 复制外部 venv → `ditto` 安装 → `xattr`/`codesign` → 冒烟流程封装为 `scripts/macos/setup_and_deploy.sh`，减少手工步骤。
- 在 `scripts/make_icons.py` 中补充 `icon.icns` 生成逻辑，避免 `.icns` 无法由脚本重建。
- 考虑在 CI 或本地检查脚本中加入「根目录仅 3 个文档、无重型缓存、无 `Docs/` 冲突路径」断言。

## 3. 打包与分发

- 为 macOS 配置 Developer ID 签名、Hardened Runtime 与 notarytool 公证；当前 `/Applications/ScanScan.app` 仅为本地 ad-hoc 签名。
- 评估是否将 `sidecar/tools/headless_mcp.py` 纳入 `.app` 资源，或继续从仓库运行。
- 评估将 Python 运行时（PyInstaller/嵌入式 Python）随 `.app` 分发的可行性与体积影响。

## 4. Windows 回归验证

在 Windows 11 环境复跑（本次仅在 macOS 完成文档与清理变更）：

```powershell
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Test-ScanScan.ps1
pwsh -ExecutionPolicy Bypass -File .\scripts\windows\Test-PdfFlow.ps1
```

并确认真实桌面快捷方式哈希、单实例、热键、Toast 与 PDF 批次行为未受影响。

## 5. 文档与证据维护

- 如后续需要 UI 截图证据，可重新运行 E2E 脚本生成到已忽略的 `screenshots/`，不要提交图片。
- 视需要重写或归档 `Docs/DESIGN.md`、`Docs/research/OCR_RESEARCH.md`、`Docs/reviews/ARCH_REVIEW.md` 的历史快照内容，使其与当前 macOS/PDF/MCP 架构完全一致。
- 每轮 macOS 重建后同步更新 `Docs/HANDOFF_SUMMARY.md` 的磁盘占用与冒烟记录。
