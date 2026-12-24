#!/usr/bin/env python3
"""Compare 1:1 Aero captures against ATP reference under <=800x800 constraints."""
import pathlib, sys
from PIL import Image
from _img import crop_scale, stack_compare

ref_dir, cur_dir, out_dir = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])
out_dir.mkdir(parents=True, exist_ok=True)
cur_foot = Image.open(cur_dir / "foot-active.png").convert("RGB")
cur_term = Image.open(cur_dir / "cosmic-terminal.png").convert("RGB")
sw, sh = cur_foot.size
ax, ay = 180, 110
crops = [
    ("cmp-superbar-full.png", "superbar-full-1x.png", crop_scale(cur_foot, (0, sh - 44, sw, sh), 1)),
    ("cmp-window-active-captions.png", "window-active-captions-2x.png", crop_scale(cur_foot, (ax - 140, ay, ax + 10, ay + 42), 2)),
    ("cmp-window-active-topleft.png", "window-active-topleft-2x.png", crop_scale(cur_foot, (ax - 8, ay - 6, ax + 280, ay + 42), 2)),
    ("cmp-terminal-full.png", "terminal-full-1x.png", crop_scale(cur_term, (150, 0, sw - 150, sh - 40), 1)),
]
for out_name, ref_name, cur_im in crops:
    ref_im = Image.open(ref_dir / "crops" / ref_name).convert("RGB")
    cmp = stack_compare(ref_im, cur_im, "ATP 1:1 REF", "AEROSPACE")
    cmp.save(out_dir / out_name)
    print(f"saved {out_name}: {cmp.width}x{cmp.height}")
