#!/usr/bin/env bash
set -euo pipefail
resolve_tool() { if command -v "$1" >/dev/null 2>&1; then command -v "$1"; elif [ -n "${2:-}" ] && [ -x "$2" ]; then echo "$2"; else echo ""; fi; }
need_tool() { local p; p="$(resolve_tool "$1" "${2:-}")"; [ -n "$p" ] || { echo "FAIL: required tool '$1' not found" >&2; exit 1; }; echo "$p"; }
seed_ron() { mkdir -p "$XDG_CONFIG_HOME/cosmic/$(dirname "$1")"; printf '%s\n' "$2" > "$XDG_CONFIG_HOME/cosmic/$1"; }

seed_aero_glass() {
  local a="$1" fl="${2:-false}" h="${3:-210.0}" s="${4:-54.0}" b="${5:-98.8}" i="${6:-107}" r="${7:-50}" o="${8:-false}"
  for kv in "enabled:true" "follow_cosmic_accent:$fl" "hue:$h" "saturation:$s" "brightness:$b" "intensity:$i" "reflection_intensity:$r" "translate_reflection:true" "enable_corner_glow:true" "opaque_maximized:$o" "enable_transparency:true" "basic_colorization:false" "noise:0.015" "reflection_path:\"$a/reflection.png\"" "corner_glow_active_path:\"$a/framecornereffect.png\"" "corner_glow_inactive_path:\"$a/framecornereffect-unfocus.png\""; do
    seed_ron "com.aerospace.AeroGlass/v1/${kv%%:*}" "${kv#*:}"
  done
}

seed_standard_cosmic() {
  local root="$1" wp="$2" ph="${3:-40}"
  mkdir -p "$XDG_CONFIG_HOME/cosmic"
  if [ -d "${AERO_GLASS_ASSETS_DIR:-}/cosmic-theme" ]; then
    for ns in com.system76.CosmicTheme.{Light,Dark}{,.Builder}; do
      [ -d "$AERO_GLASS_ASSETS_DIR/cosmic-theme/$ns/v2" ] || continue
      mkdir -p "$XDG_CONFIG_HOME/cosmic/$ns/v2"; cp -r "$AERO_GLASS_ASSETS_DIR/cosmic-theme/$ns/v2"/. "$XDG_CONFIG_HOME/cosmic/$ns/v2/"
    done
  else
    python3 "$root/assets/config/render-assets.py" --cosmic-theme-only --out "$XDG_CONFIG_HOME/cosmic"
  fi
  for kv in "com.system76.CosmicTheme.Mode/v1/auto_switch=false" "com.system76.CosmicTheme.Mode/v1/is_dark=false" "com.system76.CosmicComp/v1/decoration_preference=ServerSide" "com.system76.CosmicComp/v1/active_hint=false" "com.system76.CosmicTerm/v1/show_headerbar=false" 'com.system76.CosmicPanel/v1/entries=["Panel"]' 'com.system76.CosmicPanel.Panel/v1/name="Panel"' "com.system76.CosmicPanel.Panel/v1/anchor=Bottom" "com.system76.CosmicPanel.Panel/v1/anchor_gap=false" "com.system76.CosmicPanel.Panel/v1/layer=Top" "com.system76.CosmicPanel.Panel/v1/keyboard_interactivity=None" "com.system76.CosmicPanel.Panel/v1/size=Custom($ph)" "com.system76.CosmicPanel.Panel/v1/output=All" "com.system76.CosmicPanel.Panel/v1/background=Light" "com.system76.CosmicPanel.Panel/v1/expand_to_edges=true" "com.system76.CosmicPanel.Panel/v1/padding_override=Some(0)" "com.system76.CosmicPanel.Panel/v1/spacing=2" "com.system76.CosmicPanel.Panel/v1/padding_overlap=0.0" "com.system76.CosmicPanel.Panel/v1/border_radius_override=Some(0)" "com.system76.CosmicPanel.Panel/v1/border_width=1.0" "com.system76.CosmicPanel.Panel/v1/exclusive_zone=true" "com.system76.CosmicPanel.Panel/v1/autohide=Never" "com.system76.CosmicPanel.Panel/v1/margin=0" "com.system76.CosmicPanel.Panel/v1/opacity=0.85" "com.system76.CosmicPanel.Panel/v1/keep_style_on_maximize=true" "com.system76.CosmicPanel.Panel/v1/plugins_center=None"; do
    seed_ron "${kv%%=*}" "${kv#*=}"
  done
  seed_ron com.system76.CosmicPanel.Panel/v1/plugins_wings 'Some((["com.aerospace.AeroStart", "com.aerospace.AeroTasks"], ["com.system76.CosmicAppletStatusArea", "com.system76.CosmicAppletNetwork", "com.system76.CosmicAppletAudio", "com.aerospace.AeroClock", "com.aerospace.AeroShowDesktop"]))'
  if [ -n "$wp" ] && [ -f "$wp" ]; then
    seed_ron com.system76.CosmicBackground/v1/same-on-all true
    seed_ron com.system76.CosmicBackground/v1/all "(output: \"all\", source: Path(\"$wp\"), filter_by_theme: false, rotation_frequency: 300, filter_method: Lanczos, scaling_mode: Zoom, sampling_method: Alphanumeric)"
  fi
}

nested_start() {
  local comp="$2" panel="$3" w="${4:-1280}" h="${5:-800}" logs="$6" xvfb xdo n=85 sock="" sid
  xvfb="$(need_tool Xvfb /nix/store/0fanv1m1bqi4vcqgnn73sbm1ffsrkagx-xvfb-21.1.25/bin/Xvfb)"
  xdo="$(need_tool xdotool /nix/store/1bqs4wgpcxr0xm632w3j2bv9xflsf7gq-xdotool-3.20211022.1/bin/xdotool)"
  while [ -e "/tmp/.X${n}-lock" ]; do n=$((n + 1)); done; export DISPLAY=":$n"
  "$xvfb" "$DISPLAY" -screen 0 "${w}x${h}x24" -ac +extension GLX >"$logs/xvfb.log" 2>&1 & NESTED_PIDS+=("$!"); sleep 0.6
  COSMIC_BACKEND=winit WINIT_UNIX_BACKEND=x11 COSMIC_DISABLE_XWAYLAND=1 "$comp" >"$logs/comp.log" 2>&1 & NESTED_PIDS+=("$!")
  for _ in $(seq 1 50); do sock="$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name "wayland-*" | head -n1 || true)"; [ -n "$sock" ] && break; sleep 0.2; done
  [ -z "$sock" ] && { echo "FAIL: cosmic-comp did not expose Wayland socket" >&2; cat "$logs/comp.log" >&2; exit 1; }
  export WAYLAND_DISPLAY="$(basename "$sock")"; sleep 1.0
  sid="$("$xdo" search --name "Smithay" 2>/dev/null | head -n1 || true)"
  if [ -n "$sid" ]; then "$xdo" windowmove --sync "$sid" 0 0 windowsize --sync "$sid" "$w" "$h" windowfocus "$sid" 2>/dev/null || true; sleep 0.4; fi
  if command -v cosmic-bg >/dev/null 2>&1; then cosmic-bg >"$logs/bg.log" 2>&1 & NESTED_PIDS+=("$!"); fi
  "$panel" >"$logs/panel.log" 2>&1 & NESTED_PIDS+=("$!"); sleep 2.2
}

nested_cleanup() {
  for p in "${NESTED_PIDS[@]:-}"; do [ -n "$p" ] && kill -TERM "$p" 2>/dev/null || true; done; sleep 0.3
  for p in "${NESTED_PIDS[@]:-}"; do [ -n "$p" ] && kill -KILL "$p" 2>/dev/null || true; done
}
