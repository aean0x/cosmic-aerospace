#!/usr/bin/env bash
set -euo pipefail
WORK_DIR="$(mktemp -d /tmp/aero-film.XXXXXX)"
PIDS=()
cleanup() {
  for p in "${PIDS[@]:-}"; do [ -n "$p" ] && kill -TERM -- "-$p" "$p" 2>/dev/null || true; done
  sleep 0.5
  for p in "${PIDS[@]:-}"; do [ -n "$p" ] && kill -KILL -- "-$p" "$p" 2>/dev/null || true; done
  rm -rf "$WORK_DIR" 2>/dev/null || true
}
trap cleanup EXIT
XVFB_BIN="$(command -v Xvfb 2>/dev/null || echo /nix/store/0fanv1m1bqi4vcqgnn73sbm1ffsrkagx-xvfb-21.1.25/bin/Xvfb)"
XDOTOOL_BIN="$(command -v xdotool 2>/dev/null || echo /nix/store/1bqs4wgpcxr0xm632w3j2bv9xflsf7gq-xdotool-3.20211022.1/bin/xdotool)"
PY_BIN="$(command -v python3 2>/dev/null || echo /nix/store/00v67xwgh35snys0c3gxln87a85c1ff8-python3-3.14.8-env/bin/python3)"
WIDTH=1920; HEIGHT=1080
export WORK_DIR XDG_RUNTIME_DIR="$WORK_DIR/runtime" XDG_CONFIG_HOME="$WORK_DIR/config" \
  AERO_GLASS_ASSETS_DIR=/run/current-system/sw/share/aerospace XDG_CURRENT_DESKTOP=COSMIC XCURSOR_THEME=Win7OS-cursors \
  XDG_DATA_DIRS=/etc/profiles/per-user/aean/share:/run/current-system/sw/share:/usr/local/share:/usr/share \
  PATH="/run/current-system/sw/bin:/etc/profiles/per-user/aean/bin:$PATH"
unset DBUS_SESSION_BUS_ADDRESS
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME"; chmod 700 "$XDG_RUNTIME_DIR"
cp -r "$HOME/.config/cosmic" "$XDG_CONFIG_HOME/cosmic"
printf "Custom(40)\n" > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/size"
printf "true\n" > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicPanel.Panel/v1/expand_to_edges"

boot_demo_desktop() {
  local wait_s="${1:-3.5}" n=96
  while [ -e "/tmp/.X${n}-lock" ]; do n=$((n + 1)); done
  export DISPLAY=":$n"
  setsid "$XVFB_BIN" "$DISPLAY" -screen 0 "${WIDTH}x${HEIGHT}x24" -ac +extension GLX >"$WORK_DIR/xvfb.log" 2>&1 & PIDS+=("$!"); sleep 0.6
  COSMIC_BACKEND=winit WINIT_UNIX_BACKEND=x11 COSMIC_DISABLE_XWAYLAND=1 setsid /run/current-system/sw/bin/cosmic-comp >"$WORK_DIR/comp.log" 2>&1 & PIDS+=("$!")
  for _ in $(seq 1 50); do WL_SOCK="$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name "wayland-*" | head -n1 || true)"; [ -n "$WL_SOCK" ] && break; sleep 0.2; done
  export WAYLAND_DISPLAY="$(basename "$WL_SOCK")"; sleep 1.2
  SID="$("$XDOTOOL_BIN" search --name "Smithay" 2>/dev/null | head -n1 || true)"
  [ -n "$SID" ] && "$XDOTOOL_BIN" windowmove --sync "$SID" 0 0 windowsize --sync "$SID" "$WIDTH" "$HEIGHT" windowfocus "$SID" 2>/dev/null || true
  sleep 0.5
  setsid /run/current-system/sw/bin/cosmic-bg >"$WORK_DIR/bg.log" 2>&1 & PIDS+=("$!")
  setsid /run/current-system/sw/bin/cosmic-panel >"$WORK_DIR/panel.log" 2>&1 & PIDS+=("$!")
  sleep "$wait_s"
}
