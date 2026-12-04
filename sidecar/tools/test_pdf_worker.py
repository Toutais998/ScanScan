import base64, json, os, subprocess, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TEMP = ROOT / ".temp"
TEMP.mkdir(exist_ok=True)
PYTHON = ROOT / "sidecar/.venv/Scripts/python.exe"
WORKER = ROOT / "sidecar/ocr_worker.py"
PDF = ROOT / "assets/samples/sample_multipage.pdf"
CJK_PDF = TEMP / "中文 测试.pdf"

env = dict(os.environ)
env["SCANSCAN_WORKER_LOG"] = str(TEMP / "pdf-worker.log")
env["PYTHONUTF8"] = "1"
env["SCANSCAN_DEBUG"] = "1"

pdf_bytes = PDF.read_bytes()
CJK_PDF.write_bytes(pdf_bytes)

p = subprocess.Popen(
    [str(PYTHON), str(WORKER)],
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    stderr=subprocess.DEVNULL,
    text=True,
    encoding="utf-8",
    env=env,
)
print("READY:", p.stdout.readline().strip()[:500], flush=True)
next_id = 0

def call(req):
    global next_id
    next_id += 1
    req = dict(req, id=next_id)
    p.stdin.write(json.dumps(req, ensure_ascii=False) + "\n")
    p.stdin.flush()
    line = p.stdout.readline()
    if not line:
        raise RuntimeError("worker exited")
    data = json.loads(line)
    if not data.get("ok"):
        raise RuntimeError(data.get("error"))
    return data

info = call({"op": "pdf_info", "path": str(PDF)})
print("pdf_info:", {k: v for k, v in info.items() if k != "id"}, flush=True)
assert info["pageCount"] >= 3, info

page = call({"op": "pdf_page", "path": str(CJK_PDF), "page": 0, "dpi": 200})
print("pdf_page:", {k: v for k, v in page.items() if k not in ("png", "id")}, flush=True)
assert page["width"] > 500 and page["height"] > 300, page
page_png = TEMP / "pdf-page-1.png"
page_png.write_bytes(base64.b64decode(page["png"]))
print("rendered page bytes:", page_png.stat().st_size, flush=True)

text = call({"op": "text", "image": str(page_png)})
result = text.get("text", "")
print("OCR page1:", result.replace("\n", " | ")[:300], flush=True)
assert "星野" in result or "采购" in result or "验收" in result, result

print("PDF WORKER TEST: PASS", flush=True)
p.stdin.close()
try:
    p.wait(timeout=10)
except subprocess.TimeoutExpired:
    p.kill()
