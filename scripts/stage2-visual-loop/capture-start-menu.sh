#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
source "$ROOT_DIR/scripts/stage2-visual-loop/_nested.sh"
OUT_DIR="${1:-$ROOT_DIR/stage2-captures/start-menu-latest}"
WALLPAPER="${WALLPAPER:-/nix/store/1x9dk10ymr8h25zsyhv7zg5z7z5qbs1f-aerospace-glass-assets-1.0.0/share/aerospace/win7-wallpaper.jpg}"
ASSETS_DIR="${AERO_GLASS_ASSETS_DIR:-$(dirname "$WALLPAPER")}"
nested_env_init "$ROOT_DIR" cosmic-sm "$OUT_DIR" 1280 800

"$XDO" mousemove 28 780 click 1 2>/dev/null || true; sleep 2.0
"$XDO" mousemove 900 500 2>/dev/null || true; sleep 0.5
"$GRIM" "$OUT_DIR/cosmic-start-menu.png"
"$PY" "$ROOT_DIR/scripts/stage2-visual-loop/compare-start-menu.py" "$ROOT_DIR/reference/win7-first-party/win7-start-menu-superbar.png" "$OUT_DIR/cosmic-start-menu.png" "$OUT_DIR/cmp"
echo "[start-menu] Done -> $OUT_DIR/cmp"
