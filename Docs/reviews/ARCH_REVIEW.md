# ScanScan 独立架构 / 代码审查报告

> 历史复审快照（2026-12-02）：文中部分问题已在后续提交修复（如单实例、worker 超时、Windows 本地化等）；当前状态请以 `README.md`、`AGENTS.md` 与 `File_Scan.md` 为准。

- 报告 ID：T004（替代 T002 Codex 审查；Codex provider HTTP 403 不可用）
- 审查角色：独立 reviewer（只读审查，未修改任何源码；仓库中仅新增本文件）
- 审查日期：2026-12-02 18:20–18:45（Asia/Shanghai）
- 审查方法：逐文件静态阅读 + 运行证据核对（构建产物、E2E 截图、worker 日志、`%APPDATA%` 目录、Win32 进程树）。

## 0. 审查基线与证据

审查期间仓库仍在被编辑（README/AGENTS/UI 无障碍在 18:35–18:41 仍在更新）。本报告引用的**后端**文件在 18:16–18:30 定型、**前端**行号以 18:41 版本为准。基线（SHA-256 前 12 位 + mtime）：

| 文件 | sha256 | mtime |
| --- | --- | --- |
| `src-tauri/src/workers.rs` | `95C380428828` | 18:16:28 |
| `src-tauri/src/images.rs` | `27BC47917E9A` | 18:11:05 |
| `src-tauri/src/commands.rs` | `A82233AA0865` | 18:22:41 |
| `src-tauri/src/settings.rs` | `2575E730154A` | 18:24:43 |
| `src-tauri/src/native_ocr.rs` | `24FB24DBBB51` | 18:24:43 |
| `src-tauri/src/toast.rs` | `551B2AAFC248` | 18:30:43 |
| `src-tauri/src/lib.rs` | `9507304B3292` | 18:30:43 |
| `src-tauri/tauri.conf.json` | `EABCBD004080` | 18:09:20 |
| `src-tauri/capabilities/default.json` | `E164C0BCAF6F` | 18:09:20 |
| `src-tauri/Cargo.toml` | `727DA5D40867` | 18:23:38 |
| `sidecar/ocr_worker.py` | `AE02D183252B` | 18:19:40 |
| `sidecar/formula_worker.py` | `5E4246459D88` | 18:06:31 |
| `sidecar/setup_sidecar.ps1` | `2A17F569D0B0` | 18:20:13 |
| `src/App.tsx` | `68BAA8BD99F5` | 18:41:00 |
| `src/components/ResultPane.tsx` | `1958B176B808` | 18:41:00 |
| `src/components/SettingsDrawer.tsx` | `1885D0C8B26B` | 18:41:23 |
| `docs/DESIGN.md` | `F8131AF39625` | 18:25:16 |

已核实的运行证据：

- `src-tauri/target/debug/scanscan.exe`（18:32:56）与 `src-tauri/target/release/scanscan.exe`（18:37:55，6.5 MB，已 strip）存在；无 `bundle/` 目录（`bundle.active=false`）。
- 历史截图证据（`screenshots/ui-table-result.png`、`screenshots/ui-formula-result.png`、`screenshots/clipboard-result.txt`）：5×4 表格识别成功，448 ms，界面显示“服务就绪”；LaTeX + KaTeX 预览，GPU·CUDA，2015 ms；文本 OCR 结果匹配样例（星野/采购/验收）。说明三条主链路在当时的本机已跑通；这些截图已随仓库最小化清理移除。
- `%APPDATA%\com.scanscan.desktop\` 只有 `logs/`（`ocr-worker.log`、`formula-worker.log`），没有 `settings.json`：设置从未被保存过（“设置持久化”未验证）。
- 进程树（18:31 实测）：`scanscan.exe`(19376) 的 worker 是**两级 python**：OCR 为 `sidecar\.venv\Scripts\python.exe`(23472) → 同命令行 python(18140)；公式为 `TexTeller\.venv\Scripts\python.exe`(18348) → 同命令行 python(12116)。
- 全仓库 grep `timeout|recv_timeout|RunEvent|on_exit|ExitRequested|single_instance|window-state` 无命中（src-tauri/src）。

## 1. 结论（Verdict）

**有条件通过（架构方向成立，工程健壮性未达交付线）。**

- 架构选型（Tauri 2 + Rust 进程管理 + 长驻 Python JSONL sidecar、图片走内存 UUID + ASCII 临时文件、Rust 侧自动复制/Toast、Windows OCR + RapidOCR 双引擎）与 DESIGN.md 一致，本机端到端已验证可用；没有发现会否定该架构的结构性问题。
- 但有 **2 个 Critical 级生命周期缺陷**：worker 调用/启动完全没有超时，且 worker 互斥锁会被同步命令（`restart_workers`/`update_settings` on 主线程）争抢。一旦 Python 卡住或模型加载慢，应用会整体冻结、托盘也无法操作，只能任务管理器结束——与 DESIGN §6“never a frozen UI”、验收 §6“worker 可恢复”直接冲突。
- **4 个 High 级问题**涉及数据正确性（前端识别竞态、剪贴板覆盖）、恢复能力（错误状态永不回退）、离线可分发性（sidecar/模型/venv 未打包、setup 脚本 venv 路径错误）。
- 建议：**先修 C1+C2，再修 H1+H2**，然后复审；H3/H4 与 4 个 Medium 在 v1.1 前完成。当前状态可做本机演示，不建议对外宣告“v1 完成”。

## 2. Top 10 问题（按严重度）

### C1 · Critical · Worker 启动与调用都没有超时，一次卡死 = 应用级冻结

- **位置**：`src-tauri/src/workers.rs:82-115`（等待 `ready` 的读循环）、`src-tauri/src/workers.rs:140-166`（等待响应、`read_line` 阻塞）、`src-tauri/src/workers.rs:331-349`（`call` 全程持 `ocr_worker`/`formula_worker` 互斥锁）。
- **事实**：`Worker::start` 与 `Worker::call` 都是阻塞 `BufRead::read_line`，没有任何 deadline/超时；`alive()` 只在事后 `try_wait`。全仓库无 timeout 实现（已 grep 确认）。
- **为什么重要**：ONNXRuntime / CUDA / OpenCV 在坏图、驱动异常、显存不足、模型半加载时会长时间甚至永久阻塞。此时 `call` 一直持有 worker 锁：所有后续识别排队、前端 `busy` 永远不清（`src/App.tsx:150-171` 的 finally 也等不到）、热键线程越积越多；随后 `restart_workers`/`update_settings` 会因为抢锁把主线程也挂住（见 C2）。用户唯一的恢复手段是杀进程，等于 DESIGN §6 与验收 §6 双双失守。
- **最小修复**：给启动和调用加超时。最省事：`call` 里用独立读线程 + `mpsc::recv_timeout(deadline)`，超时后 `kill()` 进程树并把 worker 置 `None`、返回可重试错误；或在 `ensure` 中把启动等待设为 30–60 s（TexTeller 实测 7–10 s），超时视为启动失败。注意超时分支必须先释放/丢弃锁再 kill。

### C2 · Critical · 同步命令在主线程抢 worker 锁，模型加载/识别/重启时 UI 与托盘冻结

- **位置**：`src-tauri/src/commands.rs:335-372`（`update_settings` 在 `paths_changed` 时调 `workers::reset`）、`src-tauri/src/commands.rs:395-400`（`restart_workers` → `reset`）、`src-tauri/src/workers.rs:257-272`（`ensure` 持锁执行 `start_worker_from`）、`src-tauri/src/workers.rs:315-329`（`reset` 阻塞等同一把锁）。
- **事实**：这些命令都没有 `async`；Tauri 2 命令宏对 `ExecutionContext::Blocking` 在主线程执行（宏文档明确“async 选项用于避免阻塞主线程”）。`ensure` 在持有 `OCR`/`Formula` 互斥锁的情况下 `spawn` Python 并等待 `ready`（TexTeller 7–10 s，AGENTS.md §8.4 亦记录）；`reset` 必须等这把锁。启动时的 `warm_async`（`src-tauri/src/lib.rs:208-213`）同样在持锁 spawn。
- **为什么重要**：用户在“启动预热 / 一次识别 / 首次公式加载”期间，只要点“重启 Worker”、或在设置里改路径（`onBlur` 自动保存触发 `update_settings`），主线程就会阻塞数秒；若同时命中 C1 的卡死，主线程永久阻塞，窗口不重绘、点击无响应，托盘菜单事件（主线程分发）也处理不了。DESIGN §6 的“Loading state ... never a frozen UI”被直接违反。
- **最小修复**：① `restart_workers` / `update_settings` / `warm_*` 改为 `#[tauri::command(async)]` 或只投递消息给后台 worker 管理线程；② `ensure` 的 spawn 阶段不持锁（引入 `Starting` 状态或 `OnceLock<Worker>`，锁内只做状态判断，锁外启动，成功后再加锁安装）；③ `reset` 用 `try_lock`，抢不到则打“待重启”标记，由当前持锁者完成后执行。

### H1 · High · 前端识别没有请求身份/取消：换图或换模式后旧结果写进新状态（并自动复制错误文本）

- **位置**：`src/App.tsx:40`（单一 `busy: Mode | null`）、`src/App.tsx:113-120`（`applyImage` 只清结果）、`src/App.tsx:150-171`（`recognize` 发出后无请求 ID、返回后直接 `setTextResult/setFormulaResult/setTableResult`）、`src/App.tsx:282`（`busy={busy === mode}`）、`src/components/ModeRail.tsx:44`（模式按钮无 disabled）。
- **事实**：`recognize` 只在发起时读 `imageRef.current.id`，`await` 返回后没有任何“当前图/当前模式是否还是它”的校验；结果也没有 imageId 标记。`busy` 只记录模式，不记录图片。
- **为什么重要**：RapidOCR 0.6–3.1 s、公式约 2 s。用户在这段时间粘贴新图（粘贴/拖放均可用）或切换模式：旧图结果会显示在新图下，而且 `src-tauri/src/commands.rs:163-175` 已把旧图文本**写进剪贴板**；切到另一模式时按钮看似可点但 `busyRef` 会静默拦截，没有反馈。属于“数据错配 + 静默失败”，直接影响验收 §2/§5 与信任。
- **最小修复**：请求带 `requestId`（ref 递增）+ `imageId`；响应回来先校验 `requestId === latest.current`、`imageId === imageRef.current.id`，不匹配则丢弃；`busy` 改为 `{imageId, mode}` 或至少把 `switchMode` 期间的按钮显示为“识别中/不可用”；模式切换时若同模式有在途请求，需给出状态提示。

### H2 · High · 自动复制会覆盖用户在识别期间新复制的内容；连按热键结果乱序

- **位置**：`src-tauri/src/commands.rs:163-175`（识别成功后无条件 `images::set_clipboard_text`）、`src-tauri/src/commands.rs:465-488`（热键每次触发一个新 `std::thread`）、`src-tauri/src/images.rs:92-102`（读剪贴板图片）与 `104-109`（写文本）之间没有任何剪贴板序列号校验。
- **事实**：读图与写回相隔一次完整 OCR（0.6–3 s）；热键线程之间没有 single-flight，worker 锁保证串行但不保证完成顺序与触发顺序一致。
- **为什么重要**：用户按热键后继续复制别的内容，OCR 完成会把新内容覆盖掉（用户数据丢失）；快速连按两次热键，最终剪贴板可能是较早那张图的结果。`force_copy=true`（`commands.rs:478`）让热键路径不受“自动复制”开关约束，进一步放大影响面。
- **最小修复**：`read_clipboard_image` 时记录 `GetClipboardSequenceNumber()`，写回前再取一次，不一致则跳过自动复制（返回 `copied:false`，toast 提示“剪贴板已变化，未覆盖”）；热键入口加原子标志/互斥（已有任务在跑则忽略后续触发或合并）。

### H3 · High · Worker 健康判定与恢复不可靠：错误状态永久残留、`alive()` 只看直接子进程、卡死不会自愈

- **位置**：`src-tauri/src/workers.rs:118-120`（`alive()` 用 `child.try_wait()`）、`src-tauri/src/workers.rs:331-349`（任何 Err 都 `set_status(error)`；只有 `!worker.alive()` 才丢弃）、`src-tauri/src/workers.rs:345-348`、`src-tauri/src/components/TitleBar.tsx:5-10`（error → “服务异常”）。
- **事实**：① 成功响应后没有任何代码把 `runtime.ocr/formula` 恢复为 `ready`；`ensure` 在 `alive()==true` 时直接返回（`workers.rs:260-266`），所以一次失败（例如表格引擎不可用、一次超时、一次图片错误）就会让状态永久停在 error。② 实测 worker 是两级 python 进程（`Scripts\python.exe` 启动器 → 实际解释器）；`Child::kill()` 只 TerminateProcess 直接子进程，`alive()` 也只观察直接子进程，表现为“孙进程死了/卡住而启动器还在”时永远不会 respawn；反之杀启动器也不保证实际解释器立即退出。③ 没有“连续失败 N 次主动重启”的机制。
- **为什么重要**：验收 §6 明确要求“killing the worker recovers on next request”。当前只要失败形态不是“直接子进程退出”，就不会恢复；而“服务异常”红点会一直显示，误导用户。
- **最小修复**：① `call` 成功时 `set_status(ready)`；② 记录失败计数/最后失败时间，连续 N 次失败或超时即 kill+respawn；③ Windows 用 Job Object（`CreateJobObject` + `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` + `AssignProcessToJobObject`）管理整棵 worker 进程树，kill 与退出统一走 Job；④ `alive()` 结合 `ping` 健康检查（`workers.rs` 已支持 `ping` op）。

### H4 · High · 离线可运行/可分发性缺口：sidecar、模型、venv 未打包；`setup_sidecar.ps1` 的 venv 路径还是错的

- **位置**：`src-tauri/tauri.conf.json:49-63`（`bundle.active=false`，无 `resources`/`externalBin`）、`src-tauri/src/lib.rs:54-72`（`resolve_root` 最终回退 `env!("CARGO_MANIFEST_DIR")` 编译期路径；并接受 `SCANSCAN_HOME`）、`src-tauri/src/settings.rs:40-71`（默认 venv/model 基于源码树相对路径，TexTeller 回退写死 `D:\Code\Project\Python\TexTeller`）、`sidecar/setup_sidecar.ps1:8-15`（`$Root=Split-Path -Parent $PSScriptRoot` 后 `$Venv=Join-Path $Root ".venv"` → 生成 `ScanScan\.venv`，而应用默认 `sidecar\.venv`；`$PythonLauncher` 形参未被使用，第 15 行写死 `py -3.13`）。
- **事实**：仓库根不存在 `.venv`、`sidecar/.venv` 存在（实测），说明 setup 脚本从未在干净 clone 上跑通；`sidecar/models/slanet-plus.onnx`（7.4 MB）不在任何 bundle 配置中；release 产物只有 `target/release/scanscan.exe`（18:37:55），无 `bundle/`；公式 venv/model 完全在仓库之外。
- **为什么重要**：把 exe 复制到源码树之外启动时，`resolve_root` 找不到 `sidecar`，会回退到编译机器路径，worker 启动失败（页面会看到“找不到 worker 脚本”）；即使保留源码树，换机器/离线机器按 README 跑 setup 也会把 venv 建错位置。RapidTable 在模型缺失时会联网下载（AGENTS.md §5 已声明必须随包），直接破坏“全程离线”。DESIGN 的非目标只推迟了 MSI 安装包，没有推迟“离线可用”。
- **最小修复**：① 修 `setup_sidecar.ps1`：`$Venv = Join-Path $PSScriptRoot ".venv"`、使用 `$PythonLauncher`、`$Root` 仅用于拼 `$PSScriptRoot` 上级；② `tauri.conf.json` 增加 `bundle.resources`（`sidecar/ocr_worker.py`、`formula_worker.py`、`models/*`）并在 `resolve_root` 优先用 `app.path().resource_dir()`；③ release 下忽略 `SCANSCAN_HOME` 或仅 debug 生效；④ README 明示公式后端依赖本机 TexTeller 环境。

### M1 · Medium · 图片仓库上限 8 张且按 HashMap 任意淘汰，可能淘汰当前正在用的图

- **位置**：`src-tauri/src/images.rs:61-67`（`if map.len() >= 8 { map.keys().next() }`；`HashMap` 迭代顺序随机）、`src-tauri/src/images.rs:76-81`（`get` 失败提示“图片已失效，请重新粘贴”）。
- **为什么重要**：热键每次触发都会 insert（`commands.rs:469`）。用户贴图 A 后在主窗口识别，再用热键识别 7 次（或连续拖入多张图），第 9 次 insert 可能恰好淘汰 A → 主窗口再点识别报“图片已失效”。这是随机失败，难以解释和复现。
- **最小修复**：改为插入序 LRU（`VecDeque<String>` + `HashMap`），或在淘汰时跳过当前 UI 活跃 imageId（`AppState` 记录最近 load 的 id）；顺便把上限提到 32。

### M2 · Medium · 设置保存/重启语义：按键写盘、并发 last-write-wins、失败不回滚、关闭 preload 不停 worker

- **位置**：`src/App.tsx:173-187`（`patchSettings` 无串行化；``setSettings(saved)`` 可能用旧响应覆盖新状态）、`src/components/SettingsDrawer.tsx:142-148`（分隔符 `onChange` 逐键保存）、`src/components/SettingsDrawer.tsx:165-188`（路径 onBlur 提交）、`src-tauri/src/commands.rs:335-372`（`update_settings` 的 reset 语义）、`src-tauri/src/settings.rs:100-109`（每次写临时文件+rename）。
- **事实**：每次按键都发 `update_settings` 并写盘；多个 in-flight 请求返回顺序不定；保存失败只 `setError`，本地 state 不回滚；`preload_formula` 从 true→false 只有“false→true 时 warm”分支（`commands.rs:368-370`），没有停止已加载公式 worker 的逻辑；`paths_changed` 时 `reset` 会强杀在途识别，其错误随后以“识别失败”弹在 UI。
- **最小修复**：前端 debounce 300 ms 只发最新值、或串行化 patch 队列；后端返回 revision 做 CAS；保存失败重新 `get_settings()` 回填；`preload_formula` 关闭时 `reset(Formula)`；路径变更若 worker 忙则延迟重启。

### M3 · Medium · 大图粘贴在主线程做解码 + 两次 PNG 编码，粘贴/拖放会卡 UI

- **位置**：`src-tauri/src/commands.rs:39-43`（`load_clipboard_image` 是无 `async` 的同步 command）、`src-tauri/src/images.rs:37-74`（`load_from_memory` → `to_rgba8` → `encode_png` 全尺寸 → 可能 resize → 再 `encode_png` → base64）；`src-tauri/src/commands.rs:58-60`（`pick_image` 在 async runtime 线程上做同样的重活）。
- **为什么重要**：4K 截图约 830 万像素，PNG 编码 + base64（debug 构建尤甚）可达数百 ms 到秒级；同步命令在主线程执行 → 粘贴时窗口无响应。粘贴和拖放是三条主输入路径中的两条，违背 DESIGN §6“never a frozen UI”。
- **最小修复**：`load_clipboard_image` 改 `#[tauri::command(async)]` + 全流程 `spawn_blocking`；预览只生成缩略图（例如长边 1400 的 JPEG/PNG，不保留全尺寸 base64）；必要时设置最大边长并在前端提示。

### M4 · Medium · 信任边界/安全面：CSP 残留 dev 源、任意路径读取、settings 里的 python 路径直接执行、`SCANSCAN_HOME` 可注入脚本

- **位置**：`src-tauri/tauri.conf.json:46`（生产 CSP 的 `connect-src` 仍含 `ws://127.0.0.1:1420` / `http://127.0.0.1:1420`）、`src-tauri/src/commands.rs:63-71`（`load_image_path(path)` 接受任意路径并解码为图片 data URL 返回 JS）、`src-tauri/src/workers.rs:39-71` + `src-tauri/src/settings.rs:16-21`（`Command::new(settings.ocr_python/formula_python)`，路径来自用户可写 settings.json）、`src-tauri/src/lib.rs:54-60`（release 下也接受 `SCANSCAN_HOME`，指向任意 `sidecar/ocr_worker.py` 并在启动时执行）。
- **为什么重要**：本机安全边界内，这是“一次配置篡改/一次注入即任意二进制执行、任意文件读取”的链路。CSP 中保留 1420 让渲染进程可连接本机该端口（配合任何潜在注入可外泄）；KaTeX 默认 `trust=false` 已阻断常见 XSS，但不能因此保留 dev 源。`capabilities/default.json` 还让 `toast` 窗口与 `main` 共享同一套窗口权限（前端实际只用 Rust 命令，窗口权限大部分用不到）。
- **最小修复**：为生产构建使用独立 CSP（Tauri 的 `devCsp` 与 `csp` 分开，去掉 127.0.0.1:1420）；`load_image_path` 限制扩展名/大小并记录路径；`SCANSCAN_HOME` 仅 `#[cfg(debug_assertions)]`；校验 python 路径（存在且为 `python.exe`/`py.exe`）；capabilities 拆分 main/toast 的最小权限集；补 `tauri-plugin-single-instance`（见次级发现）。

## 3. 次级发现（不计入 Top 10，但建议登记）

- **Toast（位置/时序/焦点）**：位置只读主显示器工作区（`src-tauri/src/toast.rs:22-34`、`57-65` 的 `SPI_GETWORKAREA`）→ 主窗口在副屏时仍弹主屏右下；Rust 3450 ms 隐藏（`toast.rs:86-96`）与前端 3130 ms `toast_hide`（`src/toast.tsx:62-72`）是两套权威；`window.emit`（`toast.rs:75`）发生在 `show()` 前，若 toast webview 尚未加载（启动早期）事件会丢，窗口显示空白；`toast.rs:73` 每次 show 前用 `SetWindowLongPtrW` 补 `WS_EX_NOACTIVATE`，并用 `SetForegroundWindow` 恢复前台（`toast.rs:78-84`，返回值被忽略、可能被系统拒绝）。更稳的做法是配置 `"focusable": false`（tao 会在 `window_state.rs` 里直接加 `WS_EX_NOACTIVATE`），而不是每次运行时打补丁；并用 `devCsp` 之外的方式固定 toast 跟随当前显示器。
- **退出清理**：托盘退出/`quit_app` 直接 `app.exit(0)`（`src-tauri/src/lib.rs:95`、`src-tauri/src/commands.rs:436-439`），没有 `RunEvent::Exit`/Job Object 兜底；worker 依赖 stdin EOF 自行退出，模型推理中退出会留下逗留进程与显存占用；`panic = "abort"`（`src-tauri/Cargo.toml:42`）会让任意 Rust panic 直接终止应用（无 catch_unwind 机会）。
- **单实例**：未引入 `tauri-plugin-single-instance`（Cargo.toml 无该依赖）。二次启动会出现两套托盘、两套 worker/显存占用；第二个实例的全局热键注册失败只落一条 warning（`lib.rs:203-206`），且两个实例会互抢剪贴板。
- **native OCR**：仅限制单边 ≤ 10000（`src-tauri/src/native_ocr.rs:69-71`），但随后 RGBA + BGRA 两份缓冲（约 8 B/px）叠加解码，10000² 峰值可 >1.2 GB，可能 OOM；语言固定 zh 优先（`native_ocr.rs:25-47`），无设置项，英文/德文质量不可控（DESIGN §2 已承认 Windows OCR 是 opt-in，但未暴露语言选择）。
- **临时文件**：`%TEMP%` 非 ASCII 时回退 `C:\ProgramData\ScanScan\tmp`（`src-tauri/src/workers.rs:355-358`），与 DESIGN §4 的 `%TEMP%\scanscan` 不一致；`remove_file` 忽略错误（`workers.rs:363`）且无启动清理，异常退出会留缓存文件。
- **日志**：worker 日志无轮转/大小上限（`sidecar/ocr_worker.py:26-32`、`formula_worker.py:21-27`）；实测一次启动后 `formula-worker.log` 已 17 KB（打印完整 config），长期会增长。
- **状态显示**：`runtime.warnings` 只增不清（`src-tauri/src/workers.rs:218-227`），修好热键/OCR 后旧警告仍在设置面板；`update_settings`/`reset` 不清 warnings。
- **RapidTable 集成脆弱点**：`sidecar/ocr_worker.py:151-162` 依赖 `table_engine.cfg.use_ocr = True` 与 `table_engine.ocr_engine` 两个非公开字段；当前 `rapid-table 3.0.2` 的 `__call__` 确实在运行时读 `self.cfg.use_ocr`、`get_ocr_results` 用 `self.ocr_engine`（已核对 site-packages 源码，当前有效），但升级版本可能静默失效，建议 worker 启动后自检一次 table（用 `ping`+小图）。
- **文本行排序**：`sort_lines` 固定 12 px 行聚类（`sidecar/ocr_worker.py:126-136`），高分屏/大字号截图会把不同行合并；建议按框高自适应。
- **UI 小缺陷**：`ResultPane.tsx:125-132` 复制失败也会 `setCopied(true)`（`onCopy` 内部吞错，`App.tsx:200-206`）；`ResultPane.tsx:208-210` 的“重试”对导出/复制错误也重跑识别；`App.tsx:284` 传入的 `warning={null}` 与 `ResultPane.tsx:47` 的 `warning` 都是死 prop（真实 warning 走 `textResult.warning`）。
- **契约偏差**：DESIGN §5 列出的 `toast_show` 命令与 `worker:status` 事件在代码中不存在（实际为 `notify`/`toast_hide`，且无 worker:status 事件）；DESIGN §5 写 `%APPDATA%\ScanScan\settings.json`，实际为 `%APPDATA%\com.scanscan.desktop\settings.json`（实测目录存在；AGENTS.md 已写对，DESIGN 未同步）；DESIGN §6 要求“remembers size/position”，未实现（无 window-state 插件）；DESIGN §7 提到的 `File_Scan.md` 当前不存在（README/AGENTS 已在 18:35 补齐）。

## 4. 缺失的验证清单

1. **版本基线**：`git log` 为空、全部文件 untracked，无法把审查/验收绑定到 commit。建议先做 initial commit，并用 commit hash 标记本次验收基线（本报告用哈希表替代）。
2. **超时/崩溃路径（最高优先）**：worker 卡死（注入 sleep / 断点）、直接子进程被杀 vs 实际解释器被杀、错误 python 路径、模型目录缺失、WSL 式半启动——各跑一次，断言 UI 不冻结、状态能自愈。当前无任何自动化用例覆盖这些路径。
3. **并发/竞态**：识别中换图、识别中切模式、识别中改设置路径、连按热键 3 次；记录 UI 结果与剪贴板最终值。按当前代码，H1/H2 预期可复现。
4. **剪贴板边界**：识别期间用户复制新文本（H2）；剪贴板被其它进程占用（arboard 报 `ClipboardOccupied`）；从资源管理器复制“文件”（CF_HDROP）时热键的报错文案是否友好。
5. **干净机器/离线启动**：把 `target/release/scanscan.exe`（18:37:55）放到源码树外目录启动，确认 `resolve_root`/资源缺失时的表现；`bundle.active=false` 下确认 `tauri build` 产物与 DESIGN §8.1 的“produces scanscan.exe / no console”一致；首次启动是否产生任何网络请求。
6. **构建门禁留档**：在最终快照上重跑 `cargo check`、`cargo test --lib native_ocr`、`npm run build`，保存日志（本次只确认 debug/release 产物存在、TypeScript 侧 `dist` 已产出，未重跑）。native OCR 测试依赖本机语言包，需标注为“本机测试”，不可当 CI 门禁。
7. **端到端断言**：`scripts/e2e_smoke.ps1`、`scripts/e2e_modes.ps1` 依赖 SendKeys/PrintWindow/固定 sleep，目前靠人工看截图；缺 toast 恰好 3 s（进度条在隐藏前完成）、`autoCopy` 开关关闭时不复制、双击/拖放、公式第二次调用更快等断言。
8. **退出清理**：托盘退出 / Stop-Process 后检查 `python.exe` 与 `nvidia-smi` 显存是否回落；worker 重启期间窗口是否可交互、托盘是否可点。
9. **设置持久化**：修改设置→重启→核对 `%APPDATA%\com.scanscan.desktop\settings.json`（实测该目录只有 logs，说明此项从未验证）；另测损坏 JSON、缺字段、旧字段。
10. **DPI/多显示器/焦点**：125%/150% 缩放、副屏、全屏应用前台时 toast 位置与是否抢焦点（需在前台应用里打字验证，不能只看 app 自身）；`prefers-reduced-motion` 下进度条仍在 3 s 完成。
11. **环境边界**：非 ASCII `%TEMP%`（中文用户名）、10000 px 大图、`SCANSCAN_HOME` 覆盖、二次启动实例、Alt+Shift+O 被其它应用占用。
12. **文档一致性**：按 DESIGN §5 的命令/事件表逐项核对（`toast_show`、`worker:status`、settings 路径、窗口状态持久化、§7 文件清单）。

## 5. 修复顺序建议

1. **C1 + C2**：worker 超时 + 不持锁 spawn + async 命令。这是最小改动、收益最大的一组，直接消除“应用整体冻结”类事故。
2. **H1 + H2**：前端请求身份/取消 + 剪贴板序列号校验。保证数据正确性，避免自动复制错内容。
3. **H3**：状态恢复 + 失败 N 次重启 + Job Object 进程树管理（同时覆盖退出清理）。
4. **H4**：修 `setup_sidecar.ps1`、补 `resources`、resolve_root 用 `resource_dir()`。
5. **M1–M4**；6. 次级项随迭代清理。

---

说明：本报告为只读审查结论，未修改任何源码；仅新增 `docs/reviews/ARCH_REVIEW.md`。审查期间仓库持续被编辑（README/AGENTS/UI a11y 在 18:35–18:41 仍有改动），若代码在 18:45 后继续变化，请以 `file:line` + 哈希表自行复核。