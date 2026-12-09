#!/usr/bin/env python3
"""Build assets/bcf.icns (Apple icon container) from assets/bcf.png.

Pure-Python: an .icns file is a header plus (type, length, PNG data) chunks.
CI copies this file into BCF.app/Contents/Resources/ on the macOS runner.
"""
import io
import os
import struct

from PIL import Image

ROOT = os.path.join(os.path.dirname(__file__), "..")
master = Image.open(os.path.join(ROOT, "assets", "bcf.png")).convert("RGBA")

# OSType -> pixel size
ICON_TYPES = {
    b"ic10": 1024,
    b"ic09": 512,
    b"ic08": 256,
    b"ic07": 128,
    b"icp6": 64,
    b"icp5": 32,
    b"icp4": 16,
}


def png_bytes(size):
    buf = io.BytesIO()
    master.resize((size, size), Image.LANCZOS).save(buf, format="PNG")
    return buf.getvalue()


chunks = b""
for ostype, size in ICON_TYPES.items():
    data = png_bytes(size)
    chunks += ostype + struct.pack(">I", len(data) + 8) + data

icns = b"icns" + struct.pack(">I", len(chunks) + 8) + chunks
out = os.path.join(ROOT, "assets", "bcf.icns")
with open(out, "wb") as f:
    f.write(icns)
print(f"wrote {out} ({len(icns)} bytes)")
