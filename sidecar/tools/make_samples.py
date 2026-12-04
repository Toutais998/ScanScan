from pathlib import Path
import subprocess, sys, os

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "samples"
OUT.mkdir(parents=True, exist_ok=True)

from PIL import Image, ImageDraw, ImageFont

def font(size, bold=False):
    candidates = [
        r"C:\Windows\Fonts\msyhbd.ttc" if bold else r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyh.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ]
    for p in candidates:
        if os.path.exists(p):
            try:
                return ImageFont.truetype(p, size)
            except Exception:
                pass
    return ImageFont.load_default()

# 1. Chinese text sample
img = Image.new("RGB", (1000, 380), "white")
d = ImageDraw.Draw(img)
d.rectangle([0, 0, 999, 379], outline="#d0d0d0", width=2)
lines = [
    "星野科技有限公司 · 采购验收单",
    "单据编号：XS-2026-1202-8841",
    "客户名称：上海澄明信息技术有限公司",
    "金额合计：人民币 12,860.00 元",
    "备注：请在 30 日内完成验收并回传盖章件。",
]
y = 34
for i, line in enumerate(lines):
    d.text((42, y), line, fill="#111111", font=font(38 if i == 0 else 30, bold=(i == 0)))
    y += 62
img.save(OUT / "text_zh.png")
print("text_zh.png", img.size)

# 2. Table sample
rows = [
    ["项目", "数量", "单价", "小计"],
    ["A4 复印纸", "12", "28.00", "336.00"],
    ["激光硒鼓", "3", "460.00", "1380.00"],
    ["文件收纳盒", "8", "42.50", "340.00"],
    ["合计", "", "", "2056.00"],
]
col_w = [300, 150, 190, 210]
row_h = 92
W, H = sum(col_w), row_h * len(rows)
table = Image.new("RGB", (W, H), "white")
d = ImageDraw.Draw(table)
x = 0
for w in col_w:
    d.rectangle([x, 0, x + w, H], outline="#222222", width=3)
    x += w
y = 0
for r in range(len(rows) + 1):
    d.line([(0, y), (W, y)], fill="#222222", width=3)
    if r < len(rows):
        x = 0
        for c, w in enumerate(col_w):
            text = rows[r][c]
            f = font(31, bold=(r == 0))
            bbox = d.textbbox((0, 0), text, font=f)
            tx = x + (w - (bbox[2] - bbox[0])) // 2
            ty = y + (row_h - (bbox[3] - bbox[1])) // 2 - bbox[1]
            d.text((tx, ty), text, fill="#111111", font=f)
            x += w
    y += row_h
table.save(OUT / "table_zh.png")
print("table_zh.png", table.size)

# 3. Formula sample
try:
    import matplotlib
    matplotlib.use("Agg")
    from matplotlib import pyplot as plt
    fig = plt.figure(figsize=(7.2, 2.0), dpi=150)
    fig.patch.set_facecolor("white")
    fig.text(0.5, 0.5, r"$\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi},\quad \sum_{n=1}^{\infty}\frac{1}{n^2}=\frac{\pi^2}{6}$",
             ha="center", va="center", fontsize=30, color="#111111")
    fig.savefig(OUT / "formula.png", facecolor="white", bbox_inches="tight", pad_inches=0.25)
    plt.close(fig)
    print("formula.png ok")
except Exception as e:
    print("formula skip:", e)

print("samples at", OUT)