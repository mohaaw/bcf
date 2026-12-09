#!/usr/bin/env python3
"""Generate BCF icon set from one drawing routine.

Outputs (into assets/):
  bcf.png        512x512  (master)
  bcf-256.png    256x256  (AppImage / Linux)
  bcf-48.png     48x48
  bcf.ico        multi-size Windows icon (16..256)
Design: dark rounded tile, blue SPI chip with pins in the centre.
Supersampled 4x then downscaled for smooth edges.
"""
import os
from PIL import Image, ImageDraw

OUT = os.path.join(os.path.dirname(__file__), "..", "assets")
os.makedirs(OUT, exist_ok=True)
S = 4  # supersample
W = 1024 * S

ACCENT = (63, 156, 242)      # #3F9CF2 matches ui_kit ACCENT
ACCENT_DK = (27, 78, 128)
TILE_TOP = (24, 30, 43)
TILE_BOT = (13, 16, 24)
PIN = (63, 156, 242)
CORE = (16, 22, 34)
CORE_LINE = (63, 156, 242)


def rrect(d, box, r, **kw):
    d.rounded_rectangle(box, radius=r, **kw)


img = Image.new("RGBA", (W, W), (0, 0, 0, 0))
# vertical gradient tile
grad = Image.new("RGBA", (W, W))
gp = grad.load()
for y in range(W):
    t = y / W
    c = tuple(int(TILE_TOP[i] + (TILE_BOT[i] - TILE_TOP[i]) * t) for i in range(3)) + (255,)
    for x in range(0, W, 16):
        for dx in range(16):
            if x + dx < W:
                gp[x + dx, y] = c
mask = Image.new("L", (W, W), 0)
md = ImageDraw.Draw(mask)
r = int(0.20 * W)
md.rounded_rectangle([0, 0, W - 1, W - 1], radius=r, fill=255)
img.paste(grad, (0, 0), mask)
d = ImageDraw.Draw(img)

# subtle circuit traces in corners
def trace(points, width):
    for i in range(len(points) - 1):
        d.line([points[i], points[i + 1]], fill=ACCENT + (70,), width=width)
    for p in points:
        d.ellipse([p[0] - width, p[1] - width, p[0] + width, p[1] + width], fill=ACCENT + (90,))

tw = int(0.008 * W)
trace([(0.08 * W, 0.16 * W), (0.22 * W, 0.16 * W), (0.22 * W, 0.28 * W)], tw)
trace([(0.92 * W, 0.84 * W), (0.78 * W, 0.84 * W), (0.78 * W, 0.72 * W)], tw)
trace([(0.84 * W, 0.14 * W), (0.84 * W, 0.26 * W), (0.74 * W, 0.26 * W)], tw)
trace([(0.16 * W, 0.86 * W), (0.16 * W, 0.74 * W), (0.26 * W, 0.74 * W)], tw)

# chip body
cx0, cy0, cx1, cy1 = 0.27 * W, 0.27 * W, 0.73 * W, 0.73 * W
chip_r = int(0.05 * W)
# soft shadow
d.rounded_rectangle([cx0 + 0.012 * W, cy0 + 0.02 * W, cx1 + 0.012 * W, cy1 + 0.02 * W],
                    radius=chip_r, fill=(0, 0, 0, 90))
d.rounded_rectangle([cx0, cy0, cx1, cy1], radius=chip_r, fill=ACCENT + (255,))
# pins (3 per side)
pin_w = int(0.045 * W)
pin_len = int(0.09 * W)
pin_col = PIN + (255,)
for i, f in enumerate((0.30, 0.50, 0.70)):
    cx = cx0 + f * (cx1 - cx0)
    cy = cy0 + f * (cy1 - cy0)
    d.rounded_rectangle([cx - pin_w / 2, cy0 - pin_len, cx + pin_w / 2, cy0], radius=pin_w // 3, fill=pin_col)
    d.rounded_rectangle([cx - pin_w / 2, cy1, cx + pin_w / 2, cy1 + pin_len], radius=pin_w // 3, fill=pin_col)
    d.rounded_rectangle([cx0 - pin_len, cy - pin_w / 2, cx0, cy + pin_w / 2], radius=pin_w // 3, fill=pin_col)
    d.rounded_rectangle([cx1, cy - pin_w / 2, cx1 + pin_len, cy + pin_w / 2], radius=pin_w // 3, fill=pin_col)
# redraw body over pin roots for a clean join
d.rounded_rectangle([cx0, cy0, cx1, cy1], radius=chip_r, fill=ACCENT + (255,))

# inner core
ix0, iy0, ix1, iy1 = 0.375 * W, 0.375 * W, 0.625 * W, 0.625 * W
d.rounded_rectangle([ix0, iy0, ix1, iy1], radius=int(0.035 * W), fill=CORE + (255,),
                    outline=CORE_LINE + (255,), width=max(2, int(0.006 * W)))
# pin-1 dot
dd = int(0.022 * W)
d.ellipse([ix0 + 0.03 * W, iy0 + 0.03 * W, ix0 + 0.03 * W + 2 * dd, iy0 + 0.03 * W + 2 * dd],
          fill=(255, 255, 255, 235))
# core circuit: small squares + traces
sq = int(0.018 * W)
lw = max(2, int(0.007 * W))
pts = [(0.46 * W, 0.46 * W), (0.54 * W, 0.46 * W), (0.54 * W, 0.54 * W)]
for i in range(len(pts) - 1):
    d.line([pts[i], pts[i + 1]], fill=ACCENT + (255,), width=lw)
for (px, py) in pts:
    d.rectangle([px - sq, py - sq, px + sq, py + sq], fill=ACCENT + (255,))

master = img.resize((1024, 1024), Image.LANCZOS)
master.save(os.path.join(OUT, "bcf.png"))
master.resize((256, 256), Image.LANCZOS).save(os.path.join(OUT, "bcf-256.png"))
master.resize((48, 48), Image.LANCZOS).save(os.path.join(OUT, "bcf-48.png"))
master.save(os.path.join(OUT, "bcf.ico"),
            format="ICO", sizes=[(16, 16), (20, 20), (24, 24), (32, 32), (40, 40),
                                 (48, 48), (64, 64), (128, 128), (256, 256)])
print("wrote", sorted(os.listdir(OUT)))
