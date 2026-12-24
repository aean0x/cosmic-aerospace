#!/usr/bin/env python3
"""Deterministic pixel/geometry/luminance probe for COSMIC Aerospace Stage 2."""
from __future__ import annotations
import json, pathlib, statistics, sys
from PIL import Image
from _img import MAX_CROP_DIM, clamp_box, luma, mean_luma_col, mean_luma_row, saturation

def _find_edge_dip(samples: list[tuple[int, float]]) -> int | None:
    best_d, best_s = None, 0.0
    for i in range(1, len(samples) - 1):
        d, cur = samples[i]; prev_l, next_l = samples[i - 1][1], samples[i + 1][1]
        score = max((0.5 * (prev_l + next_l) - cur) * 1.5, abs(next_l - prev_l))
        if score > best_s and score >= 0.06: best_s, best_d = score, d
    return best_d

def probe_superbar(im: Image.Image) -> tuple[dict, dict]:
    sw, sh = im.size; x0, x1 = sw // 4, (sw * 3) // 4
    by, bstep, bo, bi = None, -1.0, 0.0, 0.0
    for y in range(max(0, sh - 64), max(2, sh - 24)):
        lo, li = mean_luma_row(im, x0, x1, y), mean_luma_row(im, x0, x1, y + 1)
        if li - lo > bstep: bstep, by, bo, bi = li - lo, y, lo, li
    bev = {"outer_luma": round(bo, 4), "inner_luma": round(bi, 4), "delta_luma": round(bstep, 4), "detected_y": by}
    if by is None or bstep < 0.06:
        return {"status": "inconclusive", "measured_px": None, "target_px": 40, "pass_range_px": [38, 42], "note": "No dark-to-bright 1px horizontal top bevel detected in bottom 64px."}, bev
    h = sh - by
    return {"status": "pass" if 38 <= h <= 42 else "fail", "measured_px": h, "target_px": 40, "pass_range_px": [38, 42], "top_edge_y": by}, bev

def probe_window_geometry(im: Image.Image, rect: tuple[int, int, int, int], maximized: bool = False) -> dict:
    sw, sh = im.size; rx, ry, rw, rh = rect
    x0, x1 = max(0, rx + 24), min(sw, rx + rw - (150 if rw > 220 else 16))
    ttb, tbr, tbd, bdr = (22, [20, 24], 0, [0, 1]) if maximized else (30, [28, 32], 8, [6, 10])
    if x1 <= x0 + 8:
        return {"titlebar_height": {"status": "inconclusive", "measured_px": None, "target_px": ttb, "pass_range_px": tbr, "note": "Window rect too narrow to sample titlebar interior."}, "side_bottom_border": {"status": "inconclusive", "measured_left_px": None, "measured_right_px": None, "measured_bottom_px": None, "target_px": tbd, "pass_range_px": bdr}, "window_top_bevel": {"outer_luma": None, "inner_luma": None, "delta_luma": None}}
    ty, tstep, to, ti = ry, -1.0, 0.0, 0.0
    for y in range(max(0, ry - 6), min(sh - 2, ry + 8)):
        lo, li = mean_luma_row(im, x0, x1, y), mean_luma_row(im, x0, x1, y + 1)
        if li - lo > tstep: tstep, ty, to, ti = li - lo, y, lo, li
    inner_dy = _find_edge_dip([(dy, mean_luma_row(im, x0, x1, ty + dy)) for dy in range(16, min(46, sh - ty - 2))])
    tb_m = {"status": "inconclusive", "measured_px": None, "target_px": ttb, "pass_range_px": tbr, "note": "Could not isolate inner client recess transition below titlebar."} if inner_dy is None else {"status": "pass" if tbr[0] <= inner_dy <= tbr[1] else "fail", "measured_px": inner_dy, "target_px": ttb, "pass_range_px": tbr, "detected_top_y": ty}
    by0, by1 = min(sh - 2, ty + ttb + 16), min(sh - 1, ty + ttb + 136)
    scan_s = lambda sx, d: None if by1 <= by0 + 10 else _find_edge_dip([(dx, mean_luma_col(im, sx + d * dx, by0, by1)) for dx in range(1, 18) if 0 <= sx + d * dx < sw])
    scan_b = lambda sy: None if x1 <= x0 + 8 else _find_edge_dip([(dy, mean_luma_row(im, x0, x1, sy - dy)) for dy in range(1, 18) if 0 <= sy - dy < sh])
    lp, rp, bp = (0, 0, 0) if maximized else (scan_s(rx, 1), scan_s(min(sw - 1, rx + rw - 1), -1), scan_b(min(sh - 1, ry + rh - 1)))
    vals = [v for v in (lp, rp, bp) if v is not None]
    bst = "inconclusive" if not vals else ("pass" if all(bdr[0] <= v <= bdr[1] for v in vals) else "fail")
    return {"titlebar_height": tb_m, "side_bottom_border": {"status": bst, "measured_left_px": lp, "measured_right_px": rp, "measured_bottom_px": bp, "target_px": tbd, "pass_range_px": bdr}, "window_top_bevel": {"outer_luma": round(to, 4), "inner_luma": round(ti, 4), "delta_luma": round(tstep, 4), "detected_top_y": ty}}

def laplacian_var(im: Image.Image, box) -> float:
    x0, y0, x1, y1 = clamp_box(im, box); g = im.crop((x0, y0, max(x0 + 3, x1), max(y0 + 3, y1))).convert("L")
    gw, gh, px = g.width, g.height, g.load()
    vals = [-4.0*px[x,y]+px[x-1,y]+px[x+1,y]+px[x,y-1]+px[x,y+1] for y in range(1, gh - 1) for x in range(1, gw - 1)]
    return statistics.pvariance(vals) if len(vals) >= 2 else 0.0

def probe_desat(im: Image.Image, ar, ir, inact_det: bool) -> dict:
    msat = lambda bx: (lambda ps: sum(saturation(p) for p in ps) / max(1, len(ps)))(list(im.crop(clamp_box(im, bx)).getdata()))
    sa = msat((ar[0] + 40, ar[1] + 4, ar[0] + max(60, min(ar[2] - 140, 260)), ar[1] + 24))
    si = msat((ir[0] + 40, ir[1] + 4, ir[0] + max(60, min(ir[2] - 140, 260)), ir[1] + 24))
    d = sa - si
    st, note = ("inconclusive", "Inactive window was not auto-detected separately; pass STAGE2_INACTIVE_RECT=x,y,w,h.") if (not inact_det and abs(d) < 0.01) else ("pass" if d >= 0.05 else "fail", "Active Sky Blue titlebar saturation should exceed inactive desaturated titlebar by >= 0.05.")
    return {"status": st, "active_mean_saturation": round(sa, 4), "inactive_mean_saturation": round(si, 4), "delta_saturation": round(d, 4), "min_delta_target": 0.05, "note": note}

def probe_blur(desk: Image.Image, ar, wp_path: pathlib.Path) -> dict:
    sw, sh = desk.size; gx0 = ar[0] + min(ar[2] // 2, 180); gbox = (gx0, ar[1] + 4, max(gx0 + 48, ar[0] + ar[2] - 140), ar[1] + 24)
    vg = laplacian_var(desk, gbox)
    vw, src = (laplacian_var(Image.open(wp_path).convert("RGB"), gbox), "full-wallpaper.png (exact same coordinates)") if wp_path.exists() else (laplacian_var(desk, (max(0, sw - 240), 16, sw - 16, 120)), "full-desktop.png upper-right background fallback")
    base = {"glass_laplacian_variance": round(vg, 3), "wallpaper_laplacian_variance": round(vw, 3), "max_ratio_target": 0.65, "reference_source": src}
    if vw < 15.0: return {"status": "inconclusive", "variance_ratio": None, **base, "note": "Wallpaper reference patch has low texture variance (<15.0); use a textured wallpaper or full-wallpaper.png."}
    rat = vg / vw
    return {"status": "pass" if rat <= 0.65 else "fail", "variance_ratio": round(rat, 4), **base}

def probe_halo(im: Image.Image, ar) -> dict:
    x0, y0, x1, y1 = max(0, ar[0] + 24), max(0, ar[1] + 4), min(im.width, ar[0] + min(ar[2] - 130, 260)), min(im.height, ar[1] + 26)
    if x1 <= x0 + 16 or y1 <= y0 + 8: return {"status": "inconclusive", "halo_ring_luma": None, "glass_baseline_luma": None, "halo_luma_boost": None, "min_boost_target": 0.08, "note": "Titlebar text sample region too small."}
    px = im.load(); grid = [[luma(px[x, y]) for x in range(x0, x1)] for y in range(y0, y1)]; gh, gw = len(grid), len(grid[0])
    dark = {(x, y) for y in range(gh) for x in range(gw) if grid[y][x] < 0.28}
    if len(dark) < 12: return {"status": "inconclusive", "halo_ring_luma": None, "glass_baseline_luma": None, "halo_luma_boost": None, "min_boost_target": 0.08, "glyph_pixels_found": len(dark), "note": "Too few dark title text pixels detected in titlebar band."}
    mn_x, mx_x = min(x for x, _ in dark), max(x for x, _ in dark)
    halo = [grid[y][x] for y in range(gh) for x in range(max(0, mn_x - 4), min(gw, mx_x + 5)) if (x, y) not in dark and any((x + dx, y + dy) in dark and max(abs(dx), abs(dy)) >= 2 for dy in range(-4, 5) for dx in range(-4, 5))]
    bx0 = min(gw - 1, mx_x + 16); base = [grid[y][x] for y in range(gh) for x in range(bx0, min(gw, bx0 + 48))]
    if not halo or not base: return {"status": "inconclusive", "halo_ring_luma": None, "glass_baseline_luma": None, "halo_luma_boost": None, "min_boost_target": 0.08, "note": "Insufficient halo ring or baseline glass samples."}
    lh, lb = sum(halo) / len(halo), sum(base) / len(base); boost = lh - lb
    return {"status": "pass" if boost >= 0.08 else "fail", "halo_ring_luma": round(lh, 4), "glass_baseline_luma": round(lb, 4), "halo_luma_boost": round(boost, 4), "min_boost_target": 0.08, "glyph_pixels_found": len(dark)}

def main() -> int:
    if len(sys.argv) < 2: print("Usage: probe-metrics.py <capture_dir> [out_json]", file=sys.stderr); return 2
    cap = pathlib.Path(sys.argv[1]); out = pathlib.Path(sys.argv[2]) if len(sys.argv) >= 3 else cap / "metrics.json"
    dp = cap / "full-desktop.png"
    if not dp.exists(): print(f"ERROR: Missing {dp}", file=sys.stderr); return 1
    desk = Image.open(dp).convert("RGB"); sw, sh = desk.size
    mf = json.loads((cap / "capture-manifest.json").read_text()) if (cap / "capture-manifest.json").exists() else {}
    ar = tuple(mf.get("active_window_rect", [sw // 6, sh // 6, sw // 2, sh // 2]))
    ir = tuple(mf.get("inactive_window_rect", [sw // 2, sh // 6, sw // 3, sh // 2]))
    sb_h, sb_bev = probe_superbar(desk); norm = probe_window_geometry(desk, ar, False)
    maxp = cap / "full-maximized.png"
    maxg = probe_window_geometry(Image.open(maxp).convert("RGB"), (0, 0, sw, sh - 40), True) if maxp.exists() else None
    deltas = [d for d in (norm["window_top_bevel"]["delta_luma"], sb_bev["delta_luma"]) if d is not None]
    bev = {"status": "inconclusive" if not deltas else ("pass" if all(d >= 0.22 for d in deltas) else "fail"), "min_delta_target": 0.22, "window_top_bevel": norm["window_top_bevel"], "superbar_top_bevel": sb_bev}
    cdims, ok8 = {}, True
    if (cap / "crops").exists():
        for p in sorted((cap / "crops").glob("*.png")):
            with Image.open(p) as c: ok = c.width <= MAX_CROP_DIM and c.height <= MAX_CROP_DIM; ok8 &= ok; cdims[p.name] = {"width": c.width, "height": c.height, "within_800x800": ok}
    metrics = {
        "titlebar_height_px": norm["titlebar_height"],
        "maximized_titlebar_height_px": maxg["titlebar_height"] if maxg else {"status": "inconclusive", "measured_px": None, "target_px": 22, "pass_range_px": [20, 24], "note": "full-maximized.png not captured in this pass."},
        "side_bottom_border_px": norm["side_bottom_border"], "superbar_height_px": sb_h, "bevel_luminance_step": bev,
        "active_vs_inactive_desaturation": probe_desat(desk, ar, ir, bool(mf.get("inactive_window_auto_detected", False))),
        "blur_variance_ratio": probe_blur(desk, ar, cap / "full-wallpaper.png"), "titlebar_text_halo": probe_halo(desk, ar),
    }
    cnt = {"pass": 0, "fail": 0, "inconclusive": 0}
    for m in metrics.values(): cnt[m.get("status", "inconclusive")] = cnt.get(m.get("status", "inconclusive"), 0) + 1
    out.write_text(json.dumps({"schema_version": 1, "screen_size": [sw, sh], "all_crops_within_800x800": ok8, "crop_dimensions": cdims, "summary": cnt, "metrics": metrics}, indent=2) + "\n")
    print(f"[Stage 2] Deterministic probe complete -> {out} (pass={cnt['pass']}, fail={cnt['fail']}, inconclusive={cnt['inconclusive']}, crops_<=800={ok8})")
    return 0

if __name__ == "__main__": raise SystemExit(main())
