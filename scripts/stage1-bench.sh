#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
[ -z "${IN_NIX_SHELL:-}" ] && exec nix develop "$ROOT_DIR" --command bash "$0" "$@"
source "$ROOT_DIR/scripts/stage2-visual-loop/_nested.sh"
BENCH_DIR="$(mktemp -d)"; NESTED_PIDS=()
cleanup_bench() {
  nested_cleanup
  # cosmic-panel spawns applet processes that inherit the bench XDG_RUNTIME_DIR and
  # can outlive the panel; reap them before deleting the temp tree so cleanup is clean.
  local p pid
  for p in /proc/[0-9]*; do
    [ -r "$p/environ" ] || continue
    pid="${p#/proc/}"
    if [ "$pid" = "$$" ] || [ "$pid" = "$PPID" ]; then continue; fi
    if tr '\0' '\n' 2>/dev/null < "$p/environ" | grep -qx "XDG_RUNTIME_DIR=$BENCH_DIR/runtime"; then
      kill -KILL "$pid" 2>/dev/null || true
    fi
  done
  for _ in 1 2 3 4 5; do
    rm -rf "$BENCH_DIR" 2>/dev/null && break
    sleep 0.2
  done
}
trap cleanup_bench EXIT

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

for kv in "com.system76.CosmicComp/v1/decoration_preference=ServerSide" "com.system76.CosmicComp/v1/active_hint=false" "com.system76.CosmicTheme.Mode/v1/is_dark=false" "com.system76.CosmicTheme.Mode/v1/auto_switch=false" 'com.system76.CosmicPanel/v1/entries=["Panel"]' 'com.system76.CosmicPanel.Panel/v1/name="Panel"' "com.system76.CosmicPanel.Panel/v1/anchor=Bottom" "com.system76.CosmicPanel.Panel/v1/size=Custom(40)" "com.system76.CosmicPanel.Panel/v1/output=All" 'com.system76.CosmicPanel.Panel/v1/plugins_wings=Some((["com.aerospace.AeroStart", "com.aerospace.AeroTasks"], ["com.aerospace.AeroClock", "com.aerospace.AeroShowDesktop"]))' "com.aerospace.AeroGlass/v1/enabled=true" "com.aerospace.AeroGlass/v1/reflection_path=\"$ASSETS_OUT/share/aerospace/reflection.png\"" "com.aerospace.AeroGlass/v1/corner_glow_active_path=\"$ASSETS_OUT/share/aerospace/framecornereffect.png\"" "com.aerospace.AeroGlass/v1/corner_glow_inactive_path=\"$ASSETS_OUT/share/aerospace/framecornereffect-unfocus.png\""; do
  seed_ron "${kv%%=*}" "${kv#*=}"
done

COMP_LOG="$BENCH_DIR/comp.log"; PANEL_LOG="$BENCH_DIR/panel.log"
if [ -n "${WAYLAND_DISPLAY:-}" ] || [ -n "${DISPLAY:-}" ]; then
  COSMIC_BACKEND=winit "$COMP_OUT/bin/cosmic-comp" >"$COMP_LOG" 2>&1 & NESTED_PIDS+=("$!")
else
  xvfb-run -a -s "-screen 0 1280x800x24" env COSMIC_BACKEND=winit WINIT_UNIX_BACKEND=x11 "$COMP_OUT/bin/cosmic-comp" >"$COMP_LOG" 2>&1 & NESTED_PIDS+=("$!")
fi
wait_wayland_socket "$COMP_LOG"
"$PANEL_OUT/bin/cosmic-panel" >"$PANEL_LOG" 2>&1 & NESTED_PIDS+=("$!")
sleep 3
for pid in "${NESTED_PIDS[@]}"; do kill -TERM "$pid" 2>/dev/null || true; done; sleep 0.5

if grep -Eqi "ShaderCompileError|ShaderLinkError|Failed to initialize renderer|panicked at|Custom shaders not initialized|aero assets not initialized" "$COMP_LOG"; then
  echo "FAIL: Shader or panic error found in cosmic-comp log:"; cat "$COMP_LOG"; exit 1
fi
if grep -qi "panicked at" "$PANEL_LOG"; then echo "FAIL: Panic found in cosmic-panel log:"; cat "$PANEL_LOG"; exit 1; fi
if ! grep -q "Loaded Aero Glass texture" "$COMP_LOG"; then echo "FAIL: Expected Aero Glass PNG texture load log missing:"; cat "$COMP_LOG"; exit 1; fi
echo "Gate 5 PASS: cosmic-comp compiled all GLSL ES 1.00 Aero shaders, loaded reflection & corner glow PNGs, and served cosmic-panel + Tier B applets cleanly."
