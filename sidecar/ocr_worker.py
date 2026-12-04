#!/usr/bin/env python
"""ScanScan OCR sidecar.

Long-lived JSONL worker on stdin/stdout. Loads RapidOCR + RapidTable once.

Protocol
--------
stdout, one JSON object per line:
  {"type": "ready", "text": true, "table": true, "warnings": []}
  {"id": 1, "ok": true, "text": "...", "lines": [...], "ms": 412}
  {"id": 2, "ok": true, "rows": [["a","b"]], "html": "<table>...", "ms": 700}
  {"id": 3, "ok": false, "error": "traceback..."}
stderr is redirected to SCANSCAN_WORKER_LOG when set.
"""
from __future__ import annotations

import json
import os
import sys
import time
import traceback
import base64
from html.parser import HTMLParser
from pathlib import Path

# Keep the protocol channel clean: libraries may log to stderr.
_log_path = os.environ.get("SCANSCAN_WORKER_LOG")
if _log_path:
    try:
        Path(_log_path).parent.mkdir(parents=True, exist_ok=True)
        sys.stderr = open(_log_path, "a", encoding="utf-8", buffering=1)
    except Exception:
        pass

os.environ.setdefault("TQDM_DISABLE", "1")
os.environ.setdefault("PYTHONUTF8", "1")

import numpy as np  # noqa: E402

WARNINGS: list[str] = []


def emit(obj: dict) -> None:
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()


class HtmlTableParser(HTMLParser):
    """Normalize RapidTable's <table> HTML into a rectangular string grid."""

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.grid: list[dict[int, str]] = []
        self.row = -1
        self.col = 0
        self.cell: dict | None = None
        self.max_cols = 0

    def _ensure_row(self, idx: int) -> dict[int, str]:
        while len(self.grid) <= idx:
            self.grid.append({})
        return self.grid[idx]

    def handle_starttag(self, tag: str, attrs) -> None:
        tag = tag.lower()
        if tag == "tr":
            self.row += 1
            self._ensure_row(self.row)
            self.col = 0
        elif tag in ("td", "th"):
            a = {k.lower(): v for k, v in attrs}
            self.cell = {
                "text": [],
                "rowspan": max(1, int(a.get("rowspan") or 1)),
                "colspan": max(1, int(a.get("colspan") or 1)),
            }
        elif tag == "br" and self.cell is not None:
            self.cell["text"].append("\n")

    def handle_data(self, data: str) -> None:
        if self.cell is not None:
            self.cell["text"].append(data)

    def handle_endtag(self, tag: str) -> None:
        tag = tag.lower()
        if tag in ("td", "th") and self.cell is not None:
            if self.row < 0:
                self.row = 0
                self._ensure_row(0)
            row = self._ensure_row(self.row)
            while self.col in row:
                self.col += 1
            text = " ".join("".join(self.cell["text"]).split())
            row[self.col] = text
            rowspan = self.cell["rowspan"]
            colspan = self.cell["colspan"]
            for dr in range(rowspan):
                target = self._ensure_row(self.row + dr)
                for dc in range(colspan):
                    if dr == 0 and dc == 0:
                        continue
                    target.setdefault(self.col + dc, "")
                if dr > 0:
                    target.setdefault(self.col, "")
            self.max_cols = max(self.max_cols, self.col + colspan)
            self.col += 1
            self.cell = None
        elif tag == "tr" and self.cell is not None:
            # tolerate malformed HTML
            self.handle_endtag("td")


def html_to_rows(html: str) -> list[list[str]]:
    parser = HtmlTableParser()
    parser.feed(html or "")
    ncols = max(parser.max_cols, max((max(r) + 1 for r in parser.grid if r), default=0))
    rows = [[r.get(c, "") for c in range(ncols)] for r in parser.grid]
    # Drop fully empty trailing rows/columns, keep internal structure.
    while rows and all(not c.strip() for c in rows[-1]):
        rows.pop()
    while rows and ncols and all(not r[ncols - 1].strip() for r in rows):
        ncols -= 1
        rows = [r[:ncols] for r in rows]
    return rows


def sort_lines(boxes, texts):
    items = []
    for box, text in zip(boxes, texts):
        if text is None or str(text).strip() == "":
            continue
        arr = np.asarray(box)
        y = float(arr[:, 1].min())
        x = float(arr[:, 0].min())
        items.append((y, x, str(text)))
    items.sort(key=lambda it: (round(it[0] / 12.0), it[1]))
    return [it[2] for it in items]


def pdf_open(path):
    """Open a PDF and return (pymupdf module, document). Raises friendly errors."""
    try:
        import pymupdf  # noqa: F401
    except Exception as exc:  # pragma: no cover - depends on sidecar setup
        raise RuntimeError(
            "PDF 支持未安装：请在仓库根目录运行 sidecar/setup_sidecar.ps1 安装 pymupdf"
        ) from exc
    if not path or not Path(path).is_file():
        raise FileNotFoundError(f"PDF file not found: {path}")
    doc = pymupdf.open(path)
    if doc.needs_pass:
        doc.close()
        raise RuntimeError("PDF 已加密，暂不支持密码保护的 PDF")
    if doc.page_count < 1:
        doc.close()
        raise RuntimeError("PDF 没有可识别的页面")
    return pymupdf, doc


def pdf_info(path):
    pymupdf, doc = pdf_open(path)
    try:
        meta = doc.metadata or {}
        return {
            "pageCount": int(doc.page_count),
            "title": str(meta.get("title") or ""),
        }
    finally:
        doc.close()


def pdf_render_page(path, page_index, dpi=200):
    pymupdf, doc = pdf_open(path)
    try:
        index = int(page_index)
        if index < 0 or index >= doc.page_count:
            raise IndexError(f"PDF 页码超出范围: {index + 1}/{doc.page_count}")
        page = doc.load_page(index)
        rect = page.rect
        zoom = max(72.0, float(dpi)) / 72.0
        longest = max(rect.width, rect.height) * zoom
        if longest > 4000:
            zoom *= 4000.0 / longest
        pix = page.get_pixmap(matrix=pymupdf.Matrix(zoom, zoom), alpha=False)
        png = pix.tobytes("png")
        return {
            "pageCount": int(doc.page_count),
            "pageIndex": index,
            "width": int(pix.width),
            "height": int(pix.height),
            "png": base64.b64encode(png).decode("ascii"),
        }
    finally:
        doc.close()


def main() -> None:
    import logging

    logging.getLogger().setLevel(logging.ERROR)

    from rapidocr import RapidOCR
    from rapid_table import RapidTable, RapidTableInput
    from rapid_table.utils.typings import ModelType

    t0 = time.perf_counter()
    ocr = RapidOCR()
    table_engine = None
    try:
        bundled_model = Path(__file__).resolve().parent / "models" / "slanet-plus.onnx"
        table_engine = RapidTable(
            RapidTableInput(
                model_type=ModelType.SLANETPLUS,
                model_dir_or_path=str(bundled_model) if bundled_model.is_file() else None,
                use_ocr=False,
            )
        )
        # Reuse the already loaded OCR engine instead of loading a second copy.
        table_engine.cfg.use_ocr = True
        table_engine.ocr_engine = ocr
    except Exception as exc:  # table is optional, text must still work
        table_engine = None
        WARNINGS.append(f"table engine unavailable: {exc}")
        print("table init failed:", traceback.format_exc(), file=sys.stderr, flush=True)

    emit(
        {
            "type": "ready",
            "text": True,
            "table": table_engine is not None,
            "warnings": WARNINGS,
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
            started = time.perf_counter()
            if op == "ping":
                emit({"id": rid, "ok": True, "pong": True})
                continue
            if op == "pdf_info":
                info = pdf_info(req.get("path"))
                emit({"id": rid, "ok": True, **info, "ms": int((time.perf_counter() - started) * 1000)})
                continue
            if op == "pdf_page":
                rendered = pdf_render_page(
                    req.get("path"),
                    req.get("page", 0),
                    req.get("dpi", 200),
                )
                emit({"id": rid, "ok": True, **rendered, "ms": int((time.perf_counter() - started) * 1000)})
                continue
            image = req.get("image")
            if not image or not Path(image).is_file():
                raise FileNotFoundError(f"image not found: {image}")
            if op == "text":
                out = ocr(image)
                boxes = getattr(out, "boxes", None)
                texts = getattr(out, "txts", None)
                lines = sort_lines(boxes, texts) if boxes is not None and texts is not None else []
                emit(
                    {
                        "id": rid,
                        "ok": True,
                        "text": "\n".join(lines),
                        "lines": lines,
                        "engine": "rapidocr",
                        "ms": int((time.perf_counter() - started) * 1000),
                    }
                )
            elif op == "table":
                if table_engine is None:
                    raise RuntimeError("table engine is unavailable")
                out = table_engine(image)
                html = out.pred_htmls[0] if out.pred_htmls else ""
                rows = html_to_rows(html)
                emit(
                    {
                        "id": rid,
                        "ok": True,
                        "rows": rows,
                        "html": html,
                        "ms": int((time.perf_counter() - started) * 1000),
                    }
                )
            else:
                raise ValueError(f"unknown op: {op}")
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
