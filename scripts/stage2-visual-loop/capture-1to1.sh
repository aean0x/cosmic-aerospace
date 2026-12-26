#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
source "$ROOT_DIR/scripts/stage2-visual-loop/_nested.sh"
OUT_DIR="${1:-$ROOT_DIR/stage2-captures/1to1-latest}"
FOOT="$(need_tool foot)"
WALLPAPER="${WALLPAPER:-/nix/store/1x9dk10ymr8h25zsyhv7zg5z7z5qbs1f-aerospace-glass-assets-1.0.0/share/aerospace/win7-wallpaper.jpg}"
ASSETS_DIR="${AERO_GLASS_ASSETS_DIR:-$(dirname "$WALLPAPER")}"
nested_env_init "$ROOT_DIR" cosmic-1to1 "$OUT_DIR" 1280 800

"$FOOT" --title="Aero Reference Window" -o main.window-size-pixels=760x500 >/dev/null 2>&1 & FOOT1_PID="$!"; NESTED_PIDS+=("$FOOT1_PID"); sleep 2.0
"$GRIM" "$OUT_DIR/foot-active.png"
"$FOOT" --title="Background Window" -o main.window-size-pixels=500x360 >/dev/null 2>&1 & FOOT2_PID="$!"; NESTED_PIDS+=("$FOOT2_PID"); sleep 1.5
"$GRIM" "$OUT_DIR/two-windows.png"
kill "$FOOT1_PID" "$FOOT2_PID" 2>/dev/null || true; sleep 0.6

if command -v cosmic-term >/dev/null 2>&1; then
  cosmic-term >/dev/null 2>&1 & CT_PID="$!"; NESTED_PIDS+=("$CT_PID"); sleep 2.5
  "$XDO" mousemove 1156 756 mousedown 1 sleep 0.15 mousemove 960 505 sleep 0.25 mouseup 1 2>/dev/null || true; sleep 0.8
  "$XDO" mousemove 800 18 mousedown 1 sleep 0.3 mousemove 800 26 sleep 0.8 mousemove 899 133 sleep 0.4 mouseup 1 2>/dev/null || true; sleep 0.8
  "$XDO" mousemove 640 360 click 1 2>/dev/null || true; sleep 0.5
  "$GRIM" "$OUT_DIR/cosmic-terminal.png"
  kill "$CT_PID" 2>/dev/null || true
fi
"$PY" "$ROOT_DIR/scripts/stage2-visual-loop/compare-1to1.py" "$ROOT_DIR/reference/atp-1to1" "$OUT_DIR" "$OUT_DIR/cmp"
echo "[1to1] Done -> $OUT_DIR/cmp"
