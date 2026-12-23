#!/usr/bin/env python3
"""Deterministic pixel/geometry/luminance probe for COSMIC Aerospace Stage 2.

Computes exact numeric measurements from full-desktop.png (and optional
full-maximized.png / full-wallpaper.png) into metrics.json so ds4.1f never
guesses pixel counts, bevel contrast, saturation delta, or blur variance by eye.

Dependencies: Python 3 stdlib + Pillow (PIL) only.
"""

from __future__ import annotations

import colorsys
import json
import pathlib
import statistics
import sys
from typing import Any

from PIL import Image

MAX_CROP_DIM = 800


def luma(rgb: tuple[int, int, int]) -> float:
    return (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) / 255.0


def saturation(rgb: tuple[int, int, int]) -> float:
    _, s, _ = colorsys.rgb_to_hsv(rgb[0] / 255.0, rgb[1] / 255.0, rgb[2] / 255.0)
    return s


def mean_luma_row(im: Image.Image, x0: int, x1: int, y: int) -> float:
    iw, ih = im.size
    y = max(0, min(y, ih - 1))
    x0 = max(0, min(x0, iw - 1))
    x1 = max(x0 + 1, min(x1, iw))
    px = im.load()
    vals = [luma(px[x, y]) for x in range(x0, x1)]
    return sum(vals) / len(vals)


def mean_luma_col(im: Image.Image, x: int, y0: int, y1: int) -> float:
    iw, ih = im.size
    x = max(0, min(x, iw - 1))
    y0 = max(0, min(y0, ih - 1))
    y1 = max(y0 + 1, min(y1, ih))
    px = im.load()
    vals = [luma(px[x, y]) for y in range(y0, y1)]
    return sum(vals) / len(vals)


def probe_superbar(im: Image.Image) -> tuple[dict[str, Any], dict[str, Any]]:
    """Measure bottom Superbar height (target 40px) and top 1px bevel luminance step."""
    sw, sh = im.size
    x0 = max(80, sw // 6)
    x1 = min(sw - 80, sw * 5 // 6)
    y_start = max(0, sh - 64)
    y_end = max(y_start + 2, sh - 24)

    best_y = None
    best_step = -1.0
    best_outer = 0.0
    best_inner = 0.0

    for y in range(y_start, y_end):
        l_out = mean_luma_row(im, x0, x1, y)
        l_in = mean_luma_row(im, x0, x1, y + 1)
        step = l_in - l_out
        if step > best_step:
            best_step = step
            best_y = y
            best_outer = l_out
            best_inner = l_in

    if best_y is None or best_step < 0.06:
        height_metric = {
            "status": "inconclusive",
            "measured_px": None,
            "target_px": 40,
            "pass_range_px": [38, 42],
            "note": "No dark-to-bright 1px horizontal top bevel detected in bottom 64px.",
        }
        bevel_info = {
            "outer_luma": round(best_outer, 4),
            "inner_luma": round(best_inner, 4),
            "delta_luma": round(best_step, 4),
            "detected_y": best_y,
        }
        return height_metric, bevel_info

    measured_h = sh - best_y
    height_metric = {
        "status": "pass" if 38 <= measured_h <= 42 else "fail",
        "measured_px": measured_h,
        "target_px": 40,
        "pass_range_px": [38, 42],
        "top_edge_y": best_y,
    }
    bevel_info = {
        "outer_luma": round(best_outer, 4),
        "inner_luma": round(best_inner, 4),
        "delta_luma": round(best_step, 4),
        "detected_y": best_y,
    }
    return height_metric, bevel_info


def probe_window_geometry(
    im: Image.Image,
    rect: tuple[int, int, int, int],
    maximized: bool = False,
) -> dict[str, Any]:
    """Measure titlebar height, left/right/bottom border widths, and top 1px bevel contrast."""
    sw, sh = im.size
    rx, ry, rw, rh = rect
    x0 = max(0, rx + 24)
    x1 = min(sw, rx + rw - 150) if rw > 220 else min(sw, rx + rw - 16)
    if x1 <= x0 + 8:
        return {
            "titlebar_height": {
                "status": "inconclusive",
                "measured_px": None,
                "target_px": 22 if maximized else 30,
                "pass_range_px": [20, 24] if maximized else [28, 32],
                "note": "Window rect too narrow to sample titlebar interior.",
            },
            "side_bottom_border": {
                "status": "inconclusive",
                "measured_left_px": None,
                "measured_right_px": None,
                "measured_bottom_px": None,
                "target_px": 0 if maximized else 8,
                "pass_range_px": [0, 1] if maximized else [6, 10],
            },
            "window_top_bevel": {
                "outer_luma": None,
                "inner_luma": None,
                "delta_luma": None,
            },
        }

    # Refine exact top outer border y within +/-6px of ry
    best_top_y = ry
    best_top_step = -1.0
    best_outer = 0.0
    best_inner = 0.0
    for y in range(max(0, ry - 6), min(sh - 2, ry + 8)):
        l_out = mean_luma_row(im, x0, x1, y)
        l_in = mean_luma_row(im, x0, x1, y + 1)
        step = l_in - l_out
        if step > best_top_step:
            best_top_step = step
            best_top_y = y
            best_outer = l_out
            best_inner = l_in

    # Scan downward 16..46px from best_top_y to locate the 1px dark inner client recess line
    target_tb = 22 if maximized else 30
    tb_range = [20, 24] if maximized else [28, 32]
    row_lumas = [
        (dy, mean_luma_row(im, x0, x1, best_top_y + dy))
        for dy in range(16, min(46, sh - best_top_y - 2))
    ]
    inner_y_dy = None
    best_dip = 0.0
    for idx in range(1, len(row_lumas) - 1):
        dy, l_cur = row_lumas[idx]
        l_prev = row_lumas[idx - 1][1]
        l_next = row_lumas[idx + 1][1]
        dip = 0.5 * (l_prev + l_next) - l_cur
        # Prefer dark recess dip OR sharp client background step
        step_change = abs(l_next - l_prev)
        score = max(dip * 1.5, step_change)
        if score > best_dip and score >= 0.06:
            best_dip = score
            inner_y_dy = dy

    if inner_y_dy is None:
        tb_metric = {
            "status": "inconclusive",
            "measured_px": None,
            "target_px": target_tb,
            "pass_range_px": tb_range,
            "note": "Could not isolate inner client recess transition below titlebar.",
        }
    else:
        tb_metric = {
            "status": "pass" if tb_range[0] <= inner_y_dy <= tb_range[1] else "fail",
            "measured_px": inner_y_dy,
            "target_px": target_tb,
            "pass_range_px": tb_range,
            "detected_top_y": best_top_y,
        }

    # Measure left and right side border widths on the upper client body (below titlebar)
    body_y0 = min(sh - 2, best_top_y + target_tb + 16)
    body_y1 = min(sh - 1, body_y0 + 120)
    target_border = 0 if maximized else 8
    border_range = [0, 1] if maximized else [6, 10]

    def scan_side(start_x: int, direction: int) -> int | None:
        if body_y1 <= body_y0 + 10:
            return None
        cols = [
            (dx, mean_luma_col(im, start_x + direction * dx, body_y0, body_y1))
            for dx in range(0, 18)
            if 0 <= (start_x + direction * dx) < sw
        ]
        if len(cols) < 4:
            return None
        best_dx = None
        best_edge = 0.0
        for i in range(2, len(cols) - 1):
            dx, cur = cols[i]
            prev_l = cols[i - 1][1]
            next_l = cols[i + 1][1]
            dip = 0.5 * (prev_l + next_l) - cur
            step = abs(next_l - prev_l)
            score = max(dip * 1.5, step)
            if score > best_edge and score >= 0.06:
                best_edge = score
                best_dx = dx
        return best_dx

    def scan_bottom(bottom_y: int) -> int | None:
        if x1 <= x0 + 8:
            return None
        rows = [
            (dy, mean_luma_row(im, x0, x1, bottom_y - dy))
            for dy in range(0, 18)
            if 0 <= (bottom_y - dy) < sh
        ]
        if len(rows) < 4:
            return None
        best_dy = None
        best_edge = 0.0
        for i in range(2, len(rows) - 1):
            dy, cur = rows[i]
            prev_l = rows[i - 1][1]
            next_l = rows[i + 1][1]
            dip = 0.5 * (prev_l + next_l) - cur
            step = abs(next_l - prev_l)
            score = max(dip * 1.5, step)
            if score > best_edge and score >= 0.06:
                best_edge = score
                best_dy = dy
        return best_dy

    left_px = 0 if maximized else scan_side(rx, 1)
    right_px = 0 if maximized else scan_side(min(sw - 1, rx + rw - 1), -1)
    bottom_px = 0 if maximized else scan_bottom(min(sh - 1, ry + rh - 1))

    vals = [v for v in (left_px, right_px, bottom_px) if v is not None]
    if not vals:
        border_status = "inconclusive"
    else:
        border_status = (
            "pass" if all(border_range[0] <= v <= border_range[1] for v in vals) else "fail"
        )

    return {
        "titlebar_height": tb_metric,
        "side_bottom_border": {
            "status": border_status,
            "measured_left_px": left_px,
            "measured_right_px": right_px,
            "measured_bottom_px": bottom_px,
            "target_px": target_border,
            "pass_range_px": border_range,
        },
        "window_top_bevel": {
            "outer_luma": round(best_outer, 4),
            "inner_luma": round(best_inner, 4),
            "delta_luma": round(best_top_step, 4),
            "detected_top_y": best_top_y,
        },
    }


def mean_hsv_saturation(im: Image.Image, box: tuple[int, int, int, int]) -> float:
    x0, y0, x1, y1 = box
    iw, ih = im.size
    x0, y0 = max(0, min(x0, iw - 1)), max(0, min(y0, ih - 1))
    x1, y1 = max(x0 + 1, min(x1, iw)), max(y0 + 1, min(y1, ih))
    px = im.load()
    sats = [saturation(px[x, y]) for y in range(y0, y1) for x in range(x0, x1)]
    return sum(sats) / len(sats) if sats else 0.0


def probe_active_vs_inactive_desat(
    im: Image.Image,
    active_rect: tuple[int, int, int, int],
    inactive_rect: tuple[int, int, int, int],
    inactive_detected: bool,
) -> dict[str, Any]:
    """Compare mean HSV saturation on active vs inactive glass titlebars."""
    ax, ay, aw, _ = active_rect
    ix, iy, iw, _ = inactive_rect
    a_box = (ax + 40, ay + 4, ax + max(60, min(aw - 140, 260)), ay + 24)
    i_box = (ix + 40, iy + 4, ix + max(60, min(iw - 140, 260)), iy + 24)

    s_active = mean_hsv_saturation(im, a_box)
    s_inactive = mean_hsv_saturation(im, i_box)
    delta = s_active - s_inactive

    if not inactive_detected and abs(delta) < 0.01:
        status = "inconclusive"
        note = "Inactive window was not auto-detected separately; pass STAGE2_INACTIVE_RECT=x,y,w,h."
    else:
        status = "pass" if delta >= 0.05 else "fail"
        note = "Active Sky Blue titlebar saturation should exceed inactive desaturated titlebar by >= 0.05."

    return {
        "status": status,
        "active_mean_saturation": round(s_active, 4),
        "inactive_mean_saturation": round(s_inactive, 4),
        "delta_saturation": round(delta, 4),
        "min_delta_target": 0.05,
        "note": note,
    }


def laplacian_variance(im: Image.Image, box: tuple[int, int, int, int]) -> float:
    """Discrete 3x3 Laplacian variance on grayscale [0..255] values."""
    x0, y0, x1, y1 = box
    iw, ih = im.size
    x0, y0 = max(0, min(x0, iw - 3)), max(0, min(y0, ih - 3))
    x1, y1 = max(x0 + 3, min(x1, iw)), max(y0 + 3, min(y1, ih))
    gray = im.crop((x0, y0, x1, y1)).convert("L")
    gw, gh = gray.size
    px = gray.load()
    vals: list[float] = []
    for y in range(1, gh - 1):
        for x in range(1, gw - 1):
            lap = (
                -4.0 * px[x, y]
                + px[x - 1, y]
                + px[x + 1, y]
                + px[x, y - 1]
                + px[x, y + 1]
            )
            vals.append(lap)
    if len(vals) < 2:
        return 0.0
    return statistics.pvariance(vals)


def probe_blur_variance(
    desktop_im: Image.Image,
    active_rect: tuple[int, int, int, int],
    wallpaper_path: pathlib.Path,
) -> dict[str, Any]:
    """Compare Laplacian high-frequency variance of glass titlebar vs unblurred wallpaper."""
    sw, sh = desktop_im.size
    ax, ay, aw, _ = active_rect
    # Sample clear glass titlebar band right of title text and left of caption buttons
    glass_x0 = ax + min(aw // 2, 180)
    glass_x1 = max(glass_x0 + 48, ax + aw - 140)
    glass_box = (glass_x0, ay + 4, glass_x1, ay + 24)
    var_glass = laplacian_variance(desktop_im, glass_box)

    if wallpaper_path.exists():
        wp_im = Image.open(wallpaper_path).convert("RGB")
        var_wp = laplacian_variance(wp_im, glass_box)
        source = "full-wallpaper.png (exact same coordinates)"
    else:
        # Sample upper-right desktop wallpaper region outside window
        wp_box = (max(0, sw - 240), 16, sw - 16, 120)
        var_wp = laplacian_variance(desktop_im, wp_box)
        source = "full-desktop.png upper-right background fallback"

    if var_wp < 15.0:
        return {
            "status": "inconclusive",
            "glass_laplacian_variance": round(var_glass, 3),
            "wallpaper_laplacian_variance": round(var_wp, 3),
            "variance_ratio": None,
            "max_ratio_target": 0.65,
            "reference_source": source,
            "note": "Wallpaper reference patch has low texture variance (<15.0); use a textured wallpaper or full-wallpaper.png.",
        }

    ratio = var_glass / var_wp
    return {
        "status": "pass" if ratio <= 0.65 else "fail",
        "glass_laplacian_variance": round(var_glass, 3),
        "wallpaper_laplacian_variance": round(var_wp, 3),
        "variance_ratio": round(ratio, 4),
        "max_ratio_target": 0.65,
        "reference_source": source,
    }


def probe_titlebar_halo(im: Image.Image, active_rect: tuple[int, int, int, int]) -> dict[str, Any]:
    """Measure luminance boost of the soft white glow halo ring around dark title text glyphs."""
    ax, ay, aw, _ = active_rect
    iw, ih = im.size
    x0 = max(0, ax + 24)
    x1 = min(iw, ax + min(aw - 130, 260))
    y0 = max(0, ay + 4)
    y1 = min(ih, ay + 26)
    if x1 <= x0 + 16 or y1 <= y0 + 8:
        return {
            "status": "inconclusive",
            "halo_ring_luma": None,
            "glass_baseline_luma": None,
            "halo_luma_boost": None,
            "min_boost_target": 0.08,
            "note": "Titlebar text sample region too small.",
        }

    px = im.load()
    grid = [[luma(px[x, y]) for x in range(x0, x1)] for y in range(y0, y1)]
    gh = len(grid)
    gw = len(grid[0])

    dark_coords = [(x, y) for y in range(gh) for x in range(gw) if grid[y][x] < 0.28]
    if len(dark_coords) < 12:
        return {
            "status": "inconclusive",
            "halo_ring_luma": None,
            "glass_baseline_luma": None,
            "halo_luma_boost": None,
            "min_boost_target": 0.08,
            "glyph_pixels_found": len(dark_coords),
            "note": "Too few dark title text pixels detected in titlebar band.",
        }

    min_tx = min(x for x, _ in dark_coords)
    max_tx = max(x for x, _ in dark_coords)
    dark_set = set(dark_coords)

    halo_vals: list[float] = []
    for y in range(gh):
        for x in range(max(0, min_tx - 4), min(gw, max_tx + 5)):
            if (x, y) in dark_set:
                continue
            # Within 2..4px Chebyshev ring of any dark text pixel
            near_glyph = False
            for dy in range(-4, 5):
                ny = y + dy
                if 0 <= ny < gh:
                    for dx in range(-4, 5):
                        nx = x + dx
                        if (nx, ny) in dark_set and max(abs(dx), abs(dy)) >= 2:
                            near_glyph = True
                            break
                if near_glyph:
                    break
            if near_glyph:
                halo_vals.append(grid[y][x])

    # Baseline glass outside text bounding box (16..50px to the right of text)
    base_x0 = min(gw - 1, max_tx + 16)
    base_x1 = min(gw, base_x0 + 48)
    base_vals = [grid[y][x] for y in range(gh) for x in range(base_x0, base_x1)]

    if not halo_vals or not base_vals:
        return {
            "status": "inconclusive",
            "halo_ring_luma": None,
            "glass_baseline_luma": None,
            "halo_luma_boost": None,
            "min_boost_target": 0.08,
            "note": "Insufficient halo ring or baseline glass samples.",
        }

    l_halo = sum(halo_vals) / len(halo_vals)
    l_base = sum(base_vals) / len(base_vals)
    boost = l_halo - l_base

    return {
        "status": "pass" if boost >= 0.08 else "fail",
        "halo_ring_luma": round(l_halo, 4),
        "glass_baseline_luma": round(l_base, 4),
        "halo_luma_boost": round(boost, 4),
        "min_boost_target": 0.08,
        "glyph_pixels_found": len(dark_coords),
    }


def main() -> int:
    if len(sys.argv) < 2:
        print("Usage: probe-metrics.py <capture_dir> [out_json]", file=sys.stderr)
        return 2

    cap_dir = pathlib.Path(sys.argv[1])
    out_path = pathlib.Path(sys.argv[2]) if len(sys.argv) >= 3 else cap_dir / "metrics.json"
    desktop_path = cap_dir / "full-desktop.png"
    manifest_path = cap_dir / "capture-manifest.json"

    if not desktop_path.exists():
        print(f"ERROR: Missing {desktop_path}", file=sys.stderr)
        return 1

    desktop_im = Image.open(desktop_path).convert("RGB")
    sw, sh = desktop_im.size

    manifest: dict[str, Any] = {}
    if manifest_path.exists():
        manifest = json.loads(manifest_path.read_text())

    active_rect = tuple(manifest.get("active_window_rect", [sw // 6, sh // 6, sw // 2, sh // 2]))
    inactive_rect = tuple(
        manifest.get("inactive_window_rect", [sw // 2, sh // 6, sw // 3, sh // 2])
    )
    inactive_detected = bool(manifest.get("inactive_window_auto_detected", False))

    superbar_height, superbar_bevel = probe_superbar(desktop_im)
    normal_geom = probe_window_geometry(desktop_im, active_rect, maximized=False)

    max_path = cap_dir / "full-maximized.png"
    maximized_geom = None
    if max_path.exists():
        max_im = Image.open(max_path).convert("RGB")
        maximized_geom = probe_window_geometry(max_im, (0, 0, sw, sh - 40), maximized=True)

    win_delta = normal_geom["window_top_bevel"]["delta_luma"]
    bar_delta = superbar_bevel["delta_luma"]
    deltas = [d for d in (win_delta, bar_delta) if d is not None]
    if not deltas:
        bevel_status = "inconclusive"
    else:
        bevel_status = "pass" if all(d >= 0.22 for d in deltas) else "fail"

    bevel_metric = {
        "status": bevel_status,
        "min_delta_target": 0.22,
        "window_top_bevel": normal_geom["window_top_bevel"],
        "superbar_top_bevel": superbar_bevel,
    }

    desat_metric = probe_active_vs_inactive_desat(
        desktop_im, active_rect, inactive_rect, inactive_detected
    )
    blur_metric = probe_blur_variance(desktop_im, active_rect, cap_dir / "full-wallpaper.png")
    halo_metric = probe_titlebar_halo(desktop_im, active_rect)

    # Verify all generated crops strictly respect the <=800x800 DeepSeek-ViT guard
    crop_dims: dict[str, dict[str, Any]] = {}
    all_within = True
    crops_dir = cap_dir / "crops"
    if crops_dir.exists():
        for png in sorted(crops_dir.glob("*.png")):
            with Image.open(png) as cim:
                cw, ch = cim.size
            ok = cw <= MAX_CROP_DIM and ch <= MAX_CROP_DIM
            if not ok:
                all_within = False
            crop_dims[png.name] = {"width": cw, "height": ch, "within_800x800": ok}

    metrics = {
        "titlebar_height_px": normal_geom["titlebar_height"],
        "maximized_titlebar_height_px": (
            maximized_geom["titlebar_height"]
            if maximized_geom is not None
            else {
                "status": "inconclusive",
                "measured_px": None,
                "target_px": 22,
                "pass_range_px": [20, 24],
                "note": "full-maximized.png not captured in this pass.",
            }
        ),
        "side_bottom_border_px": normal_geom["side_bottom_border"],
        "superbar_height_px": superbar_height,
        "bevel_luminance_step": bevel_metric,
        "active_vs_inactive_desaturation": desat_metric,
        "blur_variance_ratio": blur_metric,
        "titlebar_text_halo": halo_metric,
    }

    counts = {"pass": 0, "fail": 0, "inconclusive": 0}
    for m in metrics.values():
        st = m.get("status", "inconclusive")
        counts[st] = counts.get(st, 0) + 1

    payload = {
        "schema_version": 1,
        "screen_size": [sw, sh],
        "all_crops_within_800x800": all_within,
        "crop_dimensions": crop_dims,
        "summary": counts,
        "metrics": metrics,
    }

    out_path.write_text(json.dumps(payload, indent=2) + "\n")
    print(
        f"[Stage 2] Deterministic probe complete -> {out_path} "
        f"(pass={counts['pass']}, fail={counts['fail']}, inconclusive={counts['inconclusive']}, "
        f"crops_<=800={all_within})"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
