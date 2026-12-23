#!/usr/bin/env bash
# Stage 2 Desktop-PC Visual Capture Suite (DeepSeek-ViT <=800x800 2x Nearest-Neighbor Workaround)
# STRICTLY DO NOT EXECUTE IN STAGE 1 — Run only on live nix-pc COSMIC session.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${1:-$ROOT_DIR/stage2-captures/$(date +%Y%m%d-%H%M%S)}"

# Ensure Python + Pillow are available without surprising host-PATH failures
if ! python3 -c "import PIL" >/dev/null 2>&1; then
  if [ -z "${IN_NIX_SHELL:-}" ] && command -v nix >/dev/null 2>&1; then
    exec nix develop "$ROOT_DIR" --command bash "$0" "$@"
  fi
  echo "ERROR: Python 3 with Pillow (PIL) is required. Enter 'nix develop' or install python3Packages.pillow." >&2
  exit 1
fi

if [ -z "${WAYLAND_DISPLAY:-}" ]; then
  echo "ERROR: capture-suite.sh must run inside a live Wayland COSMIC session (WAYLAND_DISPLAY unset)." >&2
  exit 1
fi

mkdir -p "$OUT_DIR/crops"

capture_full() {
  local dest="$1"
  if command -v grim >/dev/null 2>&1; then
    grim "$dest"
  elif command -v cosmic-screenshot >/dev/null 2>&1; then
    local tmpdir
    tmpdir="$(mktemp -d "$OUT_DIR/.shot.XXXXXX")"
    cosmic-screenshot --interactive=false --notify=false --save-dir "$tmpdir"
    local latest
    latest="$(ls -t "$tmpdir"/*.png | head -n1)"
    mv "$latest" "$dest"
    rmdir "$tmpdir" 2>/dev/null || true
  else
    echo "ERROR: Neither grim nor cosmic-screenshot found in PATH." >&2
    exit 1
  fi
}

echo "[Stage 2] Capturing full-frame baseline desktop (input ONLY for crops/probing — NEVER sent to ds4.1f)..."
capture_full "$OUT_DIR/full-desktop.png"

if [ -n "${STAGE2_INTERACTIVE:-}" ] && [ ! -f "$OUT_DIR/full-start-menu.png" ]; then
  read -r -p "[Stage 2] Click the Start Orb so the Start Menu popup is open, then press Enter (or 's' to reuse baseline): " ans
  if [ "${ans:-}" != "s" ]; then
    capture_full "$OUT_DIR/full-start-menu.png"
  fi
fi

if [ -n "${STAGE2_INTERACTIVE:-}" ] && [ ! -f "$OUT_DIR/full-maximized.png" ]; then
  read -r -p "[Stage 2] Maximize an SSD window to measure 22px/0px frame metrics, then press Enter (or 's' to skip): " ans
  if [ "${ans:-}" != "s" ]; then
    capture_full "$OUT_DIR/full-maximized.png"
  fi
fi

if [ -n "${STAGE2_INTERACTIVE:-}" ] && [ ! -f "$OUT_DIR/full-wallpaper.png" ]; then
  read -r -p "[Stage 2] Minimize all windows for clean unblurred wallpaper reference, then press Enter (or 's' to skip): " ans
  if [ "${ans:-}" != "s" ]; then
    capture_full "$OUT_DIR/full-wallpaper.png"
  fi
fi

echo "[Stage 2] Slicing <=800x800 px crops with 2x nearest-neighbor upscaling for DeepSeek-ViT..."
python3 - "$OUT_DIR" "${STAGE2_WINDOW_RECT:-}" "${STAGE2_INACTIVE_RECT:-}" <<'PY'
import json
import pathlib
import sys
from PIL import Image

out_dir = pathlib.Path(sys.argv[1])
win_rect_arg = sys.argv[2].strip()
inact_rect_arg = sys.argv[3].strip()

MAX_DIM = 800
full_path = out_dir / "full-desktop.png"
full_im = Image.open(full_path).convert("RGB")
sw, sh = full_im.size


def parse_rect(raw: str):
    if not raw:
        return None
    parts = [int(p.strip()) for p in raw.split(",")]
    if len(parts) != 4:
        raise SystemExit(f"Invalid rect '{raw}': expected x,y,w,h")
    x, y, w, h = parts
    return (max(0, x), max(0, y), max(64, min(w, sw - max(0, x))), max(64, min(h, sh - max(0, y))))


def luma(rgb):
    return (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) / 255.0


def detect_window_rect(im: Image.Image, x0: int, x1: int):
    """Find the top-most horizontal 1px dark outer bevel + 1px bright inner highlight pair."""
    px = im.load()
    y_min = max(12, int(sh * 0.03))
    y_max = min(sh - 120, int(sh * 0.65))
    best_y = None
    best_score = 0.0
    best_span = None

    for y in range(y_min, y_max):
        run_start = None
        best_run = (0, 0)
        for x in range(x0, x1):
            l_out = luma(px[x, y])
            l_in = luma(px[x, y + 1])
            if (l_in - l_out) >= 0.14 and l_out <= 0.45:
                if run_start is None:
                    run_start = x
            else:
                if run_start is not None:
                    if (x - run_start) > (best_run[1] - best_run[0]):
                        best_run = (run_start, x)
                    run_start = None
        if run_start is not None and (x1 - run_start) > (best_run[1] - best_run[0]):
            best_run = (run_start, x1)
        run_len = best_run[1] - best_run[0]
        if run_len >= 180:
            score = float(run_len)
            if score > best_score:
                best_score = score
                best_y = y
                best_span = best_run

    if best_y is not None and best_span is not None:
        rx = max(0, best_span[0] - 8)
        rw = min(sw - rx, (best_span[1] - best_span[0]) + 16)
        rh = min(sh - 48 - best_y, max(240, int(sh * 0.55)))
        return (rx, best_y, rw, rh), True

    # Deterministic fallback when desktop has no detectable bevel run
    fx = x0 + max(16, (x1 - x0) // 12)
    fy = max(24, sh // 6)
    fw = max(320, min(sw - fx - 16, (x1 - x0) * 5 // 6))
    fh = max(240, sh // 2)
    return (fx, fy, fw, fh), False


active_rect = parse_rect(win_rect_arg)
active_detected = False
if active_rect is None:
    active_rect, active_detected = detect_window_rect(full_im, 0, sw // 2 + sw // 6)

inactive_rect = parse_rect(inact_rect_arg)
inactive_detected = False
if inactive_rect is None:
    inactive_rect, inactive_detected = detect_window_rect(full_im, sw // 2, sw)

ax, ay, aw, ah = active_rect


def clamp_box(im: Image.Image, x: int, y: int, w: int, h: int):
    iw, ih = im.size
    x0 = max(0, min(x, iw - 1))
    y0 = max(0, min(y, ih - 1))
    x1 = max(x0 + 1, min(x0 + w, iw))
    y1 = max(y0 + 1, min(y0 + h, ih))
    return (x0, y0, x1, y1)


def save_crop(im: Image.Image, name: str, box: tuple[int, int, int, int], scale: int = 1):
    crop = im.crop(box)
    if scale > 1:
        crop = crop.resize((crop.width * scale, crop.height * scale), Image.Resampling.NEAREST)
    # Hard DeepSeek-ViT <=800x800 guard (prevent 1300x1300 auto-downscale & 3x3 unshuffle blur)
    if crop.width > MAX_DIM or crop.height > MAX_DIM:
        ratio = min(MAX_DIM / crop.width, MAX_DIM / crop.height)
        new_w = max(1, int(crop.width * ratio))
        new_h = max(1, int(crop.height * ratio))
        crop = crop.resize((new_w, new_h), Image.Resampling.NEAREST)
    assert crop.width <= MAX_DIM and crop.height <= MAX_DIM, (
        f"Crop {name} exceeded {MAX_DIM}x{MAX_DIM}: {crop.width}x{crop.height}"
    )
    dest = out_dir / "crops" / name
    crop.save(dest)
    return {
        "path": f"crops/{name}",
        "source_box": list(box),
        "scale": scale,
        "width": crop.width,
        "height": crop.height,
    }


start_menu_src_path = out_dir / "full-start-menu.png"
start_menu_im = Image.open(start_menu_src_path).convert("RGB") if start_menu_src_path.exists() else full_im

crops_meta = {}
# 1. Caption buttons (top-right of active window): 140x48 native -> 280x96 at 2x NEAREST
crops_meta["caption-buttons-2x.png"] = save_crop(
    full_im,
    "caption-buttons-2x.png",
    clamp_box(full_im, ax + aw - 144, max(0, ay - 6), 148, 48),
    scale=2,
)
# 2. Corner bevel & 8px border (top-left of active window): 96x96 native -> 192x192 at 2x NEAREST
crops_meta["corner-bevel-2x.png"] = save_crop(
    full_im,
    "corner-bevel-2x.png",
    clamp_box(full_im, max(0, ax - 8), max(0, ay - 8), 96, 96),
    scale=2,
)
# 3. Titlebar icon + Segoe UI text + white glow halo: 320x48 native -> 640x96 at 2x NEAREST
crops_meta["titlebar-halo-2x.png"] = save_crop(
    full_im,
    "titlebar-halo-2x.png",
    clamp_box(full_im, ax, max(0, ay - 6), min(320, aw), 48),
    scale=2,
)
# 4. Superbar 40px glossy bottom bevel & horizon split: 380x48 native -> 760x96 at 2x NEAREST
crops_meta["superbar-gloss-2x.png"] = save_crop(
    full_im,
    "superbar-gloss-2x.png",
    clamp_box(full_im, 0, max(0, sh - 48), min(380, sw), 48),
    scale=2,
)
# 5. Start Orb bottom-left: 72x48 native -> 144x96 at 2x NEAREST
crops_meta["start-orb-2x.png"] = save_crop(
    full_im,
    "start-orb-2x.png",
    clamp_box(full_im, 0, max(0, sh - 48), min(72, sw), 48),
    scale=2,
)
# 6. Start Menu v2 three-column glass popup (Compact 620..Large 780 x <=596 + Superbar): <=800x620 native
sm_w, sm_h = start_menu_im.size
crops_meta["start-menu-split.png"] = save_crop(
    start_menu_im,
    "start-menu-split.png",
    clamp_box(start_menu_im, 0, max(0, sm_h - 620), min(800, sm_w), min(620, sm_h)),
    scale=1,
)
# 7. Glass reflection + DWM colorization band: 480x160 native
crops_meta["glass-reflection.png"] = save_crop(
    full_im,
    "glass-reflection.png",
    clamp_box(full_im, ax, max(0, ay - 8), min(480, aw), min(160, ah)),
    scale=1,
)

manifest = {
    "screen_width": sw,
    "screen_height": sh,
    "max_crop_dim": MAX_DIM,
    "active_window_rect": list(active_rect),
    "active_window_auto_detected": active_detected,
    "inactive_window_rect": list(inactive_rect),
    "inactive_window_auto_detected": inactive_detected,
    "has_start_menu_capture": start_menu_src_path.exists(),
    "has_maximized_capture": (out_dir / "full-maximized.png").exists(),
    "has_wallpaper_capture": (out_dir / "full-wallpaper.png").exists(),
    "crops": crops_meta,
}

manifest_path = out_dir / "capture-manifest.json"
manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")

for name, info in crops_meta.items():
    w, h = info["width"], info["height"]
    if w > MAX_DIM or h > MAX_DIM:
        raise SystemExit(f"FAIL: Crop {name} is {w}x{h} (> {MAX_DIM}x{MAX_DIM})")
    print(f"  -> {info['path']}: {w}x{h} px (scale={info['scale']}x, <= {MAX_DIM}x{MAX_DIM} OK)")
PY

echo "[Stage 2] Capture bundle complete: $OUT_DIR"
