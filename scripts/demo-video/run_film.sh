#!/usr/bin/env bash
set -euo pipefail
WORK_DIR="$(mktemp -d /tmp/aero-film.XXXXXX)"
OUT_DIR="/tmp/aero-film-out"
rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR"
PIDS=()
cleanup() {
  for pid in "${PIDS[@]:-}"; do [ -n "$pid" ] && kill -TERM -- "-$pid" "$pid" 2>/dev/null || true; done
  sleep 0.5
  for pid in "${PIDS[@]:-}"; do [ -n "$pid" ] && kill -KILL -- "-$pid" "$pid" 2>/dev/null || true; done
  rm -rf "$WORK_DIR" 2>/dev/null || true
}
trap cleanup EXIT

XVFB_BIN=/nix/store/0fanv1m1bqi4vcqgnn73sbm1ffsrkagx-xvfb-21.1.25/bin/Xvfb
XDOTOOL_BIN=/nix/store/1bqs4wgpcxr0xm632w3j2bv9xflsf7gq-xdotool-3.20211022.1/bin/xdotool
PY_BIN=/nix/store/00v67xwgh35snys0c3gxln87a85c1ff8-python3-3.14.8-env/bin/python3

WIDTH=1920
HEIGHT=1080
export WORK_DIR
export XDG_RUNTIME_DIR="$WORK_DIR/runtime"
export XDG_CONFIG_HOME="$WORK_DIR/config"
export AERO_GLASS_ASSETS_DIR=/run/current-system/sw/share/aerospace
export XDG_CURRENT_DESKTOP=COSMIC
export XCURSOR_THEME=Win7OS-cursors
export XDG_DATA_DIRS=/etc/profiles/per-user/aean/share:/run/current-system/sw/share:/usr/local/share:/usr/share
export PATH=/run/current-system/sw/bin:/etc/profiles/per-user/aean/bin:$PATH
unset DBUS_SESSION_BUS_ADDRESS
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME"
chmod 700 "$XDG_RUNTIME_DIR"
cp -r "$HOME/.config/cosmic" "$XDG_CONFIG_HOME/cosmic"
cp -r "$HOME/.config/gtk-3.0" "$XDG_CONFIG_HOME/gtk-3.0" 2>/dev/null || true
cp -r "$HOME/.config/gtk-4.0" "$XDG_CONFIG_HOME/gtk-4.0" 2>/dev/null || true
[ -d "$HOME/.config/dconf" ] && cp -r "$HOME/.config/dconf" "$XDG_CONFIG_HOME/dconf" || true

# Enforce full-width 40px taskbar and AlwaysCombine
printf "Custom(40)\n" > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/size"
printf "true\n" > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/expand_to_edges"
mkdir -p "$XDG_CONFIG_HOME/cosmic/com.aerospace.AeroTasks/v1"
printf "AlwaysCombine\n" > "$XDG_CONFIG_HOME/cosmic/com.aerospace.AeroTasks/v1/combine_mode"

XVFB_NUM=96
while [ -e "/tmp/.X${XVFB_NUM}-lock" ]; do XVFB_NUM=$((XVFB_NUM + 1)); done
export DISPLAY=":${XVFB_NUM}"
setsid "$XVFB_BIN" "$DISPLAY" -screen 0 "${WIDTH}x${HEIGHT}x24" -ac +extension GLX >"$WORK_DIR/xvfb.log" 2>&1 &
PIDS+=("$!")
sleep 0.6

COSMIC_BACKEND=winit WINIT_UNIX_BACKEND=x11 COSMIC_DISABLE_XWAYLAND=1 setsid /run/current-system/sw/bin/cosmic-comp >"$WORK_DIR/comp.log" 2>&1 &
PIDS+=("$!")
for _ in $(seq 1 50); do WL_SOCK="$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name "wayland-*" | head -n1 || true)"; [ -n "$WL_SOCK" ] && break; sleep 0.2; done
export WAYLAND_DISPLAY="$(basename "$WL_SOCK")"
sleep 1.2
SMITHAY_ID="$("$XDOTOOL_BIN" search --name "Smithay" 2>/dev/null | head -n1 || true)"
[ -n "$SMITHAY_ID" ] && "$XDOTOOL_BIN" windowmove --sync "$SMITHAY_ID" 0 0 windowsize --sync "$SMITHAY_ID" "$WIDTH" "$HEIGHT" windowfocus "$SMITHAY_ID" 2>/dev/null || true
sleep 0.5

setsid /run/current-system/sw/bin/cosmic-bg >"$WORK_DIR/bg.log" 2>&1 & PIDS+=("$!")
setsid /run/current-system/sw/bin/cosmic-panel >"$WORK_DIR/panel.log" 2>&1 & PIDS+=("$!")
sleep 3.5

"$PY_BIN" /tmp/film_demo.py "$OUT_DIR"
ls -lh "$OUT_DIR"