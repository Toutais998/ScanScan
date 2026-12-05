#!/usr/bin/env python
"""ScanScan headless MCP server (stdio JSON-RPC 2.0, newline-delimited).

A GUI-free entry point that reuses the existing JSONL sidecar workers
(``sidecar/ocr_worker.py``, ``sidecar/formula_worker.py``) as child processes.
No Tauri command, image store, window or tray is involved. The workers run
under different interpreters (OCR venv vs TexTeller venv), so they are driven
over their existing one-JSON-object-per-line protocol instead of imported.

    Windows: sidecar/.venv/Scripts/python.exe sidecar/tools/headless_mcp.py
    macOS:   sidecar/.venv/bin/python3 sidecar/tools/headless_mcp.py

Env overrides: SCANSCAN_OCR_PYTHON, SCANSCAN_FORMULA_PYTHON, SCANSCAN_TEX_ROOT,
SCANSCAN_TEXTELLER_MODEL, SCANSCAN_TEXTELLER_DEVICE, SCANSCAN_MCP_DEFAULT_BEAMS,
SCANSCAN_MCP_LOG, SCANSCAN_MCP_DEBUG.
"""
from __future__ import annotations

import base64
import contextlib
import json
import os
import queue
import re
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SIDECAR = ROOT / "sidecar"
MIN_BEAMS, MAX_BEAMS, DEFAULT_BEAMS = 1, 6, 4
PROTOCOL_VERSION = "2024-11-05"
SUPPORTED_VERSIONS = {"2024-11-05", "2025-03-26", "2025-06-18"}
SERVER_NAME, SERVER_VERSION = "scanscan-headless", "1.0.0"
IS_WINDOWS = os.name == "nt"
TIMEOUTS = {"text": 90.0, "table": 150.0, "formula": 300.0}
DEBUG = bool(os.environ.get("SCANSCAN_MCP_DEBUG"))


def log(message: str) -> None:
    print(f"[scanscan-mcp] {message}", file=sys.stderr, flush=True)


def debug(message: str) -> None:
    if DEBUG:
        log(message)


def ascii_work_dir() -> Path:
    """Temp dir for worker images; Python/OpenCV is unreliable on CJK paths."""
    base = Path(tempfile.gettempdir()) / "scanscan-mcp"
    if not str(base).isascii():
        base = Path(r"C:\ProgramData\ScanScan\tmp\mcp") if IS_WINDOWS else Path("/tmp/scanscan/mcp")
    base.mkdir(parents=True, exist_ok=True)
    return base


def venv_python(venv: Path) -> Path:
    return venv / ("Scripts/python.exe" if IS_WINDOWS else "bin/python3")


def tex_roots() -> list[Path]:
    """Mirror src-tauri/src/settings.rs::tex_root_candidates."""
    roots = [Path(os.environ["SCANSCAN_TEX_ROOT"])] if os.environ.get("SCANSCAN_TEX_ROOT", "").strip() else []
    home = Path.home()
    roots += [ROOT.parent / "Python" / "TexTeller", ROOT.parent.parent / "Python" / "TexTeller",
              home / "Desktop" / "Code" / "Python" / "TexTeller", home / "Code" / "Python" / "TexTeller",
              home / "Projects" / "Python" / "TexTeller", home / "TexTeller"]
    if IS_WINDOWS:
        roots.append(Path(r"D:\Code\Project\Python\TexTeller"))
    return roots


def resolve_python(override_env: str, candidates: list[Path]) -> Path:
    override = os.environ.get(override_env, "").strip()
    if override and Path(override).is_file():
        return Path(override)
    for candidate in candidates:
        if candidate.is_file():
            return candidate
    return candidates[0]


def ocr_python() -> Path:
    candidates = [venv_python(SIDECAR / ".venv")]
    if not IS_WINDOWS:  # bundled .app keeps the interpreter outside the checkout
        candidates.append(venv_python(Path.home() / ".scanscan" / "sidecar-venv"))
    return resolve_python("SCANSCAN_OCR_PYTHON", candidates)


def formula_python() -> Path:
    return resolve_python("SCANSCAN_FORMULA_PYTHON", [venv_python(root / ".venv") for root in tex_roots()])


def formula_env() -> dict[str, str]:
    model_dir = os.environ.get("SCANSCAN_TEXTELLER_MODEL", "").strip()
    if not model_dir:
        model_dir = next((str(root / "hf_texteller") for root in tex_roots() if (root / "hf_texteller").is_dir()), "")
    env = {"HF_HUB_OFFLINE": "1", "TRANSFORMERS_OFFLINE": "1", "SCANSCAN_TEXTELLER_MODEL": model_dir}
    device = os.environ.get("SCANSCAN_TEXTELLER_DEVICE", "").strip()
    if device:
        env["SCANSCAN_TEXTELLER_DEVICE"] = device
    return env


class Worker:
    """Long-lived JSONL sidecar process (ocr_worker / formula_worker)."""

    def __init__(self, name: str, python: Path, script: Path, env: dict[str, str]) -> None:
        self.name, self.python, self.script, self.env = name, python, script, env
        self.process: subprocess.Popen | None = None
        self.lines: "queue.Queue[str | None]" = queue.Queue()
        self.ready: dict = {}
        self.next_id = 0

    def alive(self) -> bool:
        return self.process is not None and self.process.poll() is None

    def close(self) -> None:
        process, self.process = self.process, None
        if process is not None:
            process.kill()
            process.wait()

    def _read(self, deadline: float) -> str:
        remaining = deadline - time.monotonic()
        try:
            line = self.lines.get(timeout=remaining) if remaining > 0 else self.lines.get_nowait()
        except queue.Empty:
            raise TimeoutError(f"{self.name} worker 响应超时") from None
        if line is None:
            raise RuntimeError(f"{self.name} worker 已退出（见 SCANSCAN_MCP_LOG）")
        return line

    def ensure(self) -> None:
        """Spawn the worker on first use and wait for its ready handshake."""
        if self.alive():
            return
        self.close()
        for label, path in (("解释器", self.python), ("worker 脚本", self.script)):
            if not path.is_file():
                raise RuntimeError(f"{self.name} {label}不存在: {path}（请先运行 sidecar/setup_sidecar.ps1 或设置 SCANSCAN_*_PYTHON）")
        env = dict(os.environ, **self.env)
        env.setdefault("PYTHONUTF8", "1")
        env.setdefault("TQDM_DISABLE", "1")
        stderr = subprocess.DEVNULL
        log_path = os.environ.get("SCANSCAN_MCP_LOG", "").strip()
        if log_path:
            Path(log_path).parent.mkdir(parents=True, exist_ok=True)
            stderr = open(log_path, "ab")
        flags = {"creationflags": 0x08000000} if IS_WINDOWS else {}  # CREATE_NO_WINDOW
        self.process = subprocess.Popen(
            [str(self.python), "-u", str(self.script)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=stderr, text=True, encoding="utf-8", errors="replace", bufsize=1, env=env, **flags)
        self.lines = queue.Queue()
        stream = self.process.stdout

        def pump() -> None:
            for raw in stream:  # type: ignore[union-attr]
                self.lines.put(raw.strip())
            self.lines.put(None)

        threading.Thread(target=pump, daemon=True).start()
        debug(f"启动 {self.name} worker: {self.python} {self.script}")
        deadline = time.monotonic() + TIMEOUTS["formula" if self.name == "formula" else "text"]
        while True:
            line = self._read(deadline)
            if not line:
                continue
            try:
                value = json.loads(line)
            except json.JSONDecodeError:
                continue
            if value.get("type") == "ready":
                self.ready = value
                debug(f"{self.name} ready: {value}")
                return
            if value.get("type") == "fatal":
                self.close()
                raise RuntimeError(str(value.get("error") or f"{self.name} worker 初始化失败"))

    def call(self, request: dict, timeout: float) -> dict:
        """Send one JSONL request and return the response with a matching id."""
        self.ensure()
        assert self.process is not None and self.process.stdin is not None
        self.next_id += 1
        request_id = self.next_id
        try:
            self.process.stdin.write(json.dumps(dict(request, id=request_id), ensure_ascii=False) + "\n")
            self.process.stdin.flush()
        except (BrokenPipeError, OSError) as exc:
            self.close()
            raise RuntimeError(f"{self.name} worker 连接中断: {exc}") from exc
        deadline = time.monotonic() + timeout
        try:
            while True:
                line = self._read(deadline)
                if not line:
                    continue
                try:
                    value = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if value.get("type") == "fatal":
                    raise RuntimeError(str(value.get("error") or f"{self.name} worker 致命错误"))
                if value.get("id") == request_id:
                    return value
        except TimeoutError:
            self.close()  # a late reply would desync the next request id
            raise


OCR = Worker("ocr", ocr_python(), SIDECAR / "ocr_worker.py", {})
FORMULA = Worker("formula", formula_python(), SIDECAR / "formula_worker.py", formula_env())
def _initial_beams() -> int:
    try:
        return max(MIN_BEAMS, min(MAX_BEAMS, int(os.environ.get("SCANSCAN_MCP_DEFAULT_BEAMS") or DEFAULT_BEAMS)))
    except (TypeError, ValueError):
        return DEFAULT_BEAMS


CONFIG = {"formula_beams": _initial_beams()}


def clamp_beams(value, fallback: int = DEFAULT_BEAMS) -> int:
    try:
        number = int(value)
    except (TypeError, ValueError):
        number = fallback
    return max(MIN_BEAMS, min(MAX_BEAMS, number))


def _write_temp_image(blob: bytes) -> Path:
    handle, name = tempfile.mkstemp(prefix="img-", suffix=".png", dir=str(ascii_work_dir()))
    with os.fdopen(handle, "wb") as stream:
        stream.write(blob)
    return Path(name)


@contextlib.contextmanager
def opened_image(image):
    """Yield a worker-readable path from a file path, base64 or data URL."""
    raw = str(image or "").strip()
    if not raw:
        raise ValueError("image 参数不能为空")
    if raw.startswith("data:"):
        header, _, raw = raw.partition(",")
        if "base64" not in header:
            raise ValueError("data URL 仅支持 base64 编码")
    else:
        try:
            source = Path(raw).expanduser()
            if source.is_file() and str(source.resolve()).isascii():
                yield source.resolve()
                return
            if source.is_file():  # copy CJK paths to an ASCII temp file
                raw = base64.b64encode(source.read_bytes()).decode("ascii")
        except OSError:
            pass  # very long base64 strings are not valid paths
    compact = re.sub(r"\s+", "", raw)
    if not compact:
        raise ValueError("image 参数为空")
    try:
        temporary = _write_temp_image(base64.b64decode(compact, validate=True))
    except ValueError as exc:
        raise ValueError("image 既不是存在的文件路径，也不是合法的 base64 数据") from exc
    try:
        yield temporary
    finally:
        temporary.unlink(missing_ok=True)


def latex_invalid(latex: str) -> bool:
    return (latex or "").strip() in {"", "\\", "$", "$$", "{}", "\\ "}


def tool_ocr_formula(args: dict) -> dict:
    beams = CONFIG["formula_beams"] if args.get("beams") is None else clamp_beams(args["beams"])
    retry_beams = clamp_beams(args.get("retry_beams"))
    with opened_image(args.get("image")) as path:
        started, attempts, used, response = time.perf_counter(), 0, beams, {}
        while attempts < 2:
            attempts += 1
            response = FORMULA.call({"op": "formula", "image": str(path), "beams": used}, TIMEOUTS["formula"])
            if response.get("ok") is not True:
                raise RuntimeError(str(response.get("error") or "公式识别失败"))
            latex = str(response.get("latex") or "")
            if not latex_invalid(latex) or attempts == 2 or used == retry_beams:
                break
            used = retry_beams  # one optional fallback for an empty/invalid result
        latex = str(response.get("latex") or "").strip()
        return {"latex": latex, "valid": not latex_invalid(latex), "beams": used, "attempts": attempts,
                "device": response.get("device"), "ms": int(response.get("ms") or 0),
                "totalMs": int((time.perf_counter() - started) * 1000)}


def tool_ocr_text_table(args: dict) -> dict:
    with opened_image(args.get("image")) as path:
        started = time.perf_counter()
        text = OCR.call({"op": "text", "image": str(path)}, TIMEOUTS["text"])
        if text.get("ok") is not True:
            raise RuntimeError(str(text.get("error") or "文本识别失败"))
        result = {"text": text.get("text") or "", "lines": text.get("lines") or [],
                  "ms": int(text.get("ms") or 0), "table": None}
        try:
            table = OCR.call({"op": "table", "image": str(path)}, TIMEOUTS["table"])
            result["table" if table.get("ok") is True else "tableError"] = (
                {"rows": table.get("rows") or [], "html": table.get("html") or "",
                 "ms": int(table.get("ms") or 0)} if table.get("ok") is True
                else str(table.get("error") or "表格识别失败"))
        except (RuntimeError, TimeoutError) as exc:  # table is optional, text already succeeded
            result["tableError"] = str(exc)
        result["totalMs"] = int((time.perf_counter() - started) * 1000)
        return result


def parse_pages(spec, total: int) -> list[int]:
    """Accept None, [1,2], "1-3,5" or 4 -> validated 1-based page numbers."""
    if spec is None or (isinstance(spec, str) and not spec.strip()):
        return list(range(1, total + 1))
    pages: list[int] = []
    for item in spec if isinstance(spec, list) else str(spec).split(","):
        start_text, _, end_text = str(item).strip().partition("-")
        if not start_text:
            continue
        try:
            start = int(start_text)
            end = int(end_text) if end_text else start
        except ValueError:
            raise ValueError(f"无法解析页码: {item}") from None
        # Clamp before expanding: "1-999999" must not allocate a huge range.
        start, end = max(1, min(total, start)), max(1, min(total, end))
        pages.extend(range(start, end + (1 if end >= start else -1), 1 if end >= start else -1))
    ordered = list(dict.fromkeys(page for page in pages if 1 <= page <= total))
    if not ordered:
        raise ValueError(f"页码范围超出 PDF 总页数 {total}")
    return ordered[:50]


def tool_render_pdf_pages(args: dict) -> dict:
    pdf_path = Path(str(args.get("pdf_path") or "").strip()).expanduser()
    if not pdf_path.is_file():
        raise ValueError(f"PDF 文件不存在: {pdf_path}")
    dpi = max(50, min(600, int(args.get("dpi") or 200)))
    try:
        import pymupdf
    except ImportError:
        try:
            import fitz as pymupdf  # PyMuPDF < 1.24
        except ImportError as exc:
            raise RuntimeError("缺少 PyMuPDF：请在 sidecar 虚拟环境执行 pip install pymupdf") from exc
    output_dir = Path(tempfile.mkdtemp(prefix="pdf-", dir=str(ascii_work_dir())))
    document = pymupdf.open(stream=pdf_path.read_bytes(), filetype="pdf")  # avoids CJK path issues
    try:
        total = document.page_count
        matrix = pymupdf.Matrix(dpi / 72.0, dpi / 72.0)
        rendered = []
        for number in parse_pages(args.get("pages"), total):
            pixmap = document.load_page(number - 1).get_pixmap(matrix=matrix, alpha=False)
            target = output_dir / f"page-{number:04d}.png"
            pixmap.save(str(target))
            rendered.append({"page": number, "path": str(target), "width": pixmap.width, "height": pixmap.height})
        return {"pdf": str(pdf_path), "dpi": dpi, "total_pages": total, "count": len(rendered), "pages": rendered}
    finally:
        document.close()


def tool_set_formula_beams(args: dict) -> dict:
    if args.get("beams") is None:
        raise ValueError("缺少参数 beams（1-6）")
    CONFIG["formula_beams"] = clamp_beams(args.get("beams"))
    return {"formula_beams": CONFIG["formula_beams"], "min": MIN_BEAMS, "max": MAX_BEAMS,
            "note": "仅修改 MCP 会话默认值，不影响 GUI 设置"}


def tool_get_config(_args: dict) -> dict:
    return {"server": SERVER_NAME, "version": SERVER_VERSION, "formula_beams": CONFIG["formula_beams"],
            "defaults": {"formula_beams": DEFAULT_BEAMS, "min": MIN_BEAMS, "max": MAX_BEAMS},
            "ocr": {"python": str(OCR.python), "ready": OCR.alive(), "status": OCR.ready or None},
            "formula": {"python": str(FORMULA.python), "ready": FORMULA.alive(), "status": FORMULA.ready or None},
            "modelDir": FORMULA.env.get("SCANSCAN_TEXTELLER_MODEL", ""),
            "device": FORMULA.ready.get("device") if FORMULA.ready else None}


IMAGE = {"type": "string", "description": "Absolute image file path, or base64 PNG/JPEG data (raw or data: URL)."}
BEAMS = {"type": "integer", "minimum": MIN_BEAMS, "maximum": MAX_BEAMS,
         "description": "Beam search width; higher is slower but usually more accurate."}
TOOL_SPECS = [
    ("ocr_formula",
     "Recognize a formula image into LaTeX with the locally deployed TexTeller model. Returns LaTeX, device and latency.",
     {"image": IMAGE, "beams": BEAMS, "retry_beams": BEAMS}, ["image"]),
    ("ocr_text_table",
     "Run local RapidOCR on an image. Returns text lines, and table rows plus HTML when a table is detected.",
     {"image": IMAGE}, ["image"]),
    ("render_pdf_pages",
     "Render pages of a local PDF to PNG files with PyMuPDF and return their paths for ocr_formula / ocr_text_table.",
     {"pdf_path": {"type": "string", "description": "Absolute path of the PDF file."},
      "dpi": {"type": "integer", "minimum": 50, "maximum": 600, "default": 200,
              "description": "Render resolution; 200 dpi is a good OCR default."},
      "pages": {"anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "integer"}}],
                "description": "1-based pages, e.g. \"1-3,5\" or [1,2,3]. Omit for all pages (max 50)."}},
     ["pdf_path"]),
    ("set_formula_beams",
     "Set the formula beam width for this MCP session only. Does not change the ScanScan GUI setting.",
     {"beams": BEAMS}, ["beams"]),
    ("get_config",
     "Return the effective MCP configuration: session beams, bounds, worker interpreters and readiness.",
     {}, []),
]
HANDLERS = {"ocr_formula": tool_ocr_formula, "ocr_text_table": tool_ocr_text_table,
            "render_pdf_pages": tool_render_pdf_pages, "set_formula_beams": tool_set_formula_beams,
            "get_config": tool_get_config}


def write_message(message: dict) -> None:
    sys.stdout.write(json.dumps(message, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def call_tool(params: dict) -> dict:
    name = str(params.get("name") or "")
    handler = HANDLERS.get(name)
    if handler is None:
        return {"content": [{"type": "text", "text": f"未知工具: {name}"}], "isError": True}
    try:
        payload = handler(params.get("arguments") or {})
    except (ValueError, RuntimeError, TimeoutError, OSError) as exc:
        log(f"{name} 失败: {exc}")
        return {"content": [{"type": "text", "text": str(exc)}], "isError": True}
    return {"content": [{"type": "text", "text": json.dumps(payload, ensure_ascii=False, indent=2)}],
            "isError": False}


def dispatch(message: dict) -> dict | None:
    method, request_id = message.get("method"), message.get("id")
    if request_id is None:
        return None  # notifications/initialized, notifications/cancelled, ... never get a reply
    if not isinstance(method, str):
        return {"jsonrpc": "2.0", "id": request_id,
                "error": {"code": -32600, "message": "请求缺少 method"}}
    params = message.get("params") or {}
    if method == "initialize":
        return {"jsonrpc": "2.0", "id": request_id, "result": {
            "protocolVersion": params.get("protocolVersion") if params.get("protocolVersion") in SUPPORTED_VERSIONS
            else PROTOCOL_VERSION,
            "capabilities": {"tools": {"listChanged": False}},
            "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION},
            "instructions": "Offline local OCR: formulas to LaTeX, text/table OCR, PDF page rendering. "
                            "Pass images as absolute paths or base64 data."}}
    if method == "ping":
        return {"jsonrpc": "2.0", "id": request_id, "result": {}}
    if method == "tools/list":
        return {"jsonrpc": "2.0", "id": request_id, "result": {"tools": [
            {"name": name, "description": description,
             "inputSchema": {"type": "object", "properties": properties, "required": required,
                             "additionalProperties": False}}
            for name, description, properties, required in TOOL_SPECS]}}
    if method == "tools/call":
        return {"jsonrpc": "2.0", "id": request_id, "result": call_tool(params)}
    return {"jsonrpc": "2.0", "id": request_id,
            "error": {"code": -32601, "message": f"未知方法: {method}"}}


def main() -> int:
    for stream in (sys.stdin, sys.stdout):
        reconfigure = getattr(stream, "reconfigure", None)
        if reconfigure is not None:
            reconfigure(encoding="utf-8")
    log(f"{SERVER_NAME} {SERVER_VERSION} 已就绪（stdio JSON-RPC）")
    try:
        for raw in sys.stdin:
            line = raw.strip()
            if not line:
                continue
            try:
                message = json.loads(line)
            except json.JSONDecodeError as exc:
                write_message({"jsonrpc": "2.0", "id": None,
                               "error": {"code": -32700, "message": f"JSON 解析失败: {exc}"}})
                continue
            if not isinstance(message, dict):
                write_message({"jsonrpc": "2.0", "id": None,
                               "error": {"code": -32600, "message": "请求必须是 JSON 对象"}})
                continue
            try:
                response = dispatch(message)
            except Exception as exc:  # keep the session alive on unexpected failures
                response = {"jsonrpc": "2.0", "id": message.get("id"),
                            "error": {"code": -32603, "message": f"内部错误: {type(exc).__name__}: {exc}"}}
            if response is not None:
                write_message(response)
    finally:
        OCR.close()
        FORMULA.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
