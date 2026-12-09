#!/usr/bin/env python3
"""Compose the BCF poster entirely procedurally (Pillow).

Dark tech poster: gradient navy, glowing circuit traces radiating from a
large chip, BCF icon, title, OS pills (Windows / macOS / Linux), URL.

usage: make_poster.py [out_png]   (defaults to assets/poster-bcf.png)
"""
import glob
import math
import random
import sys

from PIL import Image, ImageDraw, ImageFilter, ImageFont

OUT = sys.argv[1] if len(sys.argv) > 1 else "assets/poster-bcf.png"
ICON = "assets/bcf.png"
W, H = 2000, 2828

ACCENT = (63, 156, 242)
WHITE = (246, 249, 255)
MUTED = (168, 182, 205)
TOP = (13, 16, 24)
BOT = (19, 26, 42)

random.seed(42)


def find_font(bold=True, size=80):
    suffix = "Bold" if bold else "Regular"
    suffix2 = "-Bold" if bold else "-Regular"
    for pat in ("/usr/share/fonts/**/DejaVuSans{}.ttf",
                "/usr/share/fonts/**/LiberationSans-{}.ttf",
                "/usr/share/fonts/**/NotoSans-{}.ttf",
                "/usr/share/fonts/**/FreeSans{}.ttf"):
        for cand in glob.glob(pat.format(suffix), recursive=True) + glob.glob(
                pat.format(suffix2), recursive=True):
            try:
                return ImageFont.truetype(cand, size)
            except Exception:
                continue
    return ImageFont.load_default(size=size)


def centered(draw, y, text, font, fill, spacing=0):
    if spacing == 0:
        draw.text((W / 2, y), text, font=font, fill=fill, anchor="ma")
        return
    widths = [draw.textlength(c, font=font) for c in text]
    total = sum(widths) + spacing * (len(text) - 1)
    x = (W - total) / 2
    for c, cw in zip(text, widths):
        draw.text((x, y), c, font=font, fill=fill, anchor="la")
        x += cw + spacing


# ---------- background gradient ----------
img = Image.new("RGB", (W, H))
px = img.load()
for yy in range(H):
    t = yy / H
    c = tuple(int(TOP[i] + (BOT[i] - TOP[i]) * t) for i in range(3))
    for xx in range(W):
        px[xx, yy] = c
img = img.convert("RGBA")

# soft radial glow behind chip centre
glow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
gd = ImageDraw.Draw(glow)
cx, cy = W // 2, 1450
for r, a in [(620, 26), (470, 38), (330, 55), (210, 75)]:
    gd.ellipse([cx - r, cy - r, cx + r, cy + r], fill=ACCENT + (a,))
glow = glow.filter(ImageFilter.GaussianBlur(90))
img.alpha_composite(glow)

# ---------- dot grid corners ----------
dots = Image.new("RGBA", (W, H), (0, 0, 0, 0))
dd = ImageDraw.Draw(dots)
for gx in range(90, 620, 54):
    for gy in range(90, 560, 54):
        dd.ellipse([gx - 4, gy - 4, gx + 4, gy + 4], fill=ACCENT + (52,))
for gx in range(W - 620, W - 90, 54):
    for gy in range(H - 560, H - 90, 54):
        dd.ellipse([gx - 4, gy - 4, gx + 4, gy + 4], fill=ACCENT + (52,))
img.alpha_composite(dots)

# ---------- circuit traces radiating from chip ----------
chip_cx, chip_cy = W // 2, 1410
traces = Image.new("RGBA", (W, H), (0, 0, 0, 0))
td = ImageDraw.Draw(traces)
for _ in range(46):
    ang = random.uniform(0, 2 * math.pi)
    # orthogonal walk: alternate horizontal/vertical segments
    x = chip_cx + int(math.cos(ang) * 560)
    y = chip_cy + int(math.sin(ang) * 560)
    horiz = random.random() < 0.5
    pts = [(x, y)]
    length_left = random.randint(280, 780)
    alpha = random.randint(45, 130)
    width = random.choice([4, 5, 5, 7])
    while length_left > 0:
        step = min(length_left, random.randint(90, 320))
        if horiz:
            x += step if random.random() < 0.72 else -step
        else:
            y += step if random.random() < 0.72 else -step
        x = max(30, min(W - 30, x))
        y = max(30, min(H - 30, y))
        pts.append((x, y))
        length_left -= step
        horiz = not horiz
    td.line(pts, fill=ACCENT + (alpha,), width=width, joint="curve")
    ex, ey = pts[-1]
    r = random.randint(7, 13)
    td.ellipse([ex - r, ey - r, ex + r, ey + r], outline=ACCENT + (min(255, alpha + 70),),
               width=4)
    td.ellipse([ex - 3, ey - 3, ex + 3, ey + 3], fill=ACCENT + (200,))
img.alpha_composite(traces)
img.alpha_composite(traces.filter(ImageFilter.GaussianBlur(10)))  # glow pass

d = ImageDraw.Draw(img)

# HUD corner brackets
def bracket(x, y, sx, sy, ln=120, alpha=150, wdt=6):
    d.line([(x, y + sy * ln), (x, y), (x + sx * ln, y)], fill=ACCENT + (alpha,), width=wdt)

bracket(46, 46, 1, 1)
bracket(W - 46, 46, -1, 1)
bracket(46, H - 46, 1, -1)
bracket(W - 46, H - 46, -1, -1)

# ---------- big chip (icon) with shadow ----------
icon = Image.open(ICON).convert("RGBA")
icon = icon.resize((940, 940), Image.LANCZOS)
shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
sd = ImageDraw.Draw(shadow)
sd.rounded_rectangle([chip_cx - 470, chip_cy - 430, chip_cx + 470, chip_cy + 510],
                     radius=190, fill=(0, 0, 0, 150))
img.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(45)))
img.paste(icon, (chip_cx - 470, chip_cy - 470), icon)
d = ImageDraw.Draw(img)

# ---------- text block (top) ----------
y = 205
centered(d, y, "BCF", find_font(True, 300), WHITE)
centered(d, y + 365, "BIOS CREATOR AND FIXER", find_font(True, 88), ACCENT, spacing=8)
d.rounded_rectangle([W / 2 - 320, y + 520, W / 2 + 320, y + 531], radius=5,
                    fill=ACCENT + (255,))

# ---------- text block (below chip) ----------
# soft scrims so traces never cross the words
scrim = Image.new("RGBA", (W, H), (0, 0, 0, 0))
sd2 = ImageDraw.Draw(scrim)
sd2.rectangle([0, 1935, W, 2345], fill=TOP + (150,))
sd2.rectangle([0, 2470, W, 2680], fill=TOP + (140,))
img.alpha_composite(scrim.filter(ImageFilter.GaussianBlur(45)))
d = ImageDraw.Draw(img)
y2 = 1985
centered(d, y2, "Inspect  •  Compare  •  Extract  •  Repair",
         find_font(True, 64), WHITE)
centered(d, y2 + 95, "The free, open-source firmware toolkit for every machine",
         find_font(False, 52), MUTED)

# OS pills (hero element)
os_font = find_font(True, 66)
labels = ["Windows", "macOS", "Linux"]
widths = [d.textlength(t, font=os_font) + 150 for t in labels]
gap = 48
total = sum(widths) + gap * 2
x = (W - total) / 2
py = y2 + 265
for t, wdt in zip(labels, widths):
    box = [x, py, x + wdt, py + 128]
    d.rounded_rectangle(box, radius=64, fill=ACCENT + (38,),
                        outline=ACCENT + (255,), width=6)
    d.text(((box[0] + box[2]) / 2, py + 26), t, font=os_font, fill=WHITE, anchor="ma")
    x += wdt + gap

centered(d, py + 185, "FREE  •  OPEN SOURCE  •  OFFLINE  •  NO LICENCE KEY",
         find_font(True, 44), ACCENT, spacing=3)

# ---------- bottom ----------
by = H - 300
centered(d, by, "Download free at", find_font(False, 52), MUTED)
centered(d, by + 78, "github.com/mohaaw/bcf", find_font(True, 76), WHITE)

img.convert("RGB").save(OUT, quality=96)
print("wrote", OUT, img.size)
