#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${1:-$ROOT_DIR/stage2-captures/1to1-latest}"
if [ -z "${COMP_BIN:-}" ]; then
  if [ -x "$ROOT_DIR/result-comp/bin/cosmic-comp" ]; then
    COMP_BIN="$ROOT_DIR/result-comp/bin/cosmic-comp"
  else
    COMP_BIN="$(which cosmic-comp)"
  fi
fi
if [ -z "${PANEL_BIN:-}" ]; then
  if [ -x "$ROOT_DIR/result-panel/bin/cosmic-panel" ]; then
    PANEL_BIN="$ROOT_DIR/result-panel/bin/cosmic-panel"
  else
    PANEL_BIN="$(which cosmic-panel)"
  fi
fi
if [ -z "${APPLETS_BIN_DIR:-}" ] && [ -d "$ROOT_DIR/result-applets/bin" ]; then
  APPLETS_BIN_DIR="$ROOT_DIR/result-applets/bin"
fi
APPLETS_BIN_DIR="${APPLETS_BIN_DIR:-}"
XVFB=/nix/store/0fanv1m1bqi4vcqgnn73sbm1ffsrkagx-xvfb-21.1.25/bin/Xvfb
GRIM=/nix/store/ycj3xn77fqn0c9y0dm6by729asvxav1k-grim-1.5.0/bin/grim
FOOT=/nix/store/hnimfh8g262dmilnlybnm9wdb46lqp44-foot-1.27.0/bin/foot
PY=/nix/store/kxqvnmkkwyjwi6v7w7bs1kkd4bxc9iiq-python3-3.14.10-env/bin/python3
XDOTOOL=/nix/store/1bqs4wgpcxr0xm632w3j2bv9xflsf7gq-xdotool-3.20211022.1/bin/xdotool
WALLPAPER=/nix/store/lx9dkl0ymr8h25zsyhv7zg5z7z5qbs1f-aerospace-glass-assets-1.0.0/share/aerospace/win7-wallpaper.jpg

WORK="$(mktemp -d /tmp/cosmic-1to1.XXXXXX)"
mkdir -p "$WORK/runtime" "$WORK/config/cosmic" "$OUT_DIR/cmp"
chmod 700 "$WORK/runtime"
cleanup() { kill ${CT_PID:-} ${F1:-} ${F2:-} ${PANEL_PID:-} ${BG_PID:-} ${CC_PID:-} ${XVFB_PID:-} 2>/dev/null || true; rm -rf "$WORK" 2>/dev/null || true; }
trap cleanup EXIT

cp -rL "$HOME/.config/cosmic/"* "$WORK/config/cosmic/" 2>/dev/null || true
chmod -R u+w "$WORK/config/cosmic" 2>/dev/null || true
# cosmic-term reads the v1 dark theme palette; replace the host's brown-tinted
# v1 background with the neutral #1b1b1b system dark background.
SYS_DARK_BG=/run/current-system/sw/share/cosmic/com.system76.CosmicTheme.Dark/v1/background
if [ -f "$SYS_DARK_BG" ]; then
  mkdir -p "$WORK/config/cosmic/com.system76.CosmicTheme.Dark/v1"
  cp "$SYS_DARK_BG" "$WORK/config/cosmic/com.system76.CosmicTheme.Dark/v1/background"
fi
mkdir -p "$WORK/config/cosmic/com.system76.CosmicTerm/v1"
printf "false\n" > "$WORK/config/cosmic/com.system76.CosmicTerm/v1/show_headerbar"
printf "Dark\n" > "$WORK/config/cosmic/com.system76.CosmicTerm/v1/app_theme"
printf "100\n" > "$WORK/config/cosmic/com.system76.CosmicTerm/v1/opacity"

if [ -n "$APPLETS_BIN_DIR" ]; then
  export PATH="$APPLETS_BIN_DIR:$PATH"
  APPLETS_SHARE="$(cd "$APPLETS_BIN_DIR/.." && pwd)/share"
  if [ -d "$APPLETS_SHARE" ]; then
    export XDG_DATA_DIRS="$APPLETS_SHARE${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
  else
    export XDG_DATA_DIRS
  fi
fi

ATP_SHARE="${ATP_ASSETS_DIR:-$ROOT_DIR/result-atp-assets/share}"
if [ -d "$ATP_SHARE" ]; then
  export XDG_DATA_DIRS="$ATP_SHARE${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
else
  export XDG_DATA_DIRS
fi

AERO_ASSETS="${AERO_GLASS_ASSETS_DIR:-$ROOT_DIR/result-aero-glass-assets/share/aerospace}"
if [ -d "$AERO_ASSETS" ]; then
  export AERO_GLASS_ASSETS_DIR="$AERO_ASSETS"
fi

# Isolated Superbar configuration: always use the Round 1 AeroClock and light
# frosted Win7 glass, even if the host config still names system applets.
PANEL_CFG="$WORK/config/cosmic/com.system76.CosmicPanel.Panel/v1"
mkdir -p "$PANEL_CFG"
printf 'Dark\n' > "$PANEL_CFG/background"
mkdir -p "$WORK/config/cosmic/com.system76.CosmicTheme.Dark/v1"
printf '"Windows 7 Aero"\n' > "$WORK/config/cosmic/com.system76.CosmicTheme.Dark/v1/icon_theme"
printf 'Some((["com.aerospace.AeroStart", "com.aerospace.AeroTasks"], ["com.system76.CosmicAppletStatusArea", "com.system76.CosmicAppletNetwork", "com.system76.CosmicAppletAudio", "com.aerospace.AeroClock", "com.aerospace.AeroShowDesktop"]))\n' \
  > "$PANEL_CFG/plugins_wings"
printf 'Some(0)\n' > "$PANEL_CFG/padding_override"
printf '0\n' > "$PANEL_CFG/padding"
printf '0\n' > "$PANEL_CFG/spacing"
printf '1.0\n' > "$PANEL_CFG/padding_overlap"
printf 'Some(0)\n' > "$PANEL_CFG/border_radius_override"
printf '1.0\n' > "$PANEL_CFG/border_width"
printf '0\n' > "$PANEL_CFG/margin"
printf 'true\n' > "$PANEL_CFG/expand_to_edges"
printf 'Custom(40)\n' > "$PANEL_CFG/size"
printf 'Never\n' > "$PANEL_CFG/autohide"
printf '0.85\n' > "$PANEL_CFG/opacity"
printf 'Some((None, Some(XS)))\n' > "$PANEL_CFG/size_wings"
printf 'false\n' > "$WORK/config/cosmic/com.system76.CosmicComp/v1/active_hint"
mkdir -p "$WORK/config/cosmic/com.system76.CosmicTheme.Light/v2" "$WORK/config/cosmic/com.system76.CosmicTheme.Dark/v1" "$WORK/config/cosmic/com.system76.CosmicTheme.Dark/v2"
printf '0\n' > "$WORK/config/cosmic/com.system76.CosmicTheme.Light/v1/active_hint"
printf '0\n' > "$WORK/config/cosmic/com.system76.CosmicTheme.Light/v2/active_hint"
printf 'true\n' > "$WORK/config/cosmic/com.system76.CosmicTheme.Light/v2/frosted_windows"
printf 'false\n' > "$WORK/config/cosmic/com.system76.CosmicTheme.Dark/v1/frosted_windows"
printf 'false\n' > "$WORK/config/cosmic/com.system76.CosmicTheme.Dark/v2/frosted_windows"
printf 'ServerSide\n' > "$WORK/config/cosmic/com.system76.CosmicComp/v1/decoration_preference"

# Round 2 glass colorization and asset paths.
GLASS_CFG="$WORK/config/cosmic/com.aerospace.AeroGlass/v1"
mkdir -p "$GLASS_CFG"
printf 'true\n' > "$GLASS_CFG/enabled"
printf '204.0\n' > "$GLASS_CFG/hue"
printf '32.0\n' > "$GLASS_CFG/saturation"
printf '88.0\n' > "$GLASS_CFG/brightness"
printf '48\n' > "$GLASS_CFG/intensity"
printf '80\n' > "$GLASS_CFG/reflection_intensity"
if [ -n "${AERO_GLASS_ASSETS_DIR:-}" ] && [ -d "$AERO_GLASS_ASSETS_DIR" ]; then
  printf '"%s"\n' "$AERO_GLASS_ASSETS_DIR/reflection.png" > "$GLASS_CFG/reflection_path"
  printf '"%s"\n' "$AERO_GLASS_ASSETS_DIR/framecornereffect.png" > "$GLASS_CFG/corner_glow_active_path"
  printf '"%s"\n' "$AERO_GLASS_ASSETS_DIR/framecornereffect-unfocus.png" > "$GLASS_CFG/corner_glow_inactive_path"
fi

# Authentic Win7 wallpaper for the capture session. cosmic-bg 1.12 reads
# theme-scoped namespaces (CosmicBackground.Light / .Dark).
if [ -n "${AERO_GLASS_ASSETS_DIR:-}" ] && [ -f "$AERO_GLASS_ASSETS_DIR/win7-wallpaper.jpg" ]; then
  for bg_ns in com.system76.CosmicBackground.Light com.system76.CosmicBackground.Dark; do
    BG_CFG="$WORK/config/cosmic/$bg_ns/v1"
    mkdir -p "$BG_CFG"
    cat > "$BG_CFG/all" <<EOF
(
    output: "all",
    source: Path("$AERO_GLASS_ASSETS_DIR/win7-wallpaper.jpg"),
    filter_by_theme: false,
    rotation_frequency: 300,
    filter_method: Lanczos,
    scaling_mode: Zoom,
    sampling_method: Alphanumeric,
)
EOF
    printf 'true\n' > "$BG_CFG/same-on-all"
  done
fi

"$XVFB" :96 -screen 0 1600x1000x24 -ac +extension GLX +render -noreset >/dev/null 2>&1 &
XVFB_PID=$!; sleep 1

export XDG_RUNTIME_DIR="$WORK/runtime"
export XDG_CONFIG_HOME="$WORK/config"
export DISPLAY=:96
unset WAYLAND_DISPLAY || true
# Do not inherit the host session D-Bus: StatusArea would otherwise show host
# tray items (e.g. a sync icon) in the clean Aero 1:1 capture.
unset DBUS_SESSION_BUS_ADDRESS || true
export WINIT_UNIX_BACKEND=x11
export COSMIC_COMP_WINIT_WIDTH=1600
export COSMIC_COMP_WINIT_HEIGHT=1000

"$COMP_BIN" > "$OUT_DIR/cc.log" 2>&1 &
CC_PID=$!
for i in $(seq 1 40); do
  WL=$(ls "$XDG_RUNTIME_DIR" 2>/dev/null | grep "^wayland-" | grep -v lock | head -n1 || true)
  [ -n "$WL" ] && break; sleep 0.25
done
export WAYLAND_DISPLAY="$WL"
sleep 1

cosmic-bg > "$OUT_DIR/bg.log" 2>&1 & BG_PID=$!
"$PANEL_BIN" > "$OUT_DIR/panel.log" 2>&1 & PANEL_PID=$!
sleep 4

"$FOOT" --title "Terminal (Inactive)" -W 78x24 >/dev/null 2>&1 & F1=$!; sleep 1.5
"$FOOT" --title "Terminal (Active)" -W 78x24 >/dev/null 2>&1 & F2=$!; sleep 2
# Focus the front (active) foot window before capture.
"$XDOTOOL" mousemove 650 250 click 1 >/dev/null 2>&1 || true; sleep 0.7
"$GRIM" "$OUT_DIR/cosmic-floating.png"
kill $F1 $F2 2>/dev/null || true; sleep 1

cosmic-term >/dev/null 2>&1 & CT_PID=$!
sleep 2.5
# Resize cosmic-term from default 1024x768 to ~840x500 by dragging the
# bottom-right resize edge, then center it by dragging the titlebar.
"$XDOTOOL" mousemove 1156 756 mousedown 1 sleep 0.15 mousemove 960 505 sleep 0.25 mouseup 1 >/dev/null 2>&1 || true
sleep 1
"$XDOTOOL" mousemove 800 18 mousedown 1 sleep 0.3 mousemove 806 26 sleep 0.8 mousemove 899 133 sleep 0.4 mouseup 1 >/dev/null 2>&1 || true
sleep 1
# Focus the terminal client area so its SSD frame renders active.
"$XDOTOOL" mousemove 640 360 click 1 >/dev/null 2>&1 || true
sleep 1
"$GRIM" "$OUT_DIR/cosmic-terminal.png"
kill $CT_PID 2>/dev/null || true

"$PY" "$ROOT_DIR/scripts/stage2-visual-loop/compare-1to1.py" "$ROOT_DIR/reference/atp-1to1" "$OUT_DIR" "$OUT_DIR/cmp"
echo "[1to1] Done -> $OUT_DIR/cmp"
