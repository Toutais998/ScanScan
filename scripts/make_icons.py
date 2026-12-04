from PIL import Image, ImageDraw
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "src-tauri" / "icons"
OUT.mkdir(parents=True, exist_ok=True)

def draw_icon(size: int) -> Image.Image:
    s = size
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    radius = max(2, int(s * 0.22))
    d.rounded_rectangle([0, 0, s - 1, s - 1], radius=radius, fill=(14, 16, 19, 255))
    # scan frame corners
    pad = int(s * 0.24)
    arm = int(s * 0.16)
    w = max(1, int(s * 0.055))
    teal = (92, 196, 184, 255)
    pts = [
        ((pad, pad + arm), (pad, pad), (pad + arm, pad)),
        ((s - pad - arm, pad), (s - pad, pad), (s - pad, pad + arm)),
        ((pad, s - pad - arm), (pad, s - pad), (pad + arm, s - pad)),
        ((s - pad - arm, s - pad), (s - pad, s - pad), (s - pad, s - pad - arm)),
    ]
    for p in pts:
        d.line(list(p), fill=teal, width=w, joint="curve")
    # center dot
    r = max(1, int(s * 0.07))
    cx = cy = s // 2
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=teal)
    return img

sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256, 512]
images = {}
for size in sizes:
    im = draw_icon(size)
    images[size] = im
    im.save(OUT / f"{size}x{size}.png")
images[32].save(OUT / "32x32.png")
images[128].save(OUT / "128x128.png")
images[256].save(OUT / "128x128@2x.png")
images[512].save(OUT / "icon.png")
images[256].save(OUT / "icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
print("icons written to", OUT)
