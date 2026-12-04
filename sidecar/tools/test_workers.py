import json, os, subprocess, sys, time
from pathlib import Path

ROOT = Path(r"D:/Code/Project/Parttime_Project/ScanScan")
LOG = ROOT / ".temp"
LOG.mkdir(exist_ok=True)

def run_worker(name, python, script, requests, wait_ready=240):
    env = dict(os.environ)
    env["SCANSCAN_WORKER_LOG"] = str(LOG / f"{name}.log")
    env["PYTHONUTF8"] = "1"
    env["SCANSCAN_DEBUG"] = "1"
    env.setdefault("HF_HUB_OFFLINE", "1")
    env.setdefault("TRANSFORMERS_OFFLINE", "1")
    p = subprocess.Popen([python, str(script)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         stderr=subprocess.DEVNULL, text=True, encoding="utf-8", env=env)
    print(f"--- {name} pid={p.pid} ---", flush=True)
    line = p.stdout.readline()
    print("READY:", line.strip()[:1000], flush=True)
    for rid, req in requests:
        req = dict(req, id=rid)
        t0 = time.perf_counter()
        p.stdin.write(json.dumps(req, ensure_ascii=False) + "\n")
        p.stdin.flush()
        line = p.stdout.readline()
        print(f"RESP {rid} {round(time.perf_counter()-t0,2)}s:", line.strip()[:1500], flush=True)
    p.stdin.close()
    try:
        p.wait(timeout=10)
    except subprocess.TimeoutExpired:
        p.kill()
    print(f"--- {name} exit {p.returncode} ---", flush=True)

run_worker(
    "ocr_worker",
    str(ROOT / "sidecar/.venv/Scripts/python.exe"),
    ROOT / "sidecar/ocr_worker.py",
    [
        (1, {"op": "text", "image": str(ROOT / "assets/samples/text_zh.png")}),
        (2, {"op": "table", "image": str(ROOT / "assets/samples/table_zh.png")}),
        (3, {"op": "pdf_info", "path": str(ROOT / "assets/samples/sample_multipage.pdf")}),
        (4, {"op": "pdf_page", "path": str(ROOT / "assets/samples/sample_multipage.pdf"), "page": 0}),
    ],
)

run_worker(
    "formula_worker",
    r"D:\Code\Project\Python\TexTeller\.venv\Scripts\python.exe",
    ROOT / "sidecar/formula_worker.py",
    [(1, {"op": "formula", "image": str(ROOT / "assets/samples/formula.png"), "beams": 4})],
)
