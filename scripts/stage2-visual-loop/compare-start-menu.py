#!/usr/bin/env python3
"""Compare Aero Start Menu capture side-by-side against Win7 reference."""
import pathlib, sys
from PIL import Image
from _img import crop_scale, save_compares

ref_im = Image.open(sys.argv[1]).convert("RGB")
cur_full = Image.open(sys.argv[2]).convert("RGB")
rw, rh = ref_im.size; sw, sh = cur_full.size
cur = cur_full.crop((0, max(0, sh - rh), min(rw, sw), sh))
panels = [
    ("cmp-sm-full.png", (0, 0, rw, rh), 1),
    ("cmp-sm-left-pane.png", (5, 25, 272, min(505, rh)), 1),
    ("cmp-sm-right-pane.png", (265, 25, rw - 5, min(505, rh)), 1),
    ("cmp-sm-user-tile.png", (280, 0, rw, min(115, rh)), 2),
    ("cmp-sm-junction-orb.png", (0, max(0, rh - 145), min(230, rw), rh), 2),
]
save_compares(pathlib.Path(sys.argv[3]), [(f, crop_scale(ref_im, b, s), crop_scale(cur, b, s)) for f, b, s in panels], "WIN7 FIRST-PARTY REF", "AEROSPACE", horizontal=True)
