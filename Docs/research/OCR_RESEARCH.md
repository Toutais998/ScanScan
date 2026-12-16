# 离线 OCR / 表格 / 公式选型调研（2026-12-02）

> 历史调研快照：当前实现以 RapidOCR 为默认文本引擎、Windows OCR 为可选快路径；最新架构与行为请以 `README.md`、`AGENTS.md` 和 `File_Scan.md` 为准。

> 星数取 GitHub API 当日值；速度为本机实测（Win11 / Ryzen 7 5800X / Python 3.13.15 / onnxruntime 1.32）或官方基准；「推断」= 未实测。

## 1. 候选对比

| 候选 | ★ | 许可 | 运行时 | 模型/体积 | CPU 速度与中文口碑 | 桌面集成分 | 结论 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Windows.Media.Ocr | 系统内置 | 随 Windows | WinRT | 0；需 zh-CN OCR 语言包 | 最快（推断）；无置信度，仅行/词+包围盒 | Rust `windows` crate 直调，无 Python | 默认快路径 |
| RapidOCR `rapidocr_onnxruntime` 1.2.3 | 8.7k | Apache-2.0 | Python+OnnxRuntime | wheel 11.8MB，PP-OCRv3 模型 13.1MB 内置 | 0.28–0.61s/1200×900（实测）；带分数 | 无首启下载；Py3.13 可装 | 兼容保留 |
| RapidOCR `rapidocr` 3.10.0 | 8.7k | Apache-2.0 | Python+OnnxRuntime | wheel 26MB，PP-OCRv6 small 30.3MB 内置 | 0.62s/图（首跑实测），分数≈0.98 | 支持 Py3.13，无首启下载 | 建议作高精度回退 |
| PaddleOCR | 93.6k | Apache-2.0 | PaddlePaddle | paddlepaddle 轮 99.9MB；v5 mobile det 4.5 / rec 15.7MB，首启下载 | 官方 1.37–1.75s/图；GPU v5 峰值 4.19GB | 依赖重、打包难 | 可选高精度组件 |
| Tesseract | 77.8k | Apache-2.0 | C++ | chi_sim best 12.5MB / fast 2.35MB | 中文复杂版面弱（口碑，推断） | 需 exe + tessdata | 不推荐 |
| EasyOCR | 30.2k | Apache-2.0 | PyTorch | torch 轮 120.9MB；权重首启下载 | CPU 慢（推断） | 体积大 | 不推荐 |
| Umi-OCR | 49.2k | MIT | PyQt + PaddleOCR-json | 整包发行版 | 中文好、离线 | GUI 应用，不可嵌入 | 仅参考 |
| Surya | 21.6k | 代码 Apache-2.0 / 模型 OpenRAIL-M | 689M VLM + vLLM/llama.cpp 服务 | GB 级权重 | H100 4.5 页/s；CPU 不实用（推断） | 需推理服务，许可受限 | 不推荐 |
| RapidTable 3.0.2 | 439 | Apache-2.0 | Python+OnnxRuntime | wheel 无模型；slanet-plus 7.4MB 首启下载 | 结构 0.06s、OCR 另计（实测） | 与 RapidOCR 同进程 | 表格默认 |
| PP-StructureV3 | 93.6k 同仓 | Apache-2.0 | PaddlePaddle | 方向 7MB + 版面/表格/单元格/检测识别多模型 | 官方称表格精度领先（未独立复核），开销大 | 重，多模型首启下载（推断） | 高精度可选 |
| img2table 2.0.0 | 908 | MIT | OpenCV | 无神经模型，轮 0.4MB | 快；复杂表/合并单元格弱（推断） | 轻量 | 备选 |
| TexTeller 3.0 | 767 | Apache-2.0 | PyTorch | HF 权重 GB 级 | 80M 训练对；已本地部署 | 已集成 | 保持 |

RapidOCR/RapidTable 走 onnxruntime，可选 CUDA / DirectML EP；桌面单图 CPU 已够，批量再考虑 GPU（需与 TexTeller 显存协调）。

## 2. 推荐

1. **默认文本 OCR：Windows.Media.Ocr**。零模型、离线、启动快；本机已装 zh-CN 语言包（实测 AvailableRecognizerLanguages = de-DE / en-US / zh-Hans-CN）。限制：依赖系统语言包，英文系统无 zh-CN 需管理员装包；只返回行/词文本 + 包围盒，**无置信度**，自动回退只能靠空结果/乱码启发式。
2. **高精度回退：RapidOCR `rapidocr` 3.10.0（PP-OCRv6 small）**，而非 1.2.3。3.10.0 支持 Py3.13、模型随 wheel 内置、结果带分数（实测 0.98+）、可读中文+空格路径；注意 API 已变（返回 `RapidOCROutput` 对象，非 1.2.3 的 `(result, elapse)` 元组）。1.2.3 仅作兼容保留（2023 年 PP-OCRv3）。
3. **表格：RapidTable 3.0.2（SLANet+）**；模型必须预置（`model_dir_or_path`），不要依赖首启下载。`use_ocr=True` 依赖 `rapidocr` 包；不装 `rapidocr` 时传 `ocr_results=[(boxes,txts,scores)]` 实测可用。合成表测试出现多余空行/列与单元格错位，UI 需可编辑兜底。
4. **公式：TexTeller 保持现状**（Apache-2.0，80M 训练对，已部署）。
5. PaddleOCR/PP-StructureV3 只作可选高精度安装包，不进默认安装器（Paddle 运行时大、首启下载、重）。

## 3. 部署要点（已实测）

- Py3.13 + `rapidocr_onnxruntime==1.2.3`：该版 METADATA 无 Requires-Python，可装；1.3.0 锁 <3.12、1.4.4 锁 <3.13。`rapidocr==3.10.0`（Py≥3.8）安装后 `models/` 已含 onnx，无下载。
- `rapid_table==3.0.2`：初始化时从 modelscope.cn 下载 `slanet-plus.onnx`（7.4MB，SHA256 校验）到 `site-packages/rapid_table/models/`，冷启动约 2s；**离线首启必失败**。预置模型并传 `model_dir_or_path`（只读安装目录写入会失败，推断）。
- 体积：当前 sidecar `.venv` 389.5MB（onnxruntime 52MB、cv2 126MB、numpy 31MB、模型约 51MB）；opencv-python 与 headless 并存无收益且易版本冲突，打包只留 headless。
- Unicode 路径：三个库实测均可读 `中文 空格.png`；仍建议按 DESIGN.md 用 `%TEMP%\scanscan\<uuid>.png` ASCII 路径。

## 4. 风险

- **离线首启下载**：RapidTable、PaddleOCR、EasyOCR、Surya 均需联网拉模型；必须预置模型并做断网启动校验。
- **语言包**：Windows OCR 在目标机缺 zh-CN 包则默认路径失效，启动需自检并回退 RapidOCR。
- **GPU VRAM**：OCR 建议走 CPU；Paddle v5 mobile GPU 峰值 4.2GB，TexTeller 已占 CUDA，勿叠加。
- **基准可信度**：Paddle 官方 CPU 1.37–1.75s/图（200 图含读盘）与本机 RapidOCR 0.3–0.6s 不可直接对比；网传「95.6% 准确率」类文章无出处，未采信。中文 OCR 缺权威公开基准，口碑结论标推断。
- **许可**：Surya 模型 OpenRAIL-M（有使用限制）；PP-OCR 模型 Apache-2.0；商用前复核第三方权重条款。

## 参考

- GitHub API / PyPI JSON（2026-12-02 抓取）：https://api.github.com/repos/RapidAI/RapidOCR 、https://pypi.org/pypi/rapidocr_onnxruntime/json 、https://pypi.org/pypi/rapidocr/json 、https://pypi.org/pypi/rapid-table/json
- Windows OCR：https://learn.microsoft.com/en-us/uwp/api/windows.media.ocr 、https://learn.microsoft.com/en-us/uwp/api/windows.media.ocr.ocrword
- PaddleOCR 性能基准：https://www.paddleocr.ai/latest/version3.x/algorithm/PP-OCRv5/PP-OCRv5.html
- RapidTable 模型源：https://www.modelscope.cn/models/RapidAI/RapidTable ；仓库 https://github.com/RapidAI/RapidTable
- Surya：https://github.com/VikParuchuri/surya 、https://pypi.org/project/surya-ocr/ ；Umi-OCR：https://github.com/hiroi-sora/Umi-OCR ；img2table：https://github.com/xavctn/img2table ；TexTeller：https://github.com/OleehyO/TexTeller
