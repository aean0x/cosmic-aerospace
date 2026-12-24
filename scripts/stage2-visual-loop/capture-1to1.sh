#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
source "$ROOT_DIR/scripts/stage2-visual-loop/_nested.sh"
OUT_DIR="${1:-$ROOT_DIR/stage2-captures/1to1-latest}"
COMP_BIN="${COMP_BIN:-$([ -x "$ROOT_DIR/result-comp/bin/cosmic-comp" ] && echo "$ROOT_DIR/result-comp/bin/cosmic-comp" || command -v cosmic-comp)}"
PANEL_BIN="${PANEL_BIN:-$([ -x "$ROOT_DIR/result-panel/bin/cosmic-panel" ] && echo "$ROOT_DIR/result-panel/bin/cosmic-panel" || command -v cosmic-panel)}"
APPLETS_BIN="${APPLETS_BIN:-$([ -d "$ROOT_DIR/result-applets/bin" ] && echo "$ROOT_DIR/result-applets/bin" || dirname "$(command -v aero-start)")}"
GRIM="$(need_tool grim /nix/store/yc3jxn77fqnc9yddmbqy729asxavik-grim-1.5.0/bin/grim)"
FOOT="$(need_tool foot /nix/store/hnimfh8z62sdmn11ynbn9udb461qq44-foot-1.27.0/bin/foot)"
PY="$(need_tool python3 /nix/store/kxqvnmkwqujws7w7bs1kd4bxc911q-python3-3.14.10-env/bin/python3)"
XDO="$(need_tool xdotool /nix/store/1bqs4wgpcxr0xm632w3j2bv9xflsf7gq-xdotool-3.20211022.1/bin/xdotool)"
WALLPAPER="${WALLPAPER:-/nix/store/1x9dk10ymr8h25zsyhv7zg5z7z5qbs1f-aerospace-glass-assets-1.0.0/share/aerospace/win7-wallpaper.jpg}"
ASSETS_DIR="${AERO_GLASS_ASSETS_DIR:-$(dirname "$WALLPAPER")}"

WORK="$(mktemp -d /tmp/cosmic-1to1.XXXXXX)"; NESTED_PIDS=()
trap 'nested_cleanup; rm -rf "$WORK"' EXIT
mkdir -p "$OUT_DIR" "$WORK/runtime" "$WORK/config"; chmod 700 "$WORK/runtime"
export XDG_RUNTIME_DIR="$WORK/runtime" XDG_CONFIG_HOME="$WORK/config" AERO_GLASS_ASSETS_DIR="$ASSETS_DIR"
export XDG_DATA_DIRS="$(dirname "$APPLETS_BIN")/share:/run/current-system/sw/share:${XDG_DATA_DIRS:-/usr/share}"
export PATH="$APPLETS_BIN:/run/current-system/sw/bin:$PATH" XCURSOR_THEME=Win7OS-cursors

seed_standard_cosmic "$ROOT_DIR" "$WALLPAPER" 40
seed_aero_glass "$ASSETS_DIR"
nested_start "$WORK" "$COMP_BIN" "$PANEL_BIN" 1280 800 "$OUT_DIR"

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
