import json, pathlib, sys
from PIL import Image, ImageDraw

ref_dir = pathlib.Path(sys.argv[1])
cur_dir = pathlib.Path(sys.argv[2])
out_dir = pathlib.Path(sys.argv[3])
out_dir.mkdir(parents=True, exist_ok=True)

def stack_h(a, b, label_a="ATP 1:1 REF", label_b="AEROSPACE"):
    pad = 22
    w = max(a.width, b.width)
    h = a.height + b.height + pad * 2 + 6
    if w > 800:
        s = 800 / w
        a = a.resize((max(1, int(a.width * s)), max(1, int(a.height * s))), Image.Resampling.NEAREST)
        b = b.resize((max(1, int(b.width * s)), max(1, int(b.height * s))), Image.Resampling.NEAREST)
        w = max(a.width, b.width)
        h = a.height + b.height + pad * 2 + 6
    canvas = Image.new("RGB", (w, h), (24, 28, 34))
    draw = ImageDraw.Draw(canvas)
    draw.text((6, 4), label_a, fill=(180, 235, 255))
    canvas.paste(a, (0, pad))
    y2 = pad + a.height + 6
    draw.text((6, y2 + 4), label_b, fill=(255, 220, 140))
    canvas.paste(b, (0, y2 + pad))
    if canvas.height > 800:
        s = 800 / canvas.height
        canvas = canvas.resize((max(1, int(canvas.width * s)), 800), Image.Resampling.NEAREST)
    return canvas

def crop2x(im, box, scale=2):
    x0, y0, x1, y1 = [max(0, box[0]), max(0, box[1]), min(im.width, box[2]), min(im.height, box[3])]
    c = im.crop((x0, y0, x1, y1))
    if scale > 1: c = c.resize((c.width * scale, c.height * scale), Image.Resampling.NEAREST)
    return c

cur_float = Image.open(cur_dir / "cosmic-floating.png").convert("RGB")
cur_term = Image.open(cur_dir / "cosmic-terminal.png").convert("RGB")
sw, sh = cur_float.size

# Detect active window red close button in cur_float
px = cur_float.load()
best_y, best_x0, best_x1 = None, None, None
for y in range(60, sh - 80):
    run_s = None
    for x in range(150, sw - 20):
        r, g, b = px[x, y]
        if r > 150 and (r - g) > 55 and (r - b) > 55:
            if run_s is None: run_s = x
        else:
            if run_s is not None and (x - run_s) >= 20:
                best_y, best_x0, best_x1 = y, run_s, x; break
            run_s = None
    if best_y is not None: break
if best_y is None:
    act_rx, act_ty, act_lx = 1160, 180, 560
else:
    act_rx, act_ty = best_x1 + 10, best_y - 4
    act_lx = max(0, act_rx - 600)

pairs = [
    ("cmp-start-orb.png", "start-orb-2x.png", crop2x(cur_float, (0, sh - 46, 80, sh), 2)),
    ("cmp-task-pills.png", "task-pills-2x.png", crop2x(cur_float, (48, sh - 44, 340, sh), 2)),
    ("cmp-tray-clock-showdesktop.png", "tray-clock-showdesktop-2x.png", crop2x(cur_float, (sw - 260, sh - 44, sw, sh), 2)),
    ("cmp-superbar-full.png", "superbar-full-1x.png", crop2x(cur_float, (0, sh - 44, sw, sh), 1)),
    ("cmp-window-active-captions.png", "window-active-captions-2x.png", crop2x(cur_float, (act_rx - 140, act_ty - 6, act_rx + 10, act_ty + 42), 2)),
    ("cmp-window-active-topleft.png", "window-active-topleft-2x.png", crop2x(cur_float, (act_lx - 8, act_ty - 6, act_lx + 280, act_ty + 42), 2)),
    ("cmp-terminal-full.png", "terminal-full-1x.png", crop2x(cur_term, (150, 0, sw - 150, sh - 40), 1)),
]
for out_name, ref_crop_name, cur_im in pairs:
    ref_im = Image.open(ref_dir / "crops" / ref_crop_name).convert("RGB")
    comp = stack_h(ref_im, cur_im)
    comp.save(out_dir / out_name)
    print(f"  saved {out_name}: {comp.width}x{comp.height}")
