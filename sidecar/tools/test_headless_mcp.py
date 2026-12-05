#!/usr/bin/env python
"""Headless MCP server smoke test (stdio JSON-RPC).

Drives ``sidecar/tools/headless_mcp.py`` exactly like an MCP client would and
verifies the protocol handshake, the five tools, the beams override and the
GUI-independent default (beams=4). Run with the sidecar venv interpreter::

    sidecar/.venv/Scripts/python.exe sidecar/tools/test_headless_mcp.py
    sidecar/.venv/bin/python3 sidecar/tools/test_headless_mcp.py

Requires the TexTeller venv for the formula checks; those checks are reported
as SKIP when the interpreter is missing.
"""
from __future__ import annotations

import base64
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SERVER = ROOT / "sidecar" / "tools" / "headless_mcp.py"
SAMPLES = ROOT / "assets" / "samples"
FAILURES: list[str] = []


def check(label: str, ok: bool, detail: str = "") -> None:
    print(("PASS  " if ok else "FAIL  ") + label + (f"  [{detail}]" if detail else ""))
    if not ok:
        FAILURES.append(label)


class Client:
    def __init__(self) -> None:
        self.process = subprocess.Popen(
            [sys.executable, "-X", "utf8", str(SERVER)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
            text=True, encoding="utf-8", bufsize=1,)
        self.next_id = 0

    def request(self, method: str, params: dict | None = None, timeout: float = 360.0) -> dict:
        self.next_id += 1
        message = {"jsonrpc": "2.0", "id": self.next_id, "method": method}
        if params is not None:
            message["params"] = params
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            line = self.process.stdout.readline()
            if not line:
                raise RuntimeError("MCP server exited")
            value = json.loads(line)
            if value.get("id") == self.next_id:
                return value
        raise TimeoutError(f"{method} timed out")

    def tool(self, name: str, arguments: dict, timeout: float = 360.0) -> tuple[dict, int]:
        started = time.perf_counter()
        response = self.request("tools/call", {"name": name, "arguments": arguments}, timeout)
        elapsed = int((time.perf_counter() - started) * 1000)
        result = response.get("result") or {}
        text = "".join(item.get("text", "") for item in result.get("content") or [])
        try:
            payload = json.loads(text)
        except json.JSONDecodeError:
            payload = {"text": text}
        if result.get("isError"):
            payload = {"error": text}
        return payload, elapsed

    def close(self) -> None:
        try:
            self.process.stdin.close()
        except OSError:
            pass
        try:
            self.process.wait(timeout=20)
        except subprocess.TimeoutExpired:
            self.process.kill()


def main() -> int:
    if not SERVER.is_file():
        print("FAIL  server file missing")
        return 1
    client = Client()
    try:
        started = time.perf_counter()
        init = client.request("initialize", {"protocolVersion": "2024-11-05", "capabilities": {},
                                             "clientInfo": {"name": "smoke", "version": "1"}})
        elapsed = int((time.perf_counter() - started) * 1000)
        result = init.get("result") or {}
        check("initialize returns serverInfo", (result.get("serverInfo") or {}).get("name") == "scanscan-headless",
              f"{elapsed} ms")
        check("initialize advertises tools capability", "tools" in (result.get("capabilities") or {}))

        tools = client.request("tools/list").get("result") or {}
        names = [tool["name"] for tool in tools.get("tools") or []]
        expected = {"ocr_formula", "ocr_text_table", "render_pdf_pages", "set_formula_beams", "get_config"}
        check("tools/list exposes the five tools", set(names) == expected, ", ".join(names))
        schemas_ok = all((tool.get("inputSchema") or {}).get("type") == "object" for tool in tools.get("tools") or [])
        check("every tool has an object inputSchema", schemas_ok)

        config, _ = client.tool("get_config", {})
        check("get_config default beams is 4", config.get("formula_beams") == 4, str(config.get("formula_beams")))
        check("get_config bounds are 1..6", (config.get("defaults") or {}).get("min") == 1
              and (config.get("defaults") or {}).get("max") == 6)

        set_one, _ = client.tool("set_formula_beams", {"beams": 1})
        check("set_formula_beams(1) applies", set_one.get("formula_beams") == 1, str(set_one.get("formula_beams")))
        clamped, _ = client.tool("set_formula_beams", {"beams": 9})
        check("set_formula_beams clamps to 1..6", clamped.get("formula_beams") == 6, str(clamped.get("formula_beams")))
        client.tool("set_formula_beams", {"beams": 4})

        formula_image = str(SAMPLES / "formula.png")
        one, one_ms = client.tool("ocr_formula", {"image": formula_image, "beams": 1})
        four, four_ms = client.tool("ocr_formula", {"image": formula_image, "beams": 4})
        if one.get("error") or four.get("error"):
            check("ocr_formula works (TexTeller venv available)", False, str(one.get("error") or four.get("error")))
        else:
            check("ocr_formula(beams=1) returns LaTeX", bool(one.get("latex")), f"{one_ms} ms, beams={one.get('beams')}")
            check("ocr_formula(beams=4) returns LaTeX", bool(four.get("latex")), f"{four_ms} ms, beams={four.get('beams')}")
            check("beams is honoured per call", one.get("beams") == 1 and four.get("beams") == 4)
            print(f"      beams=1 -> {one.get('latex')}")
            print(f"      beams=4 -> {four.get('latex')}")
            print(f"      latency beams=1: {one_ms} ms / beams=4: {four_ms} ms "
                  f"(worker {one.get('ms')} / {four.get('ms')} ms)")

            encoded = base64.b64encode(Path(formula_image).read_bytes()).decode("ascii")
            inline, inline_ms = client.tool("ocr_formula", {"image": "data:image/png;base64," + encoded, "beams": 4})
            check("ocr_formula accepts base64 / data URL input", inline.get("latex") == four.get("latex"),
                  f"{inline_ms} ms")

        text_payload, text_ms = client.tool("ocr_text_table", {"image": str(SAMPLES / "text_zh.png")})
        text = text_payload.get("text") or ""
        check("ocr_text_table returns Chinese text", any(token in text for token in ("星野", "采购", "验收")),
              f"{text_ms} ms, {len(text.splitlines())} lines")
        table_payload, table_ms = client.tool("ocr_text_table", {"image": str(SAMPLES / "table_zh.png")})
        table = table_payload.get("table") or {}
        rows = table.get("rows") or []
        check("ocr_text_table detects table rows", bool(rows) and len(rows[0]) >= 2,
              f"{table_ms} ms, {len(rows)}x{len(rows[0]) if rows else 0}")

        pdf_payload, pdf_ms = client.tool("render_pdf_pages", {
            "pdf_path": str(SAMPLES / "sample_multipage.pdf"), "dpi": 120, "pages": "1-2"})
        rendered = pdf_payload.get("pages") or []
        exists = all(Path(page.get("path", "")).is_file() for page in rendered)
        check("render_pdf_pages honours the page range", len(rendered) == 2 and exists,
              f"{pdf_ms} ms, {pdf_payload.get('total_pages')} pages total")
        if rendered:
            check("rendered page has non-zero size", rendered[0].get("width", 0) > 0 and rendered[0].get("height", 0) > 0,
                  f"{rendered[0].get('width')}x{rendered[0].get('height')}")

        unknown = client.request("no/such/method")
        check("unknown method returns -32601", (unknown.get("error") or {}).get("code") == -32601, str(unknown.get("error")))
        bad, _ = client.tool("ocr_formula", {"image": "not-a-path-and-not-base64"})
        check("invalid image returns a tool error", isinstance(bad.get("error"), str) and bool(bad.get("error")))
    finally:
        client.close()
    print()
    print("SMOKE RESULT: " + ("PASS" if not FAILURES else f"FAIL ({len(FAILURES)} failed)"))
    return 0 if not FAILURES else 1


if __name__ == "__main__":
    raise SystemExit(main())
