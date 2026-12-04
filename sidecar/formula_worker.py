#!/usr/bin/env python
"""ScanScan formula sidecar (TexTeller).

Runs with the TexTeller project venv. Loads the local model once, then answers
JSONL formula requests on stdin/stdout.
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


def main() -> None:
    model_dir = os.environ.get("SCANSCAN_TEXTELLER_MODEL") or r"D:\Code\Project\Python\TexTeller\hf_texteller"
    if not Path(model_dir).is_dir():
        emit({"type": "fatal", "error": f"TexTeller model dir not found: {model_dir}"})
        return

    t0 = time.perf_counter()
    import torch
    from texteller import img2latex, load_model, load_tokenizer

    model = load_model(model_dir)
    tokenizer = load_tokenizer(model_dir)
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    device_name = torch.cuda.get_device_name(0) if device.type == "cuda" else "CPU"
    emit(
        {
            "type": "ready",
            "device": device.type,
            "deviceName": device_name,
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
            emit(
                {
                    "id": (req or {}).get("id"),
                    "ok": False,
                    "error": f"{type(exc).__name__}: {exc}" + ("\n" + traceback.format_exc() if os.environ.get("SCANSCAN_DEBUG") else ""),
                }
            )


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        emit({"type": "fatal", "error": f"{type(exc).__name__}: {exc}"})
        raise
