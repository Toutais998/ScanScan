#!/usr/bin/env python
"""ScanScan formula sidecar (TexTeller).

Runs with the TexTeller project venv. Loads the local model once, then answers
JSONL formula requests on stdin/stdout. An empty SCANSCAN_TEXTELLER_MODEL
selects the offline HuggingFace cache. Automatic device selection prefers
CUDA, then MPS on Apple Silicon, then CPU.
"""
from __future__ import annotations

import json
import os
import sys
import time
import traceback
from pathlib import Path

os.environ.setdefault("HF_HUB_OFFLINE", "1")
os.environ.setdefault("TRANSFORMERS_OFFLINE", "1")
os.environ.setdefault("PYTHONUTF8", "1")
os.environ.setdefault("TQDM_DISABLE", "1")

_log_path = os.environ.get("SCANSCAN_WORKER_LOG")
if _log_path:
    try:
        Path(_log_path).parent.mkdir(parents=True, exist_ok=True)
        sys.stderr = open(_log_path, "a", encoding="utf-8", buffering=1)
    except Exception:
        pass


def emit(obj: dict) -> None:
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def clean_latex(value: str) -> str:
    s = (value or "").strip()
    for left, right in (("\\[", "\\]"), ("$$", "$$"), ("$", "$")):
        if s.startswith(left) and s.endswith(right) and len(s) > len(left) + len(right):
            s = s[len(left) : -len(right)].strip()
            break
    return s


def resolve_model_dir() -> str | None:
    raw = os.environ.get("SCANSCAN_TEXTELLER_MODEL", "").strip()
    if not raw:
        return None
    path = Path(raw).expanduser()
    if path.is_dir():
        return str(path)
    emit({
        "type": "fatal",
        "error": f"TexTeller 模型目录不存在: {raw}。请在设置中留空以使用 HuggingFace 本地缓存，或选择包含 config.json 的模型目录。",
    })
    raise SystemExit(1)


def resolve_device(torch):
    requested = (os.environ.get("SCANSCAN_TEXTELLER_DEVICE", "auto") or "auto").strip().lower()
    if requested not in ("auto", "cuda", "mps", "cpu"):
        requested = "auto"
    mps_ok = bool(getattr(torch.backends, "mps", None) and torch.backends.mps.is_available())
    if requested == "auto":
        requested = "cuda" if torch.cuda.is_available() else ("mps" if mps_ok else "cpu")
    if requested == "cuda" and not torch.cuda.is_available():
        requested = "cpu"
    if requested == "mps" and not mps_ok:
        requested = "cpu"
    return torch.device(requested)


def device_label(torch, device) -> str:
    if device.type == "cuda":
        return torch.cuda.get_device_name(0)
    if device.type == "mps":
        return "Apple Silicon (MPS)"
    return "CPU"


def main() -> None:
    model_dir = resolve_model_dir()

    t0 = time.perf_counter()
    import torch
    from texteller import img2latex, load_model, load_tokenizer

    model = load_model(model_dir)
    tokenizer = load_tokenizer(model_dir)
    device = resolve_device(torch)
    emit(
        {
            "type": "ready",
            "device": device.type,
            "deviceName": device_label(torch, device),
            "initMs": int((time.perf_counter() - t0) * 1000),
        }
    )

    for raw in sys.stdin:
        raw = raw.strip()
        if not raw:
            continue
        req = None
        try:
            req = json.loads(raw)
            rid = req.get("id")
            op = req.get("op")
            if op == "ping":
                emit({"id": rid, "ok": True, "pong": True})
                continue
            if op != "formula":
                raise ValueError(f"unknown op: {op}")
            image = req.get("image")
            if not image or not Path(image).is_file():
                raise FileNotFoundError(f"image not found: {image}")
            started = time.perf_counter()
            result = img2latex(
                model,
                tokenizer,
                [image],
                device=device,
                out_format="latex",
                num_beams=int(req.get("beams") or 4),
                keep_style=False,
            )
            latex = clean_latex(result[0] if result else "")
            emit(
                {
                    "id": rid,
                    "ok": True,
                    "latex": latex,
                    "device": device.type,
                    "ms": int((time.perf_counter() - started) * 1000),
                }
            )
        except Exception as exc:
            error = f"{type(exc).__name__}: {exc}"
            if device.type == "mps":
                error += "（可设 SCANSCAN_TEXTELLER_DEVICE=cpu 强制 CPU）"
            if os.environ.get("SCANSCAN_DEBUG"):
                error += "\n" + traceback.format_exc()
            emit(
                {
                    "id": (req or {}).get("id"),
                    "ok": False,
                    "error": error,
                }
            )


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        emit({"type": "fatal", "error": f"{type(exc).__name__}: {exc}"})
        raise
