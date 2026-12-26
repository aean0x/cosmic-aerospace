#!/usr/bin/env python3
"""Shared Pillow helpers for Stage 2 visual comparison, metrics, and polish checks."""
from __future__ import annotations
import pathlib
from PIL import Image, ImageDraw
MAX_CROP_DIM = 800

def luma(rgb: tuple[int, int, int]) -> float: return (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) / 255.0
def saturation(rgb: tuple[int, int, int]) -> float: mx, mn = max(rgb), min(rgb); return 0.0 if mx == 0 else (mx - mn) / mx
def clamp_box(im: Image.Image, box) -> tuple[int, int, int, int]:
    w, h = im.size; x0, y0 = max(0, min(w - 1, box[0])), max(0, min(h - 1, box[1]))
    return (x0, y0, max(x0 + 1, min(w, box[2])), max(y0 + 1, min(h, box[3])))
def mean_luma_row(im: Image.Image, x0: int, x1: int, y: int) -> float:
    y, x0, x1 = max(0, min(im.height - 1, y)), max(0, x0), min(im.width, x1)
    return 0.0 if x1 <= x0 else sum(luma(im.getpixel((x, y))) for x in range(x0, x1)) / (x1 - x0)
def mean_luma_col(im: Image.Image, x: int, y0: int, y1: int) -> float:
    x, y0, y1 = max(0, min(im.width - 1, x)), max(0, y0), min(im.height, y1)
    return 0.0 if y1 <= y0 else sum(luma(im.getpixel((x, y))) for y in range(y0, y1)) / (y1 - y0)
def find_red_close_box(im: Image.Image):
    w, h, px = im.width, im.height, im.load()
    pts = [(x, y) for y in range(4, min(h - 48, 360)) for x in range(60, w - 4) if px[x, y][0] > 140 and px[x, y][0] - max(px[x, y][1], px[x, y][2]) > 45]
    if len(pts) < 120: return None
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]; return (min(xs), min(ys), max(xs), max(ys))
def crop_scale(im: Image.Image, box, scale: int = 2) -> Image.Image:
    c = im.crop(clamp_box(im, box)); return c if scale == 1 else c.resize((c.width * scale, c.height * scale), Image.Resampling.NEAREST)
def stack_compare(a: Image.Image, b: Image.Image, la: str, lb: str, horizontal: bool = False, max_w: int = 800) -> Image.Image:
    pad, gap, bg = 22, 12, (24, 28, 34)
    if horizontal:
        cv = Image.new("RGB", (a.width + b.width + gap, max(a.height, b.height) + pad), bg); dr = ImageDraw.Draw(cv)
        dr.text((6, 4), la, fill=(180, 235, 255)); dr.text((a.width + gap + 6, 4), lb, fill=(255, 220, 140)); cv.paste(a, (0, pad)); cv.paste(b, (a.width + gap, pad))
    else:
        mw = max(a.width, b.width)
        if max_w and mw > max_w:
            sc = max_w / mw; a = a.resize((max(1, int(a.width * sc)), max(1, int(a.height * sc))), Image.Resampling.NEAREST); b = b.resize((max(1, int(b.width * sc)), max(1, int(b.height * sc))), Image.Resampling.NEAREST); mw = max(a.width, b.width)
        cv = Image.new("RGB", (mw, a.height + b.height + pad * 2), bg); dr = ImageDraw.Draw(cv)
        dr.text((6, 4), la, fill=(180, 235, 255)); cv.paste(a, (0, pad)); dr.text((6, pad + a.height + 4), lb, fill=(255, 220, 140)); cv.paste(b, (0, pad * 2 + a.height))
    if max_w and max(cv.width, cv.height) > max_w:
        sc = max_w / max(cv.width, cv.height); cv = cv.resize((max(1, int(cv.width * sc)), max(1, int(cv.height * sc))), Image.Resampling.NEAREST)
    return cv
def crop_diff_metrics(pa: str | pathlib.Path, pb: str | pathlib.Path, box) -> dict:
    a, b = list(Image.open(pa).convert("RGB").crop(box).getdata()), list(Image.open(pb).convert("RGB").crop(box).getdata())
    n = max(1, len(a)); ds = [abs(x[0]-y[0]) + abs(x[1]-y[1]) + abs(x[2]-y[2]) for x, y in zip(a, b)]; ch = sum(d > 18 for d in ds)
    return {"mean_abs_rgb": round(sum(ds) / (3.0 * n), 3), "changed_px": ch, "changed_pct": round(100.0 * ch / n, 3)}
def save_compares(out_dir: pathlib.Path, items, la: str, lb: str, horizontal: bool = False):
    out_dir.mkdir(parents=True, exist_ok=True)
    for fname, ref_im, cur_im in items:
        im = stack_compare(ref_im, cur_im, la, lb, horizontal=horizontal)
        im.save(out_dir / fname); print(f"saved {fname}: {im.width}x{im.height}")
