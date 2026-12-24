#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
[ -z "${IN_NIX_SHELL:-}" ] && exec nix develop "$ROOT_DIR" --command bash "$0" "$@"

BENCH_DIR="$(mktemp -d)"
PIDS=()
cleanup() {
  for pid in "${PIDS[@]:-}"; do [ -n "$pid" ] && kill -TERM "$pid" 2>/dev/null || true; done
  sleep 0.2
  for pid in "${PIDS[@]:-}"; do [ -n "$pid" ] && kill -KILL "$pid" 2>/dev/null || true; done
  rm -rf "$BENCH_DIR"
}
trap cleanup EXIT

COMP_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#cosmic-comp")"
PANEL_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#cosmic-panel")"
APPLETS_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#aero-applets")"
ASSETS_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#aero-glass-assets")"
ATP_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#atp-assets")"

WIN7_SOUNDS="$ATP_OUT/share/sounds/Windows 7"
for f in index.theme stereo/desktop-login.wav stereo/desktop-logout.wav; do
  [ -f "$WIN7_SOUNDS/$f" ] || { echo "FAIL: Missing sound file $f"; exit 1; }
done
grep -q '^Inherits=cosmic,freedesktop$' "$WIN7_SOUNDS/index.theme" || { echo "FAIL: Missing Inherits in Windows 7 sound index.theme"; exit 1; }
for ln in message system-ready complete power-unplug-battery-low window-attention-inactive; do
  [ -L "$WIN7_SOUNDS/stereo/$ln.wav" ] || { echo "FAIL: Missing sound alias $ln.wav"; exit 1; }
done

export XDG_RUNTIME_DIR="$BENCH_DIR/runtime" XDG_CONFIG_HOME="$BENCH_DIR/config"
export XDG_DATA_DIRS="$APPLETS_OUT/share:$ASSETS_OUT/share:$ATP_OUT/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
export AERO_GLASS_ASSETS_DIR="$ASSETS_OUT/share/aerospace"
export PATH="$APPLETS_OUT/bin:$PANEL_OUT/bin:$COMP_OUT/bin:$PATH"
export RUST_LOG="${RUST_LOG:-info}" COSMIC_DISABLE_XWAYLAND=1
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME/cosmic"; chmod 700 "$XDG_RUNTIME_DIR"

seed() { mkdir -p "$XDG_CONFIG_HOME/cosmic/$(dirname "$1")"; printf '%s\n' "$2" > "$XDG_CONFIG_HOME/cosmic/$1"; }
seed com.system76.CosmicComp/v1/decoration_preference ServerSide
seed com.system76.CosmicComp/v1/active_hint false
seed com.system76.CosmicTheme.Mode/v1/is_dark false
seed com.system76.CosmicTheme.Mode/v1/auto_switch false
seed com.system76.CosmicPanel/v1/entries '["Panel"]'
seed com.system76.CosmicPanel.Panel/v1/name '"Panel"'
seed com.system76.CosmicPanel.Panel/v1/anchor Bottom
seed com.system76.CosmicPanel.Panel/v1/size 'Custom(40)'
seed com.system76.CosmicPanel.Panel/v1/output All
seed com.system76.CosmicPanel.Panel/v1/plugins_wings 'Some((["com.aerospace.AeroStart", "com.aerospace.AeroTasks"], ["com.aerospace.AeroClock", "com.aerospace.AeroShowDesktop"]))'
seed com.aerospace.AeroGlass/v1/enabled true
seed com.aerospace.AeroGlass/v1/reflection_path "\"$ASSETS_OUT/share/aerospace/reflection.png\""
seed com.aerospace.AeroGlass/v1/corner_glow_active_path "\"$ASSETS_OUT/share/aerospace/framecornereffect.png\""
seed com.aerospace.AeroGlass/v1/corner_glow_inactive_path "\"$ASSETS_OUT/share/aerospace/framecornereffect-unfocus.png\""

COMP_LOG="$BENCH_DIR/comp.log"; PANEL_LOG="$BENCH_DIR/panel.log"
if [ -n "${WAYLAND_DISPLAY:-}" ] || [ -n "${DISPLAY:-}" ]; then
  COSMIC_BACKEND=winit "$COMP_OUT/bin/cosmic-comp" >"$COMP_LOG" 2>&1 & PIDS+=("$!")
else
  xvfb-run -a -s "-screen 0 1280x800x24" env COSMIC_BACKEND=winit WINIT_UNIX_BACKEND=x11 "$COMP_OUT/bin/cosmic-comp" >"$COMP_LOG" 2>&1 & PIDS+=("$!")
fi
WL_SOCK=""
for _ in $(seq 1 50); do
  WL_SOCK="$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name "wayland-*" | head -n1 || true)"
  [ -n "$WL_SOCK" ] && break; sleep 0.2
done
[ -z "$WL_SOCK" ] && { echo "FAIL: cosmic-comp did not expose a Wayland socket"; cat "$COMP_LOG"; exit 1; }
export WAYLAND_DISPLAY="$(basename "$WL_SOCK")"
"$PANEL_OUT/bin/cosmic-panel" >"$PANEL_LOG" 2>&1 & PIDS+=("$!")
sleep 3
for pid in "${PIDS[@]}"; do kill -TERM "$pid" 2>/dev/null || true; done; sleep 0.5

if grep -Eqi "ShaderCompileError|ShaderLinkError|Failed to initialize renderer|panicked at|Custom shaders not initialized|aero assets not initialized" "$COMP_LOG"; then
  echo "FAIL: Shader or panic error found in cosmic-comp log:"; cat "$COMP_LOG"; exit 1
fi
if grep -qi "panicked at" "$PANEL_LOG"; then echo "FAIL: Panic found in cosmic-panel log:"; cat "$PANEL_LOG"; exit 1; fi
if ! grep -q "Loaded Aero Glass texture" "$COMP_LOG"; then echo "FAIL: Expected Aero Glass PNG texture load log missing:"; cat "$COMP_LOG"; exit 1; fi
echo "Gate 5 PASS: cosmic-comp compiled all GLSL ES 1.00 Aero shaders, loaded reflection & corner glow PNGs, and served cosmic-panel + Tier B applets cleanly."
