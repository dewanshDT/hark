#!/usr/bin/env python3
"""Checks a grim screenshot of the overlay over a solid orange background.

The band is #080808 at 80% over (255,136,0), so a translucent band reads about (57,33,0); an
opaque one would read (8,8,8). Pixels outside the overlay must still be the background."""
import sys
from PIL import Image

img = Image.open(sys.argv[1]).convert("RGB")
w, h = img.size
bg = (255, 136, 0)
px = img.load()
assert px[5, 5] == bg, f"background changed: {px[5, 5]}"
tinted = sum(1 for y in range(h) for x in range(w) if 35 <= px[x, y][0] <= 85 and 15 <= px[x, y][1] <= 55 and px[x, y][2] <= 10)
dark = sum(1 for y in range(h) for x in range(w) if px[x, y] == (8, 8, 8))
white = sum(1 for y in range(h) for x in range(w) if min(px[x, y]) > 230)
print(f"{w}x{h} tinted-band={tinted} opaque-black={dark} white-text={white}")
assert tinted > 5000, "no translucent band found"
assert dark < tinted // 20, "band is opaque"
assert white > 200, "caption text missing"
