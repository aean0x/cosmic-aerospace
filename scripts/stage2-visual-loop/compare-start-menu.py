#!/usr/bin/env python3
"""Compare Aero Start Menu capture side-by-side against Win7 reference."""
import pathlib, sys
from PIL import Image
from _img import crop_scale, stack_compare

ref_im = Image.open(sys.argv[1]).convert("RGB")
cur_full = Image.open(sys.argv[2]).convert("RGB")
out_dir = pathlib.Path(sys.argv[3]); out_dir.mkdir(parents=True, exist_ok=True)
rw, rh = ref_im.size; sw, sh = cur_full.size
cur = cur_full.crop((0, max(0, sh - rh), min(rw, sw), sh))

panels = [
    ("cmp-sm-full.png", (0, 0, rw, rh), 1),
    ("cmp-sm-left-pane.png", (5, 25, 272, min(505, rh)), 1),
    ("cmp-sm-right-pane.png", (265, 25, rw - 5, min(505, rh)), 1),
    ("cmp-sm-user-tile.png", (280, 0, rw, min(115, rh)), 2),
    ("cmp-sm-junction-orb.png", (0, max(0, rh - 145), min(230, rw), rh), 2),
]
for fname, box, scale in panels:
    im = stack_compare(crop_scale(ref_im, box, scale), crop_scale(cur, box, scale), "WIN7 FIRST-PARTY REF", "AEROSPACE", horizontal=True)
    im.save(out_dir / fname)
    print(f"saved {fname}: {im.width}x{im.height}")
