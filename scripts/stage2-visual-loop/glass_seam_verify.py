#!/usr/bin/env python3
"""Corner-anchored mathematical pixel verifier for Aero glass borders.

Checks (all sample positions are offsets from the detected outer frame corners
(x0, y0) top-left and (x1, y0) top-right, never absolute screen coordinates):

  seam             1-2 px dark/bright spikes and slope kinks across the left/right
                   glass rim -> client transition, rim vs titlebar colour-tone parity,
                   and outer 1 px shadow lines just outside the frame.
  taskbar-parity   window glass (rim + titlebar) vs Superbar glass.
  caption-glow     hovered: top border row y0 above the hovered caption button must be
                   illuminated by the glow.  idle: no stray box/glow below the caption
                   strip (y0+22 .. y0+28, kept inside the glass titlebar).
  glass-border     does the frame (window, popup, flyout, jump list, launcher) carry an
                   Aero glass border: inward from the outer stroke, a specular highlight
                   at +1 px and a tinted glass rim band at +2..+6 px that is darker than
                   the highlight. Auto-detected, or limited by --roi / given by --bbox.
  freshness        refuse captures older than --min-mtime.

Exit status: 0 pass, 1 fail, 2 inconclusive / usage error.
Reuses scripts/stage2-visual-loop/_img.py for luma, saturation and scaled crops.
"""
from __future__ import annotations

import argparse
import colorsys
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _img import clamp_box, crop_scale, luma, saturation  # noqa: E402

# Fixed Aero frame geometry (px from the outer frame corner), measured on nested captures.
RIM = 8                 # glass rim width on left/right (outer stroke + bevel + 6 px glass)
TITLEBAR_H = 28         # titlebar band bottom offset
CAPTION_STRIP_H = 20    # caption button sprite height
BELOW_BAND = (22, 28)   # idle stray-box band below the caption strip
CAPTION_ZONE = 118      # caption buttons live within x1-118 .. x1

TH = {
    "spike_dark": 12.0,       # valley depth (luma 0-255) of a 1-2 px dark line
    "spike_bright": 18.0,     # peak height of a 1-2 px bright line
    "kink": 1.5,              # slope change (luma/px) at a glow cutoff edge
    "shadow_out": 8.0,        # outer shadow line just outside the frame
    "tone_dl": 40.0,          # rim vs titlebar |dL|
    "tone_drgb": 60.0,        # rim vs titlebar mean |dRGB|
    "taskbar_dl": 45.0,       # window glass vs taskbar glass |dL|
    "taskbar_ds": 0.22,       # window glass vs taskbar glass |dS|
    "glow_dl": 60.0,          # hovered border-row luma jump
    "idle_edge": 25.0,        # stray vertical edge below caption strip
    "idle_fill": 14.0,        # stray filled box deviation below caption strip
}


def load(path: str) -> np.ndarray:
    return np.asarray(Image.open(path).convert("RGB")).astype(np.float64)


def L_of(rgb: np.ndarray) -> np.ndarray:
    return rgb @ np.array([0.2126, 0.7152, 0.0722])


def hsl(rgb) -> tuple[float, float, float]:
    h, l, s = colorsys.rgb_to_hls(*[float(c) / 255.0 for c in rgb])
    return (round(h * 360.0, 1), round(s, 4), round(l, 4))


def r2(v):
    return None if v is None else round(float(v), 2)


# ---------------------------------------------------------------- geometry
def _longest_run(mask: np.ndarray) -> tuple[int, int, int]:
    best = (0, 0, 0)
    start = None
    for i, v in enumerate(list(mask) + [False]):
        if v and start is None:
            start = i
        elif not v and start is not None:
            if i - start > best[0]:
                best = (i - start, start, i - 1)
            start = None
    return best


def detect_top(L: np.ndarray):
    """Top outer stroke row y0: dark row immediately followed by a bright bevel row,
    forming the longest horizontal run in the upper part of the image."""
    H, W = L.shape
    best = None
    for y in range(0, int(H * 0.6)):
        d = L[y + 1] - L[y]
        run, a, b = _longest_run(d > 45)
        if run < 60:
            continue
        seg_dark = np.median(L[y, a:b + 1])
        seg_bev = np.median(L[y + 1, a:b + 1])
        if seg_bev < 120 or seg_dark > 125:
            continue
        score = run
        if best is None or score > best[0]:
            best = (score, y, a, b)
    return best


def _side_edges(L: np.ndarray, y_from: int, y_to: int):
    """Return (left_x, right_x) outer stroke columns from vertical profiles."""
    H, W = L.shape
    y_from, y_to = max(0, y_from), min(H, y_to)
    if y_to - y_from < 12:
        return None, None
    prof = np.median(L[y_from:y_to], axis=0)
    left = right = None
    for x in range(0, W - 2):
        if prof[x] < 125 and prof[x + 1] - prof[x] > 45 and prof[x + 1] > 120:
            left = x
            break
    for x in range(W - 1, 1, -1):
        if prof[x] < 125 and prof[x - 1] - prof[x] > 45 and prof[x - 1] > 120:
            right = x
            break
    if left is not None and left >= 1 and prof[left - 1] < prof[left] - 8:
        left -= 1
    if right is not None and right + 1 < W and prof[right + 1] < prof[right] - 8:
        right += 1
    return left, right


def detect_frame(img: np.ndarray, bbox=None) -> dict:
    L = L_of(img)
    H, W = L.shape
    if bbox:
        x0, y0, x1, y1 = bbox
        return {"x0": x0, "y0": y0, "x1": x1, "y1": y1, "source": "bbox",
                "left_found": x0 is not None and x0 >= 3, "right_found": x1 is not None and x1 <= W - 3}
    top = detect_top(L)
    if top is None:
        return {"x0": None, "y0": None, "x1": None, "source": "undetected"}
    _, y0, a, b = top
    # Rounded CSD corners: the stroke row can be partly blended, so the dark->bevel
    # jump lands one row low. The outer stroke is the darker of the two rows.
    if y0 >= 1 and np.median(L[y0 - 1, a:b + 1]) < np.median(L[y0, a:b + 1]) - 8:
        y0 -= 1
    # side strokes: sample well below the titlebar where the frame edge is straight
    left, right = _side_edges(L, y0 + 40, min(H - 2, y0 + 400))
    # corner positions: the outer stroke at the corner may be rounded; use the side
    # stroke column if it lies within the top run's extent neighbourhood.
    x0 = left if left is not None else a
    x1 = right if right is not None else b
    left_ok = left is not None and a > 1
    right_ok = right is not None and b < W - 2
    if left is not None and abs(left - a) > 12:
        left_ok = False
    if right is not None and abs(right - b) > 12:
        right_ok = False
    return {"x0": int(x0), "y0": int(y0), "x1": int(x1), "source": "auto",
            "top_run": [int(a), int(b)], "left_found": bool(left_ok), "right_found": bool(right_ok)}


# ---------------------------------------------------------------- profiles
def col_profile(img: np.ndarray, xa: int, xb: int, ya: int, yb: int) -> np.ndarray:
    """Median RGB per column over rows [ya, yb)."""
    H, W = img.shape[:2]
    xa, xb, ya, yb = max(0, xa), min(W, xb), max(0, ya), min(H, yb)
    if xb <= xa or yb <= ya:
        return np.zeros((0, 3))
    return np.median(img[ya:yb, xa:xb], axis=0)


def row_profile(img: np.ndarray, ya: int, yb: int, xa: int, xb: int) -> np.ndarray:
    H, W = img.shape[:2]
    xa, xb, ya, yb = max(0, xa), min(W, xb), max(0, ya), min(H, yb)
    if xb <= xa or yb <= ya:
        return np.zeros((0, 3))
    return np.median(img[ya:yb, xa:xb], axis=1)


def spikes(prof_l: np.ndarray, xs: list[int], lo: int, hi: int):
    """Find 1-2 px dark valleys / bright peaks in prof_l (indexed from xs[0])."""
    out = []
    base = xs[0]
    for x in range(lo, hi + 1):
        i = x - base
        for w in (1, 2):
            if i - 1 < 0 or i + w >= len(prof_l):
                continue
            left, right = prof_l[i - 1], prof_l[i + w]
            mid = float(np.min(prof_l[i:i + w]))
            midmax = float(np.max(prof_l[i:i + w]))
            if w == 2:
                mid = float(np.max(prof_l[i:i + w]))      # both pixels must be dark
                midmax = float(np.min(prof_l[i:i + w]))   # both pixels must be bright
            depth = min(left, right) - mid
            height = midmax - max(left, right)
            if depth >= TH["spike_dark"]:
                out.append({"x": x, "width": w, "kind": "dark", "depth": r2(depth)})
            if height >= TH["spike_bright"]:
                out.append({"x": x, "width": w, "kind": "bright", "depth": r2(height)})
    # dedupe by x keeping strongest
    best = {}
    for s in out:
        k = (s["x"], s["kind"])
        if k not in best or s["depth"] > best[k]["depth"]:
            best[k] = s
    return sorted(best.values(), key=lambda s: -s["depth"])


def kink(prof_l: np.ndarray, xs: list[int], lo: int, hi: int, w: int = 4):
    base = xs[0]
    best = (0.0, None)
    for x in range(lo, hi + 1):
        i = x - base
        if i - w < 0 or i + w >= len(prof_l):
            continue
        sl = (prof_l[i] - prof_l[i - w]) / w
        sr = (prof_l[i + w] - prof_l[i]) / w
        k = abs(sr - sl)
        if k > best[0]:
            best = (float(k), x)
    return best


def tone(a: np.ndarray, b: np.ndarray) -> dict:
    ha, hb = hsl(a), hsl(b)
    dh = abs(ha[0] - hb[0])
    dh = min(dh, 360 - dh)
    return {"a_rgb": [int(round(v)) for v in a], "b_rgb": [int(round(v)) for v in b],
            "d_rgb": r2(np.mean(np.abs(np.asarray(a) - np.asarray(b)))),
            "d_luma": r2(L_of(np.asarray(a)) - L_of(np.asarray(b))),
            "d_hue": r2(dh), "d_sat": r2(ha[1] - hb[1]), "d_hsl_l": r2(ha[2] - hb[2])}


# ---------------------------------------------------------------- checks
def _outside_shadow(prof_l: np.ndarray, xs: list[int], outer_far: int, outer_near: int, stroke: int):
    """1 px shadow line just outside the outer stroke: outer_near darker than outer_far
    by >= shadow_out. Compared only against the wallpaper side, never the stroke."""
    base = xs[0]
    try:
        far, near = prof_l[outer_far - base], prof_l[outer_near - base]
    except IndexError:
        return None
    d = float(far - near)
    return {"pos": outer_near, "depth": r2(d)} if d >= TH["shadow_out"] else None


def _glass_edge(prof_l, xs, start, stop, step):
    """Walk inward from start toward stop; return the position where a sustained tone
    step (tab / client content edge) begins, else None."""
    base = xs[0]
    x = start
    while (stop - x) * step > 0:
        i = x - base
        j = i + step
        k = j + step
        if j < 0 or k < 0 or j >= len(prof_l) or k >= len(prof_l):
            break
        if abs(prof_l[j] - prof_l[i]) > 30 and abs(prof_l[k] - prof_l[i]) > 30:
            return j + base
        x += step
    return None


def check_seam(img: np.ndarray, fr: dict) -> dict:
    L = L_of(img)
    H, W = L.shape
    x0, y0, x1 = fr["x0"], fr["y0"], fr["x1"]
    res = {"status": "pass", "findings": [], "sides": {}}
    bands = {
        # titlebar rows beside the caption strip (left side only; right side holds caption buttons)
        # rows below the 20 px caption strip but still inside the glass titlebar band
        # (processed first: it is free of icons/title glyphs and confirms titlebar spikes)
        "below_captions": (y0 + 21, y0 + 28),
        "titlebar": (y0 + 4, y0 + CAPTION_STRIP_H),
    }
    sides = []
    if fr.get("left_found", True) and x0 is not None and x0 >= 3:
        sides.append("left")
    if fr.get("right_found", True) and x1 is not None and x1 <= W - 3:
        sides.append("right")
    if not sides:
        return {"status": "inconclusive", "note": "no side frame edge available"}
    for side in sides:
        for bname, (ya, yb) in bands.items():
            if side == "right" and bname == "titlebar":
                continue
            if side == "left":
                xa, xb = x0 - 3, x0 + 20
            else:
                xa, xb = x1 - 19, x1 + 4
            prof = col_profile(img, xa, xb, ya, yb)
            if len(prof) == 0:
                continue
            pl = L_of(prof)
            xs = list(range(max(0, xa), max(0, xa) + len(prof)))
            if side == "left":
                lo = x0 + 3
                edge = _glass_edge(pl, xs, x0 + 8, x0 + 17, 1)
                hi = min(x0 + 15, edge - 1) if edge is not None else x0 + 15
            else:
                hi = x1 - 3
                edge = _glass_edge(pl, xs, x1 - 8, x1 - 17, -1)
                lo = max(x1 - 15, edge + 1) if edge is not None else x1 - 15
            sp = spikes(pl, xs, lo, hi) if hi >= lo else []
            # kink window (4 px each side) must stay inside the glass: not the bevel
            # (x0+1 / x1-1) and not a tab/content edge.
            if side == "left":
                k_lo, k_hi = max(lo + 1, x0 + 2 + 4), hi - 1
                if edge is not None:
                    k_hi = min(k_hi, edge - 1 - 4)
            else:
                k_lo, k_hi = lo + 1, min(hi - 1, x1 - 3 - 4)   # x+4 stays left of the bevel at x1-2
                if edge is not None:
                    k_lo = max(k_lo, edge + 1 + 4)
            k, kx = kink(pl, xs, k_lo, k_hi) if k_hi >= k_lo else (0.0, None)
            if side == "left":
                osh = _outside_shadow(pl, xs, x0 - 3, x0 - 1, x0)
            else:
                osh = _outside_shadow(pl, xs, x1 + 3, x1 + 1, x1)
            entry = {"band_rows": [int(ya), int(yb)], "scan": [int(lo), int(hi)], "content_edge": edge,
                     "profile": {str(x): r2(pl[x - xs[0]]) for x in xs},
                     "spikes": sp, "kink": r2(k), "kink_x": kx, "outer_shadow": osh}
            if side == "left" and bname == "titlebar":
                rim = np.median(prof[(x0 + 3) - xs[0]:(x0 + 7) - xs[0]], axis=0)
                t_hi = min(x0 + 16, hi + 1)
                tb = np.median(prof[(x0 + 9) - xs[0]:t_hi - xs[0]], axis=0) if t_hi > x0 + 10 else None
                if tb is not None:
                    t = tone(rim, tb)
                    entry["tone_rim_vs_titlebar"] = t
                    if abs(t["d_luma"]) > TH["tone_dl"] or t["d_rgb"] > TH["tone_drgb"]:
                        res["findings"].append(f"left titlebar: rim vs titlebar tone mismatch dL {t['d_luma']} dRGB {t['d_rgb']} dHue {t['d_hue']} dSat {t['d_sat']}")
            res["sides"][f"{side}:{bname}"] = entry
            if side == "left" and bname == "titlebar":
                below = res["sides"].get("left:below_captions")
                if below is not None:
                    bx = {t["x"] for t in below["spikes"]}
                    dropped = [t for t in sp if not any(abs(t["x"] - q) <= 1 for q in bx)]
                    if dropped:
                        entry["glyph_spikes_ignored"] = dropped
                    sp = [t for t in sp if any(abs(t["x"] - q) <= 1 for q in bx)]
            anchor = x0 if side == "left" else x1
            an = "x0" if side == "left" else "x1"
            for s in sp:
                off = s["x"] - anchor
                res["findings"].append(f"{side} {bname}: {s['width']}px {s['kind']} spike at x={s['x']} (offset {off:+d} from {an}) depth {s['depth']}")
            if side == "right" and bname == "below_captions" and k >= TH["kink"] and not sp:
                res["findings"].append(f"{side} {bname}: slope kink {r2(k)} luma/px at x={kx} (offset {kx - anchor:+d} from {an}, cutoff edge)")
            if osh:
                res["findings"].append(f"{side} {bname}: outer shadow line at x={osh['pos']} depth {osh['depth']}")
    # top outer shadow line (row y0-1) vs wallpaper two rows above
    xa, xb = (x0 if x0 is not None else 0) + 20, (x1 if x1 is not None else W) - 20
    if xb > xa + 10 and y0 >= 3:
        rp = row_profile(img, y0 - 3, y0 + 3, xa, xb)
        rl = L_of(rp)
        ys = list(range(y0 - 3, y0 - 3 + len(rp)))
        osh = _outside_shadow(rl, ys, y0 - 3, y0 - 1, y0)
        res["top_outer"] = {"profile": {str(y): r2(rl[y - ys[0]]) for y in ys}, "outer_shadow": osh}
        if osh:
            res["findings"].append(f"top: outer shadow line at y={osh['pos']} depth {osh['depth']}")
    if res["findings"]:
        res["status"] = "fail"
    return res


def find_taskbar_top(L: np.ndarray):
    H, W = L.shape
    best = None
    for y in range(H - 70, H - 6):
        m0 = np.median(L[y, W // 4: 3 * W // 4])
        m1 = np.median(L[y + 1, W // 4: 3 * W // 4])
        if m0 < 80 and m1 - m0 > 60 and (best is None or m1 - m0 > best[0]):
            best = (m1 - m0, y)
    return None if best is None else best[1]


def check_taskbar(img: np.ndarray, fr: dict) -> dict:
    """Window glass vs Superbar glass.

    Samples, in the glyph-free band below the caption strip (y0+21..y0+28):
      rim      compositor glass rim, x0+3..x0+6 (or x1-6..x1-3)
      titlebar client titlebar glass just inside the rim, x0+9..x0+14 (or x1-14..x1-9),
               stopping before a tab / content edge.
    Both are compared with the Superbar glass (rows H-35..H-10).
    """
    L = L_of(img)
    H, W = L.shape
    x0, y0, x1 = fr["x0"], fr["y0"], fr["x1"]
    tb = find_taskbar_top(L)
    if tb is None:
        return {"status": "inconclusive", "note": "no Superbar top bevel found near the bottom of the capture"}
    ty0, ty1 = H - 35, H - 10
    if tb + 4 > ty0:
        ty0, ty1 = tb + 4, min(H - 2, tb + 30)
    task = np.median(img[ty0:ty1, W // 4: 3 * W // 4].reshape(-1, 3), axis=0)
    ya, yb = y0 + 21, y0 + 28
    if fr.get("left_found", True) and x0 is not None and x0 >= 3:
        side = "left"
        rim = np.median(img[ya:yb, x0 + 3:x0 + 7].reshape(-1, 3), axis=0)
        prof = col_profile(img, x0, x0 + 20, ya, yb)
        pl = L_of(prof)
        xs = list(range(x0, x0 + len(prof)))
        edge = _glass_edge(pl, xs, x0 + 8, x0 + 17, 1)
        hi = min(x0 + 15, edge) if edge is not None else x0 + 15
        lo = x0 + 9
    elif fr.get("right_found", True) and x1 is not None:
        side = "right"
        rim = np.median(img[ya:yb, x1 - 6:x1 - 2].reshape(-1, 3), axis=0)
        prof = col_profile(img, x1 - 19, x1 + 1, ya, yb)
        pl = L_of(prof)
        xs = list(range(x1 - 19, x1 - 19 + len(prof)))
        edge = _glass_edge(pl, xs, x1 - 8, x1 - 17, -1)
        lo = max(x1 - 14, edge + 1) if edge is not None else x1 - 14
        hi = x1 - 8
    else:
        return {"status": "inconclusive", "note": "no side frame edge available"}
    if hi <= lo:
        return {"status": "inconclusive", "note": "no client titlebar glass columns between rim and content edge"}
    title = np.median(img[ya:yb, lo:hi].reshape(-1, 3), axis=0)
    out = {"side": side, "band_rows": [int(ya), int(yb)], "titlebar_cols": [int(lo), int(hi)],
           "taskbar_top_y": int(tb), "taskbar_rows": [int(ty0), int(ty1)],
           "taskbar_rgb": [int(round(v)) for v in task], "rim_rgb": [int(round(v)) for v in rim],
           "titlebar_rgb": [int(round(v)) for v in title],
           "rim_vs_taskbar": tone(rim, task), "titlebar_vs_taskbar": tone(title, task),
           "rim_vs_titlebar": tone(rim, title)}
    f = []
    for name in ("rim_vs_taskbar", "titlebar_vs_taskbar"):
        t = out[name]
        t["sat_a"], t["sat_b"] = r2(saturation(tuple(t["a_rgb"]))), r2(saturation(tuple(t["b_rgb"])))
        if abs(t["d_luma"]) > TH["taskbar_dl"]:
            f.append(f"{name}: dL {t['d_luma']} (dRGB {t['d_rgb']}, dHue {t['d_hue']}, dSat {t['d_sat']}) exceeds {TH['taskbar_dl']}")
    out["findings"] = f
    out["status"] = "fail" if f else "pass"
    return out


def caption_columns(x1: int) -> dict:
    # measured offsets from x1 on SSD and OpenXplorer frames
    return {"minimize": (x1 - 110, x1 - 75), "maximize": (x1 - 74, x1 - 55), "close": (x1 - 54, x1 - 8)}


def check_caption(img: np.ndarray, fr: dict, state: str, idle_img: np.ndarray | None) -> dict:
    L = L_of(img)
    x0, y0, x1 = fr["x0"], fr["y0"], fr["x1"]
    out = {"state": state, "findings": []}
    if state == "hover":
        row = L[y0]
        ref_a, ref_b = x0 + 20, max(x0 + 21, x1 - CAPTION_ZONE - 20)
        base_row = L_of(idle_img)[y0] if idle_img is not None else None
        zone = slice(x1 - CAPTION_ZONE, x1 - 3)
        if base_row is not None:
            diff = row[zone] - base_row[zone]
            jump = float(np.percentile(diff, 90))
            peak_x = int(np.argmax(diff)) + (x1 - CAPTION_ZONE)
            ref = float(np.median(base_row[ref_a:ref_b]))
        else:
            ref = float(np.median(row[ref_a:ref_b]))
            diff = row[zone] - ref
            jump = float(np.percentile(diff, 90))
            peak_x = int(np.argmax(diff)) + (x1 - CAPTION_ZONE)
        px = img[y0, max(x1 - CAPTION_ZONE, peak_x - 3): peak_x + 4]
        pk = np.median(px, axis=0)
        h, s, l = hsl(pk)
        out.update({"border_row_y": int(y0), "reference": "idle capture" if idle_img is not None else "unhovered border row",
                    "reference_luma": r2(ref), "peak_x": peak_x, "peak_rgb": [int(round(v)) for v in pk],
                    "peak_luma": r2(L[y0, peak_x]), "luma_jump": r2(jump), "peak_hue": h, "peak_sat": s,
                    "min_jump": TH["glow_dl"]})
        if jump < TH["glow_dl"]:
            out["findings"].append(f"top border row y={y0} above hovered caption is not illuminated: jump {r2(jump)} < {TH['glow_dl']}")
    else:
        ya, yb = y0 + BELOW_BAND[0], y0 + BELOW_BAND[1]
        xa, xb = x1 - CAPTION_ZONE - 12, x1 - 3
        prof = col_profile(img, xa, xb, ya, yb)
        pl = L_of(prof)
        xs = list(range(xa, xa + len(prof)))
        d = np.diff(pl)
        edges = [{"x": xs[i + 1], "step": r2(d[i])} for i in range(len(d)) if abs(d[i]) >= TH["idle_edge"] * 0.6]
        # filled-box deviation: column median vs local background (median of +-14 px window)
        dev = []
        for i, x in enumerate(xs):
            lo, hi = max(0, i - 16), min(len(pl), i + 17)
            bg = float(np.median(pl[lo:hi]))
            dev.append(abs(pl[i] - bg))
        mx = float(max(dev)) if dev else 0.0
        mx_x = xs[int(np.argmax(dev))] if dev else None
        max_step = float(np.max(np.abs(d))) if len(d) else 0.0
        step_x = xs[int(np.argmax(np.abs(d))) + 1] if len(d) else None
        out.update({"band_rows": [int(ya), int(yb)], "max_step": r2(max_step), "max_step_x": step_x,
                    "max_deviation": r2(mx), "max_deviation_x": mx_x, "edges": edges,
                    "profile": {str(x): r2(pl[i]) for i, x in enumerate(xs)}})
        if max_step >= TH["idle_edge"] * 0.6 and len(edges) >= 1 and max_step >= 18:
            out["findings"].append(f"stray vertical edge below caption strip at x={step_x}: step {r2(max_step)}")
        if mx >= TH["idle_fill"] and max_step < 18:
            out["findings"].append(f"stray fill below caption strip at x={mx_x}: deviation {r2(mx)}")
    out["status"] = "fail" if out["findings"] else "pass"
    return out


def annotate(path: str, img: np.ndarray, fr: dict, checks: dict, out: str):
    x0, y0, x1 = fr["x0"], fr["y0"], fr["x1"]
    H, W = img.shape[:2]
    boxes = []
    if x0 is not None:
        boxes.append((x0 - 4, y0 - 4, x0 + 22, y0 + BELOW_BAND[1] + 2))
    if x1 is not None:
        boxes.append((x1 - CAPTION_ZONE - 14, y0 - 4, x1 + 5, y0 + BELOW_BAND[1] + 2))
    im = Image.open(path).convert("RGB")
    tiles = []
    for b in boxes:
        c = crop_scale(im, b, 4)
        tiles.append((b, c))
    if not tiles:
        return None
    Wt = sum(c.width for _, c in tiles) + 8 * (len(tiles) - 1)
    Ht = max(c.height for _, c in tiles) + 18
    cv = Image.new("RGB", (Wt, Ht), (20, 20, 24))
    dr = ImageDraw.Draw(cv)
    ox = 0
    for b, c in tiles:
        cv.paste(c, (ox, 18))
        dr.text((ox + 4, 3), f"4x crop {b}", fill=(220, 220, 220))
        # mark findings
        marks = []
        for name, ck in checks.items():
            if name == "seam":
                for key, e in ck.get("sides", {}).items():
                    for s in list(e.get("spikes") or []) + ([e["outer_shadow"]] if e.get("outer_shadow") else []):
                        marks.append(("v", s["x"]))
                    if e.get("kink", 0) and e["kink"] >= TH["kink"] and not e.get("spikes"):
                        marks.append(("v", e["kink_x"]))
            if name == "caption-glow" and ck.get("state") == "idle" and ck.get("findings"):
                marks.append(("v", ck.get("max_step_x")))
            if name == "caption-glow" and ck.get("state") == "hover" and ck.get("findings"):
                marks.append(("h", y0))
        for kind, v in marks:
            if v is None:
                continue
            if kind == "v" and b[0] <= v < b[2]:
                xx = ox + (v - b[0]) * 4
                dr.line([(xx, 18), (xx, 18 + c.height)], fill=(255, 40, 40), width=1)
            if kind == "h" and b[1] <= v < b[3]:
                yy = 18 + (v - b[1]) * 4
                dr.line([(ox, yy), (ox + c.width, yy)], fill=(255, 40, 40), width=1)
        ox += c.width + 8
    cv.save(out)
    return out




# ---------------------------------------------------------------- glass-border presence
# Inward offsets from the outer stroke (0): +1 specular highlight, +2..+6 translucent
# glass rim band, +7/+8 inner border, +12..+20 content interior.
GB_RIM = (2, 7)
GB_INNER = (12, 21)
GB = {
    "highlight_jump": 60.0,   # L(+1) - L(0): specular line right inside the outer stroke
    "highlight_rim": 20.0,    # L(+1) - median L(+2..+6): the highlight is a thin line, then tinted rim
    "rim_interior": 25.0,     # |median L(rim) - median L(interior)|: rim is distinct from content
}


def _roi_bounds(img, roi):
    H, W = img.shape[:2]
    if roi is None:
        return 0, 0, W, H
    x, y, w, h = roi
    return max(0, x), max(0, y), min(W, x + w), min(H, y + h)


def _edge_runs(L, roi, min_run=40):
    """Candidate outer-stroke lines on each side inside roi.

    Glass edge: dark stroke followed inward by a bright specular line.
    Plain edge (fallback, for frames without glass): any strong straight step.
    Returns dict side -> list of (pos, a, b, kind, strength).
    """
    rx0, ry0, rx1, ry1 = roi
    sub = L[ry0:ry1, rx0:rx1]
    h, w = sub.shape
    out = {"top": [], "bottom": [], "left": [], "right": []}
    if h < 30 or w < 30:
        return out

    def collect(side, glass_mask, plain_mask, offset_pos):
        for kind, mask in (("glass", glass_mask), ("plain", plain_mask)):
            for i in range(mask.shape[0]):
                run, a, b = _longest_run(mask[i])
                if run >= min_run:
                    out[side].append((offset_pos(i), a, b, kind, run))

    # rows: mask index y refers to row y (top) ; for bottom, stroke row y with specular at y-1
    top_g = np.zeros((h, w), bool)
    bot_g = np.zeros((h, w), bool)
    top_p = np.zeros((h, w), bool)
    bot_p = np.zeros((h, w), bool)
    for y in range(h):
        if y + 1 < h:
            top_g[y] = (sub[y] < 125) & (sub[y + 1] - sub[y] > 45) & (sub[y + 1] > 130)
        if y - 1 >= 0:
            bot_g[y] = (sub[y] < 125) & (sub[y - 1] - sub[y] > 45) & (sub[y - 1] > 130)
        if y - 1 >= 0:
            step = np.abs(sub[y] - sub[y - 1]) > 30
            top_p[y] = step
            bot_p[y] = step
    collect("top", top_g, top_p, lambda i: i + ry0)
    collect("bottom", bot_g, bot_p, lambda i: i + ry0)

    left_g = np.zeros((w, h), bool)
    right_g = np.zeros((w, h), bool)
    left_p = np.zeros((w, h), bool)
    right_p = np.zeros((w, h), bool)
    for x in range(w):
        if x + 1 < w:
            left_g[x] = (sub[:, x] < 125) & (sub[:, x + 1] - sub[:, x] > 45) & (sub[:, x + 1] > 130)
        if x - 1 >= 0:
            right_g[x] = (sub[:, x] < 125) & (sub[:, x - 1] - sub[:, x] > 45) & (sub[:, x - 1] > 130)
        if x - 1 >= 0:
            step = np.abs(sub[:, x] - sub[:, x - 1]) > 30
            left_p[x] = step
            right_p[x] = step
    collect("left", left_g, left_p, lambda i: i + rx0)
    collect("right", right_g, right_p, lambda i: i + rx0)
    for side in out:
        # shift run extents back to image coordinates
        base = rx0 if side in ("top", "bottom") else ry0
        out[side] = [(p, a + base, b + base, k, s) for (p, a, b, k, s) in out[side]]
    return out


def detect_border_frame(img, roi=None, bbox=None):
    """Outer boundary of a frame (window, popup, flyout, jump list, launcher).

    Prefers the dark outer stroke + specular highlight signature of an Aero frame;
    falls back to the strongest straight step edges so a frame that lost its glass
    border is still located and can fail numerically.
    """
    L = L_of(img)
    H, W = L.shape
    if bbox is not None:
        x0, y0, x1, y1 = bbox
        return {"x0": x0, "y0": y0, "x1": x1, "y1": y1, "source": "bbox", "edge_kind": "given"}
    rb = _roi_bounds(img, roi)
    tb = find_taskbar_top(L)
    if tb is not None and tb - 2 > 40:
        rb = (rb[0], rb[1], rb[2], min(rb[3], tb - 1))   # the Superbar is not the frame under test
    runs = _edge_runs(L, rb)
    frame = {"source": "roi" if roi else "auto"}

    def pick(side, kind, lo=None, hi=None, span=None):
        cands = [c for c in runs[side] if c[3] == kind]
        if lo is not None:
            cands = [c for c in cands if c[0] >= lo]
        if hi is not None:
            cands = [c for c in cands if c[0] <= hi]
        if span is not None:
            a, b = span
            cands = [c for c in cands if min(c[2], b) - max(c[1], a) >= 0.5 * max(1, b - a)]
        if not cands:
            return None
        # glass: strongest run; plain: outermost strong run
        if kind == "glass":
            return max(cands, key=lambda c: c[4])
        strong = [c for c in cands if c[4] >= 0.6 * max(c[4] for c in cands)]
        if side in ("top", "left"):
            return min(strong, key=lambda c: c[0])
        return max(strong, key=lambda c: c[0])

    kind = "glass"
    top = pick("top", "glass")
    if top is None:
        kind = "plain"
        top = pick("top", "plain")
    if top is None:
        return {"x0": None, "y0": None, "x1": None, "y1": None, "source": "undetected"}
    y0, a, b = top[0], top[1], top[2]
    span = (a, b)
    bottom = pick("bottom", kind, lo=y0 + 24, span=span)
    left = pick("left", kind, hi=a + 12, span=None)
    right = pick("right", kind, lo=b - 12, span=None)
    # sides: restrict to vertical extent of the frame when bottom known
    frame.update({
        "x0": None if left is None else int(left[0]),
        "y0": int(y0),
        "x1": None if right is None else int(right[0]),
        "y1": None if bottom is None else int(bottom[0]),
        "edge_kind": kind,
        "top_run": [int(a), int(b)],
    })
    return frame


def _inward_profile(img, side, frame, a, b):
    """Median RGB profile inward from the outer edge; index i == offset i (0 = outer stroke)."""
    H, W = img.shape[:2]
    vals = []
    n = 22
    for off in range(0, n):
        if side == "top":
            y = frame["y0"] + off
            if y >= H:
                break
            vals.append(np.median(img[y, a:b], axis=0))
        elif side == "bottom":
            y = frame["y1"] - off
            if y < 0:
                break
            vals.append(np.median(img[y, a:b], axis=0))
        elif side == "left":
            x = frame["x0"] + off
            if x >= W:
                break
            vals.append(np.median(img[a:b, x], axis=0))
        else:
            x = frame["x1"] - off
            if x < 0:
                break
            vals.append(np.median(img[a:b, x], axis=0))
    return np.asarray(vals)


def _outside_rgb(img, side, frame, a, b):
    H, W = img.shape[:2]
    pts = []
    for off in (2, 3, 4):
        if side == "top":
            y = frame["y0"] - off
            if y >= 0:
                pts.append(np.median(img[y, a:b], axis=0))
        elif side == "bottom":
            y = frame["y1"] + off
            if y < H:
                pts.append(np.median(img[y, a:b], axis=0))
        elif side == "left":
            x = frame["x0"] - off
            if x >= 0:
                pts.append(np.median(img[a:b, x], axis=0))
        else:
            x = frame["x1"] + off
            if x < W:
                pts.append(np.median(img[a:b, x], axis=0))
    return None if not pts else np.median(np.asarray(pts), axis=0)


def check_glass_border(img, frame):
    if frame.get("y0") is None:
        return {"status": "inconclusive", "note": "no frame boundary found"}
    x0, y0, x1, y1 = frame.get("x0"), frame["y0"], frame.get("x1"), frame.get("y1")
    sides = {}
    ta, tb = frame.get("top_run", [None, None])
    if ta is None:
        ta, tb = (x0 or 0) + 12, (x1 or img.shape[1]) - 12
    # sample the middle of each side, away from rounded corners
    if x0 is not None and x1 is not None:
        mx0, mx1 = x0 + int((x1 - x0) * 0.25), x0 + int((x1 - x0) * 0.75)
    else:
        mx0, mx1 = ta + 12, tb - 12
    if y1 is not None:
        my0, my1 = y0 + int((y1 - y0) * 0.25), y0 + int((y1 - y0) * 0.75)
    else:
        my0, my1 = y0 + 20, y0 + 60
    specs = [("top", mx0, mx1)]
    if y1 is not None:
        specs.append(("bottom", mx0, mx1))
    if x0 is not None:
        specs.append(("left", my0, my1))
    if x1 is not None:
        specs.append(("right", my0, my1))
    findings = []
    passed = 0
    for side, a, b in specs:
        if b - a < 8:
            continue
        prof = _inward_profile(img, side, frame, a, b)
        if len(prof) < GB_INNER[1]:
            continue
        pl = L_of(prof)
        stroke = float(pl[0])
        highlight = float(pl[1])
        rim = float(np.median(pl[GB_RIM[0]:GB_RIM[1]]))
        interior = float(np.median(pl[GB_INNER[0]:GB_INNER[1]]))
        rim_rgb = np.median(prof[GB_RIM[0]:GB_RIM[1]], axis=0)
        int_rgb = np.median(prof[GB_INNER[0]:GB_INNER[1]], axis=0)
        outside = _outside_rgb(img, side, frame, a, b)
        jump = highlight - stroke
        h_rim = highlight - rim
        r_int = rim - interior
        ok_jump = jump >= GB["highlight_jump"]
        ok_hr = h_rim >= GB["highlight_rim"]
        ok_ri = abs(r_int) >= GB["rim_interior"]
        # rim-vs-interior is reported as a diagnostic only: on a window's top edge the
        # interior (+12..+20) is still titlebar glass, so it cannot gate the verdict.
        ok = ok_jump and ok_hr
        passed += int(ok)
        entry = {
            "stroke_luma": r2(stroke),
            "highlight_luma": r2(highlight),
            "rim_luma": r2(rim),
            "interior_luma": r2(interior),
            "highlight_jump": r2(jump),
            "highlight_minus_rim": r2(h_rim),
            "rim_minus_interior": r2(r_int),
            "rim_vs_interior": tone(rim_rgb, int_rgb),
            "profile_luma": [r2(v) for v in pl],
            "glass_border": bool(ok),
        }
        if outside is not None:
            entry["outside_rgb"] = [int(round(v)) for v in outside]
            entry["rim_vs_outside"] = tone(rim_rgb, outside)
        sides[side] = entry
        if not ok:
            why = []
            if not ok_jump:
                why.append(f"highlight jump {r2(jump)} < {GB['highlight_jump']}")
            if not ok_hr:
                why.append(f"highlight-rim {r2(h_rim)} < {GB['highlight_rim']}")
            findings.append(f"{side}: no Aero glass border ({'; '.join(why)})")
    if not sides:
        return {"status": "inconclusive", "note": "frame sides too small to sample", "frame": frame}
    status = "pass" if not findings else "fail"
    return {"status": status, "edge_kind": frame.get("edge_kind"), "sides_passed": passed,
            "sides_checked": len(sides), "sides": sides, "findings": findings}




def annotate_border(path, bf, checks, out):
    """4x nearest-neighbour crops of each failing glass-border side, outer edge marked."""
    gb = checks.get("glass-border", {})
    x0, y0, x1, y1 = bf.get("x0"), bf.get("y0"), bf.get("x1"), bf.get("y1")
    if y0 is None:
        return None
    im = Image.open(path).convert("RGB")
    W, H = im.size
    cx0 = x0 if x0 is not None else bf.get("top_run", [0, W])[0]
    cx1 = x1 if x1 is not None else bf.get("top_run", [0, W])[1]
    cy1 = y1 if y1 is not None else y0 + 80
    mx, my = (cx0 + cx1) // 2, (y0 + cy1) // 2
    tiles = []
    for side, e in gb.get("sides", {}).items():
        if e.get("glass_border"):
            continue
        if side == "top":
            box = (mx - 20, y0 - 4, mx + 20, y0 + 24)
        elif side == "bottom":
            box = (mx - 20, cy1 - 24, mx + 20, cy1 + 5)
        elif side == "left":
            box = (cx0 - 4, my - 20, cx0 + 24, my + 20)
        else:
            box = (cx1 - 24, my - 20, cx1 + 5, my + 20)
        c = crop_scale(im, box, 4)
        tiles.append((side, box, c, e))
    if not tiles:
        return None
    Wt = sum(c.width for _, _, c, _ in tiles) + 8 * (len(tiles) - 1)
    Ht = max(c.height for _, _, c, _ in tiles) + 18
    cv = Image.new("RGB", (Wt, Ht), (20, 20, 24))
    dr = ImageDraw.Draw(cv)
    ox = 0
    for side, box, c, e in tiles:
        cv.paste(c, (ox, 18))
        dr.text((ox + 4, 3), f"{side} 4x jump {e['highlight_jump']} h-rim {e['highlight_minus_rim']}", fill=(255, 120, 120))
        if side in ("top", "bottom"):
            edge = y0 if side == "top" else cy1
            yy = 18 + (edge - box[1]) * 4
            dr.line([(ox, yy), (ox + c.width, yy)], fill=(255, 40, 40), width=1)
        else:
            edge = cx0 if side == "left" else cx1
            xx = ox + (edge - box[0]) * 4
            dr.line([(xx, 18), (xx, 18 + c.height)], fill=(255, 40, 40), width=1)
        ox += c.width + 8
    cv.save(out)
    return out

def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("image")
    ap.add_argument("--check", default="seam", help="comma list of seam,taskbar-parity,caption-glow,glass-border,freshness or all")
    ap.add_argument("--roi", help="x,y,w,h region that contains the frame to test (glass-border)")
    ap.add_argument("--bbox", help="x0,y0,x1[,y1] outer frame corners if auto-detection is not possible")
    ap.add_argument("--caption-state", choices=["hover", "idle"], default="idle")
    ap.add_argument("--idle", help="idle (no hover) capture of the same window for caption-glow hover comparison")
    ap.add_argument("--min-mtime", type=float, help="fail if the capture mtime is older than this epoch")
    ap.add_argument("--json", help="write full JSON report here")
    ap.add_argument("--annotate", help="write 4x annotated crop here on failure")
    a = ap.parse_args()

    checks = ["seam", "taskbar-parity", "caption-glow", "freshness"] if a.check == "all" else [c.strip() for c in a.check.split(",")]
    report = {"image": a.image, "checks": {}}
    rc = 0
    if "freshness" in checks or a.min_mtime is not None:
        mt = os.path.getmtime(a.image)
        fr_ok = a.min_mtime is None or mt >= a.min_mtime
        report["checks"]["freshness"] = {"status": "pass" if fr_ok else "fail", "mtime": r2(mt), "min_mtime": a.min_mtime}
        if not fr_ok:
            rc = 1
    img = load(a.image)
    bbox = tuple(int(v) for v in a.bbox.split(",")) if a.bbox else None
    fr = detect_frame(img, bbox)
    report["frame"] = fr
    need_frame = any(c in checks for c in ("seam", "taskbar-parity", "caption-glow"))
    if need_frame and (fr["y0"] is None or fr["x1"] is None):
        report["status"] = "inconclusive"
        print(json.dumps(report, indent=2))
        return 2
    if "seam" in checks:
        report["checks"]["seam"] = check_seam(img, fr)
    if "taskbar-parity" in checks:
        report["checks"]["taskbar-parity"] = check_taskbar(img, fr)
    if "glass-border" in checks:
        roi = tuple(int(v) for v in a.roi.split(",")) if a.roi else None
        gb_bbox = None
        if bbox:
            gb_bbox = bbox if len(bbox) == 4 else (bbox[0], bbox[1], bbox[2], None)
        bf = detect_border_frame(img, roi, gb_bbox)
        report["border_frame"] = bf
        report["checks"]["glass-border"] = check_glass_border(img, bf)
    if "caption-glow" in checks:
        idle = load(a.idle) if a.idle else None
        report["checks"]["caption-glow"] = check_caption(img, fr, a.caption_state, idle)
    statuses = [c["status"] for c in report["checks"].values()]
    if "fail" in statuses:
        rc = 1
    elif "inconclusive" in statuses and rc == 0:
        rc = 2
    report["status"] = {0: "pass", 1: "fail", 2: "inconclusive"}[rc]
    if rc == 1 and a.annotate:
        if "glass-border" in report["checks"] and report["checks"]["glass-border"]["status"] == "fail":
            report["annotated"] = annotate_border(a.image, report["border_frame"], report["checks"], a.annotate)
        elif fr.get("y0") is not None:
            report["annotated"] = annotate(a.image, img, fr, report["checks"], a.annotate)
    txt = json.dumps(report, indent=2)
    if a.json:
        with open(a.json, "w") as f:
            f.write(txt + "\n")
    shown = report.get("border_frame", fr) if "glass-border" in report["checks"] and not need_frame else fr
    print(f"glass-seam-verify: {report['status']}  frame={shown}")
    for name, c in report["checks"].items():
        print(f"  {name}: {c['status']}")
        for fnd in c.get("findings", []):
            print(f"    - {fnd}")
        if c.get("note"):
            print(f"    note: {c['note']}")
    if a.json:
        print(f"  json: {a.json}")
    return rc


if __name__ == "__main__":
    raise SystemExit(main())
