# CHANGED_FILES.md — 本次变更文件清单

本次提交仅涉及仓库清洁化、文档重组与 `.gitignore` 更新，**未修改任何业务源码、构建配置、锁文件、图标、样本或 Windows 脚本**。

## 修改（Modified）

| 文件 | 原因 |
| --- | --- |
| `.gitignore` | 将 `src-tauri/gen/schemas/` 扩为 `src-tauri/gen/`；新增本地代理目录（`.pi/`、`.claude/`、`.codex/`、`.cursor/`）、工具缓存（`.cache/`、`.turbo/`、`.eslintcache`、`.vite-temp/`、`*.pid`）与 `screenshots/` 忽略规则 |
| `README.md` | 重写为精简简体中文版：功能概览、环境要求、前端/sidecar 安装、macOS 构建与 `/Applications` 部署、Windows 构建、TexTeller/MCP 配置、清理与文档索引；移除失效截图与重复内容 |
| `AGENTS.md` | 重写为 100% 英文：更新 macOS 实测工具链/环境事实、`Docs/` 路径、构建与部署命令、清理后运行时约定、MCP 打包边界、感染隔离与损坏 venv 陷阱、UTF-8 PowerShell 规范；删除与 `File_Scan.md` 重复的完整目录树 |
| `File_Scan.md` | 重写为 100% 英文：仅保留架构总览、清理后的最小目录树、配置/入口与关键行号索引、构建部署产物；删除协作规则与历史变更日志 |
| `Docs/HANDOFF_SUMMARY.md` | 由 `docs/handoff/` 移至 `Docs/` 根目录并重写为本次 macOS 构建/部署/清理/文档同步的简体中文交接汇总（含磁盘对比、冒烟证据、熔断审计与风险） |
| `Docs/CHANGED_FILES.md` | 由 `docs/handoff/` 移入 `Docs/` 根目录并更新为本次变更清单 |
| `Docs/Next_Step.md` | 由 `docs/handoff/` 移入 `Docs/` 根目录并更新为后续建议步骤 |
| `Docs/DESIGN.md` | 目录随 `docs/` → `Docs/` 重命名；文件顶部补充历史设计基线说明 |
| `Docs/research/OCR_RESEARCH.md` | 目录随 `docs/` → `Docs/` 重命名；顶部补充历史调研快照说明 |
| `Docs/reviews/ARCH_REVIEW.md` | 目录随 `docs/` → `Docs/` 重命名；顶部补充历史复审快照说明 |

## 重命名 / 移动（Renamed）

| 原路径 | 新路径 |
| --- | --- |
| `docs/DESIGN.md` | `Docs/DESIGN.md` |
| `docs/research/OCR_RESEARCH.md` | `Docs/research/OCR_RESEARCH.md` |
| `docs/reviews/ARCH_REVIEW.md` | `Docs/reviews/ARCH_REVIEW.md` |
| `docs/handoff/HANDOFF_SUMMARY.md` | `Docs/HANDOFF_SUMMARY.md` |
| `docs/handoff/CHANGED_FILES.md` | `Docs/CHANGED_FILES.md` |
| `docs/handoff/Next_Step.md` | `Docs/Next_Step.md` |

## 新增 / 删除（Added / Deleted）

- 跟踪文件：无新增；无删除（`screenshots/*.png` 的删除来自同步的远端提交 `a10e82a`，不属于本次提交）。
- 非跟踪本地清理（不进入 Git）：
  - 删除 `node_modules/`、`dist/`、`sidecar/.venv/`、`src-tauri/gen/`、`.pi/`、空 `screenshots/`、`__pycache__/`、`.DS_Store`；
  - 删除 `.ai_handoff/` 中超过 7 天的旧交接包，仅保留重写后的 `.ai_handoff/INDEX.md`（英文，含强制遥测表头）。
- 仓库外环境（不进入 Git）：
  - 安装 Rust `1.100.1`（`~/.cargo`）、`uv 0.13.16`（`~/.local/bin/uv`）与 CPython `3.13.18`；
  - 生成 `~/.scanscan/sidecar-venv`（约 350 MB）作为 `/Applications/ScanScan.app` 的外部 Python 运行时；
  - 安装 `/Applications/ScanScan.app`（15.02 MiB，ad-hoc 签名，arm64）。
