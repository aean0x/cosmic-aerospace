import json
import pathlib
import sys
from PIL import Image, ImageDraw

ref_path = pathlib.Path(sys.argv[1])
cur_path = pathlib.Path(sys.argv[2])
out_dir = pathlib.Path(sys.argv[3])
out_dir.mkdir(parents=True, exist_ok=True)

REF_LABEL = "WIN7 FIRST-PARTY REF"
CUR_LABEL = "AEROSPACE"

ref_full = Image.open(ref_path).convert("RGB")
cur_screen = Image.open(cur_path).convert("RGB")

# The reference is the bottom-left 411x542 Start Menu + Superbar region.
rw, rh = ref_full.size
sw, sh = cur_screen.size
cur_full = cur_screen.crop((0, max(0, sh - rh), min(rw, sw), sh))


def label_bar(draw, x, y, text):
    draw.text((x + 6, y + 4), text, fill=(180, 235, 255))


def side_by_side(ref_img, cur_img, label_ref=REF_LABEL, label_cur=CUR_LABEL):
    pad = 22
    gap = 12
    w = ref_img.width + gap + cur_img.width
    h = max(ref_img.height, cur_img.height) + pad + 6
    canvas = Image.new("RGB", (max(w + 12, 240), h), (24, 28, 34))
    draw = ImageDraw.Draw(canvas)
    draw.text((6, 4), label_ref, fill=(180, 235, 255))
    draw.text((12 + ref_img.width, 4), label_cur, fill=(255, 220, 140))
    canvas.paste(ref_img, (6, pad))
    canvas.paste(cur_img, (6 + ref_img.width + gap, pad))
    if canvas.width > 1000:
        s = 1000 / canvas.width
        canvas = canvas.resize(
            (1000, max(1, int(round(canvas.height * s)))), Image.Resampling.LANCZOS
        )
    return canvas


def crop2x(img, box):
    x0, y0, x1, y1 = box
    x0 = max(0, min(x0, img.width - 1))
    y0 = max(0, min(y0, img.height - 1))
    x1 = max(x0 + 1, min(x1, img.width))
    y1 = max(y0 + 1, min(y1, img.height))
    c = img.crop((x0, y0, x1, y1))
    return c.resize((c.width * 2, c.height * 2), Image.Resampling.NEAREST)


def save(name, ref_img, cur_img, label_ref=REF_LABEL, label_cur=CUR_LABEL):
    sheet = side_by_side(ref_img, cur_img, label_ref, label_cur)
    sheet.save(out_dir / name)


# 1. Full Start Menu + Superbar bottom-left region.
save("cmp-sm-full.png", ref_full, cur_full)

# 2. Top-left/top-right rounded corners, glass border, overall top frame.
save(
    "cmp-sm-frame-glass.png",
    ref_full.crop((0, 0, rw, min(150, rh))),
    cur_full.crop((0, 0, rw, min(150, rh))),
)

# 3. Left white programs pane + All Programs + search box.
save(
    "cmp-sm-left-pane.png",
    ref_full.crop((5, 25, 272, min(505, rh))),
    cur_full.crop((5, 25, 272, min(505, rh))),
)

# 4. Right dark-glass places pane + separators + shut down split button.
save(
    "cmp-sm-right-pane.png",
    ref_full.crop((265, 25, rw - 5, min(505, rh))),
    cur_full.crop((265, 25, rw - 5, min(505, rh))),
)

# 5. Overhanging user picture tile at top-right (2x nearest-neighbor).
save(
    "cmp-sm-user-tile.png",
    crop2x(ref_full, (280, 0, rw, min(115, rh))),
    crop2x(cur_full, (280, 0, rw, min(115, rh))),
)

# 6. Start Menu <-> Superbar junction + Start Orb state (2x nearest-neighbor).
save(
    "cmp-sm-junction-orb.png",
    crop2x(ref_full, (0, max(0, rh - 145), min(230, rw), rh)),
    crop2x(cur_full, (0, max(0, rh - 145), min(230, rw), rh)),
)
