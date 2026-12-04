from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "samples"
OUT.mkdir(parents=True, exist_ok=True)

sources = ["text_zh.png", "formula.png", "table_zh.png"]
pages = [Image.open(OUT / name).convert("RGB") for name in sources]
pdf_path = OUT / "sample_multipage.pdf"
pages[0].save(
    pdf_path,
    "PDF",
    save_all=True,
    append_images=pages[1:],
    resolution=150,
)
print("sample PDF:", pdf_path, "pages=", len(pages), "size=", pdf_path.stat().st_size)
