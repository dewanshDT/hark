#!/usr/bin/env python3
"""Builds the Windows .ico from assets/icon. Needs rsvg-convert and Pillow.

usage: scripts/make-windows-ico.py [OUT.ico]   (default: app/windows/runner/resources/app_icon.ico)
"""
import io
import struct
import subprocess
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SIZES = (16, 20, 24, 32, 40, 48, 64, 256)
SMALL_UP_TO = 24


def render(size: int) -> Image.Image:
    name = "hark-small.svg" if size <= SMALL_UP_TO else "hark.svg"
    png = subprocess.run(
        ["rsvg-convert", "-w", str(size), "-h", str(size), str(ROOT / "assets/icon" / name)],
        check=True,
        capture_output=True,
    ).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def bmp_entry(img: Image.Image) -> bytes:
    w, h = img.size
    px = img.load()
    rows = b"".join(
        b"".join(bytes((px[x, y][2], px[x, y][1], px[x, y][0], px[x, y][3])) for x in range(w))
        for y in range(h - 1, -1, -1)
    )
    mask_row = ((w + 31) // 32) * 4
    header = struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0, len(rows), 0, 0, 0, 0)
    return header + rows + bytes(mask_row * h)


def png_entry(img: Image.Image) -> bytes:
    buf = io.BytesIO()
    img.save(buf, "PNG", optimize=True)
    return buf.getvalue()


def main() -> None:
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "app/windows/runner/resources/app_icon.ico"
    entries = []
    for size in SIZES:
        img = render(size)
        entries.append((size, png_entry(img) if size >= 256 else bmp_entry(img)))
    data = struct.pack("<HHH", 0, 1, len(entries))
    offset = 6 + 16 * len(entries)
    for size, blob in entries:
        dim = 0 if size >= 256 else size
        data += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(blob), offset)
        offset += len(blob)
    out.write_bytes(data + b"".join(b for _, b in entries))


if __name__ == "__main__":
    main()
