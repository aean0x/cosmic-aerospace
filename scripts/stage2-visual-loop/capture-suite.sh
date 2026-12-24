#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${1:-$ROOT_DIR/stage2-captures/$(date +%Y%m%d-%H%M%S)}"
if ! python3 -c "import PIL" >/dev/null 2>&1; then
  [ -z "${IN_NIX_SHELL:-}" ] && command -v nix >/dev/null 2>&1 && exec nix develop "$ROOT_DIR" --command bash "$0" "$@"
  echo "ERROR: Python 3 with Pillow (PIL) is required." >&2; exit 1
fi
[ -z "${WAYLAND_DISPLAY:-}" ] && { echo "ERROR: capture-suite.sh must run inside a live Wayland COSMIC session (WAYLAND_DISPLAY unset)." >&2; exit 1; }
mkdir -p "$OUT_DIR/crops"

capture_full() {
  if command -v grim >/dev/null 2>&1; then grim "$1"
  elif command -v cosmic-screenshot >/dev/null 2>&1; then
    local td f; td="$(mktemp -d "$OUT_DIR/.shot.XXXXXX")"
    cosmic-screenshot --interactive=false --notify=false --save-dir "$td"
    f="$(ls -t "$td"/*.png | head -n1)"; mv "$f" "$1"; rmdir "$td" 2>/dev/null || true
  else echo "ERROR: Neither grim nor cosmic-screenshot found in PATH." >&2; exit 1; fi
}

echo "[Stage 2] Capturing full-frame baseline desktop (input ONLY for crops/probing — NEVER sent to ds4.1f)..."
capture_full "$OUT_DIR/full-desktop.png"
prompt_shot() {
  if [ -n "${STAGE2_INTERACTIVE:-}" ] && [ ! -f "$OUT_DIR/$1" ]; then
    read -r -p "$2" ans; [ "${ans:-}" != "s" ] && capture_full "$OUT_DIR/$1"
  fi
}
prompt_shot full-start-menu.png "[Stage 2] Click the Start Orb so the Start Menu popup is open, then press Enter (or 's' to reuse baseline): "
prompt_shot full-maximized.png "[Stage 2] Maximize an SSD window to measure 22px/0px frame metrics, then press Enter (or 's' to skip): "
prompt_shot full-wallpaper.png "[Stage 2] Minimize all windows for clean unblurred wallpaper reference, then press Enter (or 's' to skip): "

python3 - "$OUT_DIR" "${STAGE2_WINDOW_RECT:-}" "${STAGE2_INACTIVE_RECT:-}" "$ROOT_DIR/scripts/stage2-visual-loop" <<'PY'
import json, pathlib, sys
sys.path.insert(0, sys.argv[4])
from PIL import Image
from _img import MAX_CROP_DIM, luma

out, wr, ir = pathlib.Path(sys.argv[1]), sys.argv[2].strip(), sys.argv[3].strip()
full = Image.open(out / "full-desktop.png").convert("RGB"); sw, sh = full.size

def parse_rect(raw):
    if not raw: return None
    ps = [int(p.strip()) for p in raw.split(",")]
    if len(ps) != 4: raise SystemExit(f"Invalid rect '{raw}': expected x,y,w,h")
    x, y, w, h = ps; return (max(0, x), max(0, y), max(64, min(w, sw - max(0, x))), max(64, min(h, sh - max(0, y))))

def detect_win(im, x0, x1):
    px, by, bs, bsp = im.load(), None, 0.0, None
    for y in range(max(12, int(sh * 0.03)), min(sh - 120, int(sh * 0.65))):
        rs, br = None, (0, 0)
        for x in range(x0, x1):
            lo, li = luma(px[x, y]), luma(px[x, y + 1])
            if li - lo >= 0.14 and lo <= 0.45: rs = x if rs is None else rs
            elif rs is not None:
                if x - rs > br[1] - br[0]: br = (rs, x)
                rs = None
        if rs is not None and x1 - rs > br[1] - br[0]: br = (rs, x1)
        if br[1] - br[0] >= 180 and br[1] - br[0] > bs: bs, by, bsp = float(br[1] - br[0]), y, br
    if by is not None and bsp is not None:
        rx = max(0, bsp[0] - 8); return (rx, by, min(sw - rx, bsp[1] - bsp[0] + 16), min(sh - 48 - by, max(240, int(sh * 0.55)))), True
    fx = x0 + max(16, (x1 - x0) // 12); return (fx, max(24, sh // 6), max(320, min(sw - fx - 16, (x1 - x0) * 5 // 6)), max(240, sh // 2)), False

ar, adet = (parse_rect(wr), False) if wr else detect_win(full, 0, sw // 2 + sw // 6)
ir_r, idet = (parse_rect(ir), False) if ir else detect_win(full, sw // 2, sw)
ax, ay, aw, ah = ar
clamp = lambda im, x, y, w, h: (max(0, min(x, im.width - 1)), max(0, min(y, im.height - 1)), max(max(0, min(x, im.width - 1)) + 1, min(max(0, min(x, im.width - 1)) + w, im.width)), max(max(0, min(y, im.height - 1)) + 1, min(max(0, min(y, im.height - 1)) + h, im.height)))

def save_crop(im, name, box, scale=1):
    c = im.crop(box)
    if scale > 1: c = c.resize((c.width * scale, c.height * scale), Image.Resampling.NEAREST)
    if c.width > MAX_CROP_DIM or c.height > MAX_CROP_DIM:
        r = min(MAX_CROP_DIM / c.width, MAX_CROP_DIM / c.height); c = c.resize((max(1, int(c.width * r)), max(1, int(c.height * r))), Image.Resampling.NEAREST)
    assert c.width <= MAX_CROP_DIM and c.height <= MAX_CROP_DIM
    c.save(out / "crops" / name)
    print(f"  -> crops/{name}: {c.width}x{c.height} px (scale={scale}x, <= {MAX_CROP_DIM}x{MAX_CROP_DIM} OK)")
    return {"path": f"crops/{name}", "source_box": list(box), "scale": scale, "width": c.width, "height": c.height}

sm_p = out / "full-start-menu.png"
sm = Image.open(sm_p).convert("RGB") if sm_p.exists() else full
crops = {
    "caption-buttons-2x.png": save_crop(full, "caption-buttons-2x.png", clamp(full, ax + aw - 144, max(0, ay - 6), 148, 48), 2),
    "corner-bevel-2x.png": save_crop(full, "corner-bevel-2x.png", clamp(full, max(0, ax - 8), max(0, ay - 8), 96, 96), 2),
    "titlebar-halo-2x.png": save_crop(full, "titlebar-halo-2x.png", clamp(full, ax, max(0, ay - 6), min(320, aw), 48), 2),
    "superbar-gloss-2x.png": save_crop(full, "superbar-gloss-2x.png", clamp(full, 0, max(0, sh - 48), min(380, sw), 48), 2),
    "start-orb-2x.png": save_crop(full, "start-orb-2x.png", clamp(full, 0, max(0, sh - 48), min(72, sw), 48), 2),
    "start-menu-split.png": save_crop(sm, "start-menu-split.png", clamp(sm, 0, max(0, sm.height - 620), min(800, sm.width), min(620, sm.height)), 1),
    "glass-reflection.png": save_crop(full, "glass-reflection.png", clamp(full, ax, max(0, ay - 8), min(480, aw), min(160, ah)), 1),
}
(out / "capture-manifest.json").write_text(json.dumps({
    "screen_width": sw, "screen_height": sh, "max_crop_dim": MAX_CROP_DIM,
    "active_window_rect": list(ar), "active_window_auto_detected": adet,
    "inactive_window_rect": list(ir_r), "inactive_window_auto_detected": idet,
    "has_start_menu_capture": sm_p.exists(), "has_maximized_capture": (out / "full-maximized.png").exists(),
    "has_wallpaper_capture": (out / "full-wallpaper.png").exists(), "crops": crops,
}, indent=2) + "\n")
PY
echo "[Stage 2] Capture bundle complete: $OUT_DIR"
