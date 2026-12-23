#!/usr/bin/env bash
# COSMIC Aerospace — Isolated Xvfb (1280x800) + Nested cosmic-comp Polish Validation Harness
# Zero live-desktop impact: boots a private Xvfb + nested cosmic-comp + cosmic-panel in a temp
# XDG_RUNTIME_DIR / XDG_CONFIG_HOME, verifies idle CPU%, blur soak, aero-start & aero-tasks
# hover/leave, SSD caption button (-, [], X) hover/press/leave, theme mode config invariants,
# and captures multi-app screenshots + structured JSON pass/fail summary.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${1:-$ROOT_DIR/stage2-captures/validate-polish-$(date +%Y%m%d-%H%M%S)}"
SOAK_SECS="${SOAK_SECS:-15}"
IDLE_CPU_LIMIT="${IDLE_CPU_LIMIT:-2.5}"
WIDTH=1280
HEIGHT=800

mkdir -p "$OUT_DIR/shots" "$OUT_DIR/logs"

WORK_DIR="$(mktemp -d /tmp/aerospace-validate.XXXXXX)"
PIDS=()

cleanup() {
  for pid in "${PIDS[@]:-}"; do
    if [ -n "$pid" ]; then
      kill -TERM -- "-$pid" "$pid" 2>/dev/null || true
    fi
  done
  sleep 0.3
  for pid in "${PIDS[@]:-}"; do
    if [ -n "$pid" ]; then
      kill -KILL -- "-$pid" "$pid" 2>/dev/null || true
    fi
  done
  rm -rf "$WORK_DIR" 2>/dev/null || true
}
trap cleanup EXIT

# Resolve tools on PATH first, falling back to /nix/store/*/bin/<name>.
resolve_tool() {
  local name="$1"
  local found=""
  if found="$(command -v "$name" 2>/dev/null)" && [ -n "$found" ]; then
    printf '%s\n' "$found"
    return 0
  fi
  shopt -s nullglob
  local candidates=(/nix/store/*"/bin/$name")
  shopt -u nullglob
  local c
  for c in "${candidates[@]}"; do
    if [ -x "$c" ]; then
      printf '%s\n' "$c"
      return 0
    fi
  done
  return 1
}

need_tool() {
  local name="$1"
  local resolved=""
  if ! resolved="$(resolve_tool "$name")"; then
    echo "ERROR: required tool '$name' not found on PATH or /nix/store/*/bin/" >&2
    exit 2
  fi
  printf '%s\n' "$resolved"
}

# Resolve binaries: prefer prebuilt system/PATH binaries when USE_SYSTEM_BINS=1, else nix build.
if [ "${USE_SYSTEM_BINS:-0}" = "1" ]; then
  COMP_BIN="$(need_tool cosmic-comp)"
  PANEL_BIN="$(need_tool cosmic-panel)"
  APPLETS_DIR="$(dirname "$(need_tool aero-start)")"
  ASSETS_DIR="${AERO_GLASS_ASSETS_DIR:-/run/current-system/sw/share/aerospace}"
  ATP_SHARE="/run/current-system/sw/share"
else
  COMP_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#cosmic-comp")"
  PANEL_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#cosmic-panel")"
  APPLETS_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#aero-applets")"
  ASSETS_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#aero-glass-assets")"
  ATP_OUT="$(nix build --no-link --print-out-paths "$ROOT_DIR#atp-assets")"
  COMP_BIN="$COMP_OUT/bin/cosmic-comp"
  PANEL_BIN="$PANEL_OUT/bin/cosmic-panel"
  APPLETS_DIR="$APPLETS_OUT/bin"
  ASSETS_DIR="$ASSETS_OUT/share/aerospace"
  ATP_SHARE="$ATP_OUT/share"
fi

XVFB_BIN="$(need_tool Xvfb)"
XDOTOOL_BIN="$(need_tool xdotool)"
PYTHON_BIN="$(need_tool python3)"
GRIM_BIN="$(resolve_tool grim || true)"
IMPORT_BIN="$(resolve_tool import || true)"
XWD_BIN="$(resolve_tool xwd || true)"

export XDG_RUNTIME_DIR="$WORK_DIR/runtime"
export XDG_CONFIG_HOME="$WORK_DIR/config"
export XDG_DATA_DIRS="${APPLETS_DIR%/bin}/share:${ASSETS_DIR%/aerospace}:$ATP_SHARE:${XDG_DATA_DIRS:-/run/current-system/sw/share:/usr/share}"
export AERO_GLASS_ASSETS_DIR="$ASSETS_DIR"
export PATH="$APPLETS_DIR:$(dirname "$PANEL_BIN"):$(dirname "$COMP_BIN"):$PATH"
mkdir -p "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME/cosmic"
chmod 700 "$XDG_RUNTIME_DIR"

# Seed canonical v2 theme, mode, panel, and AeroGlass configs directly from repo assets.
CFG="$XDG_CONFIG_HOME/cosmic"
for ns in \
  com.system76.CosmicTheme.Light \
  com.system76.CosmicTheme.Light.Builder \
  com.system76.CosmicTheme.Dark \
  com.system76.CosmicTheme.Dark.Builder
do
  mkdir -p "$CFG/$ns/v2"
  cp -r "$ROOT_DIR/assets/config/cosmic-theme/$ns/v2"/. "$CFG/$ns/v2/"
done

mkdir -p \
  "$CFG/com.system76.CosmicTheme.Mode/v1" \
  "$CFG/com.system76.CosmicTk/v1" \
  "$CFG/com.system76.CosmicComp/v1" \
  "$CFG/com.system76.CosmicTerm/v1" \
  "$CFG/com.system76.CosmicBackground.Light/v1" \
  "$CFG/com.system76.CosmicBackground.Dark/v1" \
  "$CFG/com.system76.CosmicPanel/v1" \
  "$CFG/com.system76.CosmicPanel.Panel/v1" \
  "$CFG/com.aerospace.AeroGlass/v1"
printf 'false\n' > "$CFG/com.system76.CosmicTheme.Mode/v1/auto_switch"
printf 'false\n' > "$CFG/com.system76.CosmicTheme.Mode/v1/is_dark"
printf 'true\n' > "$CFG/com.system76.CosmicTk/v1/apply_theme_global"
printf 'false\n' > "$CFG/com.system76.CosmicTk/v1/show_minimize"
printf 'false\n' > "$CFG/com.system76.CosmicTk/v1/show_maximize"
printf 'ServerSide\n' > "$CFG/com.system76.CosmicComp/v1/decoration_preference"
printf 'false\n' > "$CFG/com.system76.CosmicComp/v1/active_hint"
printf 'false\n' > "$CFG/com.system76.CosmicTerm/v1/show_headerbar"
printf 'Dark\n' > "$CFG/com.system76.CosmicTerm/v1/app_theme"
printf '100\n' > "$CFG/com.system76.CosmicTerm/v1/opacity"

if [ -f "$ASSETS_DIR/win7-wallpaper.jpg" ]; then
  BG_SOURCE="Path(\"$ASSETS_DIR/win7-wallpaper.jpg\")"
else
  BG_SOURCE="Color(Single((0.10, 0.34, 0.58)))"
fi
for bg_ns in com.system76.CosmicBackground.Light com.system76.CosmicBackground.Dark; do
  cat > "$CFG/$bg_ns/v1/all" <<EOF
(
    output: "all",
    source: $BG_SOURCE,
    filter_by_theme: false,
    rotation_frequency: 300,
    filter_method: Lanczos,
    scaling_mode: Zoom,
    sampling_method: Alphanumeric,
)
EOF
  printf 'true\n' > "$CFG/$bg_ns/v1/same-on-all"
done

printf '["Panel"]\n' > "$CFG/com.system76.CosmicPanel/v1/entries"
printf '"Panel"\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/name"
printf 'Bottom\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/anchor"
printf 'false\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/anchor_gap"
printf 'Top\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/layer"
printf 'None\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/keyboard_interactivity"
printf 'Custom(40)\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/size"
printf 'All\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/output"
printf 'Dark\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/background"
printf 'Some((["com.aerospace.AeroStart", "com.aerospace.AeroTasks"], ["com.system76.CosmicAppletNetwork", "com.system76.CosmicAppletAudio", "com.aerospace.AeroClock", "com.aerospace.AeroShowDesktop"]))\n' \
  > "$CFG/com.system76.CosmicPanel.Panel/v1/plugins_wings"
printf 'Some((None, Some(XS)))\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/size_wings"
printf 'None\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/plugins_center"
printf 'true\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/expand_to_edges"
printf 'Some(0)\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/padding_override"
printf '2\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/spacing"
printf '0.0\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/padding_overlap"
printf 'Some(0)\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/border_radius_override"
printf '1.0\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/border_width"
printf 'true\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/exclusive_zone"
printf 'Never\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/autohide"
printf '0\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/margin"
printf '0.85\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/opacity"
printf 'true\n' > "$CFG/com.system76.CosmicPanel.Panel/v1/keep_style_on_maximize"

printf 'true\n' > "$CFG/com.aerospace.AeroGlass/v1/enabled"
printf '204.0\n' > "$CFG/com.aerospace.AeroGlass/v1/hue"
printf '32.0\n' > "$CFG/com.aerospace.AeroGlass/v1/saturation"
printf '88.0\n' > "$CFG/com.aerospace.AeroGlass/v1/brightness"
printf '48\n' > "$CFG/com.aerospace.AeroGlass/v1/intensity"
printf '80\n' > "$CFG/com.aerospace.AeroGlass/v1/reflection_intensity"
printf 'true\n' > "$CFG/com.aerospace.AeroGlass/v1/translate_reflection"
printf 'true\n' > "$CFG/com.aerospace.AeroGlass/v1/enable_corner_glow"
printf 'false\n' > "$CFG/com.aerospace.AeroGlass/v1/opaque_maximized"
printf '"%s/reflection.png"\n' "$ASSETS_DIR" > "$CFG/com.aerospace.AeroGlass/v1/reflection_path"
printf '"%s/framecornereffect.png"\n' "$ASSETS_DIR" > "$CFG/com.aerospace.AeroGlass/v1/corner_glow_active_path"
printf '"%s/framecornereffect-unfocus.png"\n' "$ASSETS_DIR" > "$CFG/com.aerospace.AeroGlass/v1/corner_glow_inactive_path"

# Pick an unused Xvfb display number
XVFB_NUM=89
while [ -e "/tmp/.X${XVFB_NUM}-lock" ]; do
  XVFB_NUM=$((XVFB_NUM + 1))
done
export DISPLAY=":${XVFB_NUM}"

setsid "$XVFB_BIN" "$DISPLAY" -screen 0 "${WIDTH}x${HEIGHT}x24" -ac +extension GLX >"$OUT_DIR/logs/xvfb.log" 2>&1 &
XVFB_PID=$!
PIDS+=("$XVFB_PID")
sleep 0.6

# Launch nested cosmic-comp inside private Xvfb
RUST_LOG="info,cosmic_comp::backend::render::wayland::blur_effect=info" \
  COSMIC_BACKEND=winit WINIT_UNIX_BACKEND=x11 COSMIC_DISABLE_XWAYLAND=1 \
  setsid "$COMP_BIN" >"$OUT_DIR/logs/cosmic-comp.log" 2>&1 &
COMP_PID=$!
PIDS+=("$COMP_PID")

WL_SOCK=""
for _ in $(seq 1 60); do
  if ! kill -0 "$COMP_PID" 2>/dev/null; then
    echo "FAIL: cosmic-comp exited early" >&2
    cat "$OUT_DIR/logs/cosmic-comp.log" >&2
    exit 1
  fi
  WL_SOCK="$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -type s -name 'wayland-*' | head -n1 || true)"
  [ -n "$WL_SOCK" ] && break
  sleep 0.2
done
[ -n "$WL_SOCK" ] || { echo "FAIL: Wayland socket missing" >&2; exit 1; }
export WAYLAND_DISPLAY="$(basename "$WL_SOCK")"

# Ensure cosmic-comp's winit X11 window covers the full 1280x800 Xvfb screen
sleep 1.0
WIN_ID="$("$XDOTOOL_BIN" search --onlyvisible --name ".*" 2>/dev/null | head -n1 || true)"
if [ -n "$WIN_ID" ]; then
  "$XDOTOOL_BIN" windowmove "$WIN_ID" 0 0 windowsize "$WIN_ID" "$WIDTH" "$HEIGHT" 2>/dev/null || true
fi

# Launch wallpaper daemon if available + patched cosmic-panel
COSMIC_BG_BIN="$(resolve_tool cosmic-bg || true)"
if [ -n "$COSMIC_BG_BIN" ]; then
  setsid "$COSMIC_BG_BIN" >"$OUT_DIR/logs/cosmic-bg.log" 2>&1 &
  PIDS+=("$!")
fi
setsid "$PANEL_BIN" >"$OUT_DIR/logs/cosmic-panel.log" 2>&1 &
PANEL_PID=$!
PIDS+=("$PANEL_PID")
sleep 3.0

# Multi-step xdotool mousemove for reliable Wayland wl_pointer enter/leave/motion delivery.
CUR_X=640
CUR_Y=400
"$XDOTOOL_BIN" mousemove --sync "$CUR_X" "$CUR_Y" 2>/dev/null || true

move_pointer() {
  local tx="$1"
  local ty="$2"
  local steps=5
  local i sx sy
  for i in $(seq 1 "$steps"); do
    sx=$(( CUR_X + (tx - CUR_X) * i / steps ))
    sy=$(( CUR_Y + (ty - CUR_Y) * i / steps ))
    "$XDOTOOL_BIN" mousemove --sync "$sx" "$sy" 2>/dev/null || true
    sleep 0.03
  done
  local jx=$(( tx + 1 < WIDTH ? tx + 1 : tx - 1 ))
  "$XDOTOOL_BIN" mousemove --sync "$jx" "$ty" 2>/dev/null || true
  sleep 0.05
  "$XDOTOOL_BIN" mousemove --sync "$tx" "$ty" 2>/dev/null || true
  CUR_X="$tx"
  CUR_Y="$ty"
}

capture_frame() {
  local dest="$1"
  if [ -n "$GRIM_BIN" ]; then
    "$GRIM_BIN" "$dest" 2>/dev/null && return 0
  fi
  if [ -n "$IMPORT_BIN" ]; then
    "$IMPORT_BIN" -window root "$dest" && return 0
  fi
  if [ -n "$XWD_BIN" ]; then
    "$XWD_BIN" -root -silent -out "${dest}.xwd"
    return 0
  fi
  echo "ERROR: neither grim, import, nor xwd available for screenshot capture" >&2
  return 1
}

# Measure average %CPU over 2s strictly for PIDs inside this isolated XDG_RUNTIME_DIR,
# matching both plain and Nix-wrapped comm/argv[0] names (e.g. .aero-tasks-wrapped).
sample_cpu_pct() {
  local name="$1"
  "$PYTHON_BIN" - "$name" "$XDG_RUNTIME_DIR" <<'PY'
import os, sys, time

target = sys.argv[1]
runtime_dir = sys.argv[2]
env_needle = f"XDG_RUNTIME_DIR={runtime_dir}".encode("utf-8")
wrapped = f".{target}-wrapped"
accepted_comms = {target, target[:15], wrapped, wrapped[:15]}
accepted_bins = {target, wrapped}

def matches_target(pid_str):
    try:
        with open(f"/proc/{pid_str}/environ", "rb") as f:
            env_parts = f.read().split(b"\0")
        if env_needle not in env_parts:
            return False
        with open(f"/proc/{pid_str}/comm", "r", encoding="utf-8", errors="ignore") as f:
            comm = f.read().strip()
        if comm in accepted_comms:
            return True
        with open(f"/proc/{pid_str}/cmdline", "rb") as f:
            argv = [a.decode("utf-8", errors="ignore") for a in f.read().split(b"\0") if a]
        if argv:
            base = os.path.basename(argv[0])
            if base in accepted_bins:
                return True
    except OSError:
        return False
    return False

def find_pids():
    return [int(d) for d in os.listdir("/proc") if d.isdigit() and matches_target(d)]

def read_jiffies(pids):
    tot = 0
    for p in pids:
        try:
            with open(f"/proc/{p}/stat", "r", encoding="utf-8") as f:
                parts = f.read().rsplit(")", 1)[1].split()
                tot += int(parts[11]) + int(parts[12])
        except OSError:
            pass
    return tot

pids = find_pids()
if not pids:
    print("-1.0")
    sys.exit(0)
hz = os.sysconf(os.sysconf_names["SC_CLK_TCK"])
t0 = time.monotonic()
j0 = read_jiffies(pids)
time.sleep(2.0)
t1 = time.monotonic()
j1 = read_jiffies(pids)
print(f"{((j1 - j0) / hz) / max(t1 - t0, 0.01) * 100.0:.2f}")
PY
}

# 1. Start orb idle / hover / leave
move_pointer 640 400
sleep 0.4
capture_frame "$OUT_DIR/shots/orb-idle.png"
move_pointer 28 780
sleep 0.4
capture_frame "$OUT_DIR/shots/orb-hover.png"
move_pointer 640 400
sleep 0.4
capture_frame "$OUT_DIR/shots/orb-leave.png"

# 2. Start Menu popup screenshot
move_pointer 28 780
"$XDOTOOL_BIN" click 1
sleep 0.6
capture_frame "$OUT_DIR/shots/app-aero-start-popup.png"
"$XDOTOOL_BIN" key Escape
sleep 0.4

# 3. Launch SSD terminal (cosmic-term or foot) for caption button hover/press/leave + blur soak + tasks hover
TERM_BIN=""
for candidate in cosmic-term foot; do
  if TERM_BIN="$(resolve_tool "$candidate" || true)" && [ -n "$TERM_BIN" ]; then
    break
  fi
done
TERM_PID=""
if [ -n "$TERM_BIN" ]; then
  setsid "$TERM_BIN" >"$OUT_DIR/logs/term.log" 2>&1 &
  TERM_PID=$!
  PIDS+=("$TERM_PID")
  sleep 2.0
  capture_frame "$OUT_DIR/shots/app-cosmic-term.png"
fi

# 4. aero-tasks idle / hover / leave + idle CPU%
move_pointer 640 400
sleep 0.5
capture_frame "$OUT_DIR/shots/tasks-idle.png"
move_pointer 90 780
sleep 0.5
capture_frame "$OUT_DIR/shots/tasks-hover.png"
move_pointer 640 400
sleep 0.7
capture_frame "$OUT_DIR/shots/tasks-leave.png"

CPU_TASKS="$(sample_cpu_pct aero-tasks)"
CPU_START="$(sample_cpu_pct aero-start)"
CPU_PANEL="$(sample_cpu_pct cosmic-panel)"
CPU_COMP="$(sample_cpu_pct cosmic-comp)"

# 5. SSD caption button (-, [], X) hover / press / leave (auto-detect top-right window corner, pure Pillow)
CAPTION_JSON="$WORK_DIR/caption-coords.json"
"$PYTHON_BIN" - "$OUT_DIR/shots/app-cosmic-term.png" "$CAPTION_JSON" <<'PY'
import json, os, sys
from PIL import Image

img_path, out_path = sys.argv[1], sys.argv[2]
if not os.path.isfile(img_path):
    out = {"found": False, "skipped": True, "close": [0, 0], "max": [0, 0], "min": [0, 0], "box": [0, 0, 100, 30]}
    with open(out_path, "w") as f:
        json.dump(out, f)
    sys.exit(0)

im = Image.open(img_path).convert("RGB")
w, h = im.size
scan_h = min(h, 700)
px = im.load()
xs = []
ys = []
for y in range(scan_h):
    for x in range(w):
        r, g, b = px[x, y]
        if r > 140 and (r - g) > 35 and (r - b) > 35:
            xs.append(x)
            ys.append(y)

if len(xs) > 30:
    close_x = int(sum(xs) / len(xs))
    close_y = int(sum(ys) / len(ys))
    max_x = close_x - 37
    min_x = close_x - 65
    box = [max(0, min_x - 20), max(0, close_y - 12), min(w, close_x + 30), min(h, close_y + 14)]
    out = {"found": True, "skipped": False, "close": [close_x, close_y], "max": [max_x, close_y], "min": [min_x, close_y], "box": box}
else:
    out = {"found": False, "skipped": False, "close": [0, 0], "max": [0, 0], "min": [0, 0], "box": [0, 0, 100, 30]}

with open(out_path, "w") as f:
    json.dump(out, f)
PY

CAP_FOUND="$("$PYTHON_BIN" -c "import json; print(json.load(open('$CAPTION_JSON'))['found'])")"
if [ "$CAP_FOUND" = "True" ]; then
  read -r MIN_X MIN_Y MAX_X MAX_Y CLS_X CLS_Y < <("$PYTHON_BIN" -c "import json; d=json.load(open('$CAPTION_JSON')); print(*d['min'], *d['max'], *d['close'])")
  move_pointer 640 400
  sleep 0.3
  capture_frame "$OUT_DIR/shots/cap-idle.png"
  move_pointer "$MIN_X" "$MIN_Y"
  sleep 0.3
  capture_frame "$OUT_DIR/shots/cap-hover-min.png"
  "$XDOTOOL_BIN" mousedown 1
  sleep 0.2
  capture_frame "$OUT_DIR/shots/cap-press-min.png"
  move_pointer 640 400
  "$XDOTOOL_BIN" mouseup 1
  sleep 0.3
  move_pointer "$MAX_X" "$MAX_Y"
  sleep 0.3
  capture_frame "$OUT_DIR/shots/cap-hover-max.png"
  move_pointer "$CLS_X" "$CLS_Y"
  sleep 0.3
  capture_frame "$OUT_DIR/shots/cap-hover-close.png"
  "$XDOTOOL_BIN" mousedown 1
  sleep 0.2
  capture_frame "$OUT_DIR/shots/cap-press-close.png"
  move_pointer 640 400
  "$XDOTOOL_BIN" mouseup 1
  sleep 0.4
  capture_frame "$OUT_DIR/shots/cap-leave.png"
fi

# 6. Blur soak check (compare Superbar + SSD frame blur at t=0 vs t=SOAK_SECS)
capture_frame "$OUT_DIR/shots/soak-start.png"
sleep "$SOAK_SECS"
capture_frame "$OUT_DIR/shots/soak-end.png"

# Close terminal before multi-app shots
if [ -n "$TERM_PID" ]; then
  kill -TERM -- "-$TERM_PID" "$TERM_PID" 2>/dev/null || true
  sleep 0.4
fi

# 7. Multi-app screenshots (cosmic-files, cosmic-settings, cosmic-edit)
for app_bin in cosmic-files cosmic-settings cosmic-edit; do
  resolved_app="$(resolve_tool "$app_bin" || true)"
  if [ -n "$resolved_app" ]; then
    setsid "$resolved_app" >"$OUT_DIR/logs/${app_bin}.log" 2>&1 &
    APID=$!
    PIDS+=("$APID")
    sleep 2.2
    capture_frame "$OUT_DIR/shots/app-${app_bin}.png"
    kill -TERM -- "-$APID" "$APID" 2>/dev/null || true
    sleep 0.4
  fi
done

# 8. Evaluate pixel diffs, config invariants, idle CPU, blur soak, and emit summary.json (pure Pillow)
"$PYTHON_BIN" - "$OUT_DIR" "$CFG" "$CAPTION_JSON" "$IDLE_CPU_LIMIT" "$SOAK_SECS" \
  "$CPU_TASKS" "$CPU_START" "$CPU_PANEL" "$CPU_COMP" <<'PY'
import json, os, sys
from PIL import Image, ImageChops, ImageStat

out_dir, cfg_dir, cap_json_path, cpu_limit, soak_secs, c_tasks, c_start, c_panel, c_comp = sys.argv[1:]
cpu_limit = float(cpu_limit)
soak_secs = int(soak_secs)

def crop_diff(p1, p2, box):
    if not (os.path.isfile(p1) and os.path.isfile(p2)):
        return None
    a = Image.open(p1).convert("RGB").crop(box)
    b = Image.open(p2).convert("RGB").crop(box)
    diff = ImageChops.difference(a, b)
    means = ImageStat.Stat(diff).mean
    return float(sum(means) / len(means))

def read_cfg(rel):
    p = os.path.join(cfg_dir, rel)
    return open(p).read().strip() if os.path.isfile(p) else None

shots = os.path.join(out_dir, "shots")
orb_box = (0, 760, 60, 800)
tasks_box = (60, 760, 260, 800)
superbar_box = (300, 760, 1100, 800)

orb_hover_diff = crop_diff(f"{shots}/orb-idle.png", f"{shots}/orb-hover.png", orb_box)
orb_leave_diff = crop_diff(f"{shots}/orb-idle.png", f"{shots}/orb-leave.png", orb_box)
tasks_hover_diff = crop_diff(f"{shots}/tasks-idle.png", f"{shots}/tasks-hover.png", tasks_box)
tasks_leave_diff = crop_diff(f"{shots}/tasks-idle.png", f"{shots}/tasks-leave.png", tasks_box)
soak_diff = crop_diff(f"{shots}/soak-start.png", f"{shots}/soak-end.png", superbar_box)

cap_meta = json.load(open(cap_json_path))
cap_box = tuple(cap_meta["box"])
cap_hover_min = crop_diff(f"{shots}/cap-idle.png", f"{shots}/cap-hover-min.png", cap_box) if cap_meta["found"] else None
cap_press_min = crop_diff(f"{shots}/cap-hover-min.png", f"{shots}/cap-press-min.png", cap_box) if cap_meta["found"] else None
cap_hover_max = crop_diff(f"{shots}/cap-idle.png", f"{shots}/cap-hover-max.png", cap_box) if cap_meta["found"] else None
cap_hover_cls = crop_diff(f"{shots}/cap-idle.png", f"{shots}/cap-hover-close.png", cap_box) if cap_meta["found"] else None
cap_press_cls = crop_diff(f"{shots}/cap-hover-close.png", f"{shots}/cap-press-close.png", cap_box) if cap_meta["found"] else None
cap_leave = crop_diff(f"{shots}/cap-idle.png", f"{shots}/cap-leave.png", cap_box) if cap_meta["found"] else None

checks = {
    "config_auto_switch_false": read_cfg("com.system76.CosmicTheme.Mode/v1/auto_switch") == "false",
    "config_is_dark_false": read_cfg("com.system76.CosmicTheme.Mode/v1/is_dark") == "false",
    "config_light_frosted_windows_false": read_cfg("com.system76.CosmicTheme.Light/v2/frosted_windows") == "false",
    "aero_start_hover_and_leave": (
        orb_hover_diff is not None and orb_hover_diff > 1.5
        and orb_leave_diff is not None and orb_leave_diff < 1.0
    ),
    "aero_tasks_hover_and_leave": (
        tasks_hover_diff is not None and tasks_hover_diff > 1.0
        and tasks_leave_diff is not None and tasks_leave_diff < 1.0
    ),
    "aero_tasks_idle_cpu": float(c_tasks) >= 0.0 and float(c_tasks) <= cpu_limit,
    "blur_soak_retained": soak_diff is not None and soak_diff < 3.0,
    "ssd_caption_hover_press_leave": (
        cap_meta["found"]
        and cap_hover_min is not None and cap_hover_min > 0.5
        and cap_press_min is not None and cap_press_min > 0.3
        and cap_hover_max is not None and cap_hover_max > 0.5
        and cap_hover_cls is not None and cap_hover_cls > 0.5
        and cap_press_cls is not None and cap_press_cls > 0.3
        and cap_leave is not None and cap_leave < 0.8
    ),
}

summary = {
    "all_passed": all(checks.values()),
    "checks": checks,
    "metrics": {
        "soak_secs": soak_secs,
        "idle_cpu_limit_pct": cpu_limit,
        "cpu_pct": {
            "aero_tasks": float(c_tasks),
            "aero_start": float(c_start),
            "cosmic_panel": float(c_panel),
            "cosmic_comp": float(c_comp),
        },
        "pixel_diffs": {
            "orb_hover": orb_hover_diff,
            "orb_leave": orb_leave_diff,
            "tasks_hover": tasks_hover_diff,
            "tasks_leave": tasks_leave_diff,
            "soak_superbar": soak_diff,
            "caption_hover_min": cap_hover_min,
            "caption_press_min": cap_press_min,
            "caption_hover_max": cap_hover_max,
            "caption_hover_close": cap_hover_cls,
            "caption_press_close": cap_press_cls,
            "caption_leave": cap_leave,
        },
        "caption_detection": cap_meta,
    },
    "shots": sorted(os.listdir(shots)),
}

out_path = os.path.join(out_dir, "summary.json")
with open(out_path, "w") as f:
    json.dump(summary, f, indent=2)
print(json.dumps(summary, indent=2))
sys.exit(0 if summary["all_passed"] else 1)
PY
