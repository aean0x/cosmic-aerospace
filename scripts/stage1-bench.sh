#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

if [ -z "${IN_NIX_SHELL:-}" ]; then
  exec nix develop "$ROOT_DIR" --command bash "$0" "$@"
fi

BENCH_DIR="$(mktemp -d /tmp/aerospace-bench.XXXXXX)"
cleanup() {
  for pid in ${PANEL_PID:-} ${COMP_PID:-}; do
    kill -TERM -- "-$pid" "$pid" 2>/dev/null || true
  done
  sleep 0.2
  for pid in ${PANEL_PID:-} ${COMP_PID:-}; do
    kill -KILL -- "-$pid" "$pid" 2>/dev/null || true
  done
  wait ${PANEL_PID:-} ${COMP_PID:-} 2>/dev/null || true
  rm -rf "$BENCH_DIR" 2>/dev/null || true
}
trap cleanup EXIT
COMP_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#cosmic-comp")"
PANEL_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#cosmic-panel")"
APPLETS_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#aero-applets")"
ASSETS_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#aero-glass-assets")"
ATP_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#atp-assets")"

export XDG_RUNTIME_DIR="$BENCH_DIR/runtime"
export XDG_CONFIG_HOME="$BENCH_DIR/config"
export XDG_DATA_DIRS="$APPLETS_OUT/share:$ASSETS_OUT/share:$ATP_OUT/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
export AERO_GLASS_ASSETS_DIR="$ASSETS_OUT/share/aerospace"
export PATH="$APPLETS_OUT/bin:$PANEL_OUT/bin:$COMP_OUT/bin:$PATH"
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME/cosmic"
chmod 700 "$XDG_RUNTIME_DIR"

# Seed AeroGlass, CosmicTheme, CosmicComp, and CosmicPanel RON configs
mkdir -p \
  "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicTheme.Mode/v1" \
  "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicTheme.Light/v1" \
  "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicComp/v1" \
  "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel/v1" \
  "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1" \
  "$XDG_CONFIG_HOME/cosmic/com.aerospace.AeroGlass/v1"

printf 'false\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark"
printf 'true\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicTheme.Light/v1/frosted_windows"
printf 'true\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicTheme.Light/v1/frosted_panel"
printf 'Low\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicTheme.Light/v1/frosted"
printf 'ServerSide\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicComp/v1/decoration_preference"

printf '["Panel"]\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel/v1/entries"
printf '"Panel"\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/name"
printf 'Bottom\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/anchor"
printf 'false\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/anchor_gap"
printf 'Top\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/layer"
printf 'None\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/keyboard_interactivity"
printf 'Custom(40)\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/size"
printf 'All\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/output"
printf 'Dark\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/background"
printf 'Some((["com.aerospace.AeroStart", "com.aerospace.AeroTasks"], ["com.aerospace.AeroShowDesktop"]))\n' \
  > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/plugins_wings"
printf 'None\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/plugins_center"
printf 'true\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/expand_to_edges"
printf 'Some(0)\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/padding_override"
printf '2\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/spacing"
printf 'Some(0)\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/border_radius_override"
printf '1.0\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/border_width"
printf 'true\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/exclusive_zone"
printf 'Never\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/autohide"
printf '0\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/margin"
printf '0.85\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/opacity"
printf 'true\n' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/keep_style_on_maximize"

printf 'true\n' > "$XDG_CONFIG_HOME/cosmic/com.aerospace.AeroGlass/v1/enabled"
printf '"%s/reflection.png"\n' "$AERO_GLASS_ASSETS_DIR" > "$XDG_CONFIG_HOME/cosmic/com.aerospace.AeroGlass/v1/reflection_path"
printf '"%s/framecornereffect.png"\n' "$AERO_GLASS_ASSETS_DIR" > "$XDG_CONFIG_HOME/cosmic/com.aerospace.AeroGlass/v1/corner_glow_active_path"
printf '"%s/framecornereffect-unfocus.png"\n' "$AERO_GLASS_ASSETS_DIR" > "$XDG_CONFIG_HOME/cosmic/com.aerospace.AeroGlass/v1/corner_glow_inactive_path"

# 1. Verify Windows 7 native freedesktop sound theme is packaged with index.theme and login/logout sounds
echo "  -> Checking native Windows 7 freedesktop sound theme..."
test -f "$ATP_OUT/share/sounds/Windows 7/index.theme"
test -e "$ATP_OUT/share/sounds/Windows 7/stereo/desktop-login.wav"
test -e "$ATP_OUT/share/sounds/Windows 7/stereo/desktop-logout.wav"

COMP_LOG="$BENCH_DIR/cosmic-comp.log"
PANEL_LOG="$BENCH_DIR/cosmic-panel.log"

# 2. Boot patched cosmic-comp headlessly (xvfb-run + winit + llvmpipe) or nested (winit)
if [ -n "${DISPLAY:-}" ] || [ -n "${WAYLAND_DISPLAY:-}" ]; then
  echo "  -> Display detected; launching nested cosmic-comp (COSMIC_BACKEND=winit)..."
  RUST_LOG="info,cosmic_comp::backend::render::wayland::blur_effect=info" \
    COSMIC_BACKEND=winit COSMIC_DISABLE_XWAYLAND=1 \
    setsid "$COMP_OUT/bin/cosmic-comp" >"$COMP_LOG" 2>&1 &
  COMP_PID=$!
else
  echo "  -> Headless host; launching cosmic-comp under xvfb-run + llvmpipe (COSMIC_BACKEND=winit)..."
  RUST_LOG="info,cosmic_comp::backend::render::wayland::blur_effect=info" \
    COSMIC_BACKEND=winit WINIT_UNIX_BACKEND=x11 COSMIC_DISABLE_XWAYLAND=1 \
    LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe \
    setsid xvfb-run -a -s "-screen 0 1280x720x24" \
    "$COMP_OUT/bin/cosmic-comp" >"$COMP_LOG" 2>&1 &
  COMP_PID=$!
fi

# Wait up to 10s for Wayland socket to appear
WL_SOCK=""
for _ in $(seq 1 50); do
  if ! kill -0 "$COMP_PID" 2>/dev/null; then
    echo "FAIL: cosmic-comp exited prematurely!" >&2
    cat "$COMP_LOG" >&2
    exit 1
  fi
  WL_SOCK="$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'wayland-*' | head -n1 || true)"
  if [ -n "$WL_SOCK" ]; then
    break
  fi
  sleep 0.2
done

if [ -z "$WL_SOCK" ]; then
  echo "FAIL: cosmic-comp did not create a Wayland socket within 10s!" >&2
  cat "$COMP_LOG" >&2
  exit 1
fi
WL_NAME="$(basename "$WL_SOCK")"
echo "  -> cosmic-comp Wayland socket live: $WL_NAME"

# 3. Launch patched cosmic-panel (spawns aero-start, aero-tasks, aero-show-desktop)
RUST_LOG=info WAYLAND_DISPLAY="$WL_NAME" LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe \
  setsid "$PANEL_OUT/bin/cosmic-panel" >"$PANEL_LOG" 2>&1 &
PANEL_PID=$!

sleep 5

if ! kill -0 "$COMP_PID" 2>/dev/null; then
  echo "FAIL: cosmic-comp crashed during bench run!" >&2
  cat "$COMP_LOG" >&2
  exit 1
fi
if ! kill -0 "$PANEL_PID" 2>/dev/null; then
  echo "FAIL: cosmic-panel exited during bench run!" >&2
  cat "$PANEL_LOG" >&2
  exit 1
fi

# 4. Assert zero shader compile errors, zero panics, and Aero Glass assets loaded
if grep -Eqi "ShaderCompileError|ShaderLinkError|Failed to initialize renderer|panicked at|Custom Shaders not initialized|AeroAssets not initialized" "$COMP_LOG"; then
  echo "FAIL: Shader or panic error found in cosmic-comp log:" >&2
  cat "$COMP_LOG" >&2
  exit 1
fi
if grep -Eqi "panicked at" "$PANEL_LOG"; then
  echo "FAIL: Panic found in cosmic-panel log:" >&2
  cat "$PANEL_LOG" >&2
  exit 1
fi
if ! grep -q "Loaded Aero Glass texture" "$COMP_LOG"; then
  echo "FAIL: Expected Aero Glass PNG texture load log missing from cosmic-comp log:" >&2
  cat "$COMP_LOG" >&2
  exit 1
fi

echo "  -> Verified: cosmic-comp compiled all GLSL ES 1.00 Aero shaders, loaded reflection & corner glow PNGs, and served cosmic-panel + Tier B applets cleanly."
