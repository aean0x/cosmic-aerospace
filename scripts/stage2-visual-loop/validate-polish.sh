#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
source "$ROOT_DIR/scripts/stage2-visual-loop/_nested.sh"

OUT_DIR="${OUT_DIR:-$ROOT_DIR/stage2-captures/validate-polish-$(date +%Y%m%d-%H%M%S)}"
SOAK_SECS="${SOAK_SECS:-15}"; IDLE_CPU_LIMIT="${IDLE_CPU_LIMIT:-2.5}"; WIDTH=1280; HEIGHT=800
mkdir -p "$OUT_DIR/shots" "$OUT_DIR/logs"
WORK="$(mktemp -d /tmp/aerospace-validate.XXXXXX)"; NESTED_PIDS=()
trap 'nested_cleanup; rm -rf "$WORK"' EXIT

COMP_BIN="${COMP_BIN:-$([ -x "$ROOT_DIR/result-comp/bin/cosmic-comp" ] && echo "$ROOT_DIR/result-comp/bin/cosmic-comp" || command -v cosmic-comp)}"
PANEL_BIN="${PANEL_BIN:-$([ -x "$ROOT_DIR/result-panel/bin/cosmic-panel" ] && echo "$ROOT_DIR/result-panel/bin/cosmic-panel" || command -v cosmic-panel)}"
APPLETS_BIN="${APPLETS_BIN:-$([ -d "$ROOT_DIR/result-applets/bin" ] && echo "$ROOT_DIR/result-applets/bin" || dirname "$(command -v aero-start)")}"
GRIM="$(need_tool grim)"; XDO="$(need_tool xdotool)"; PY="$(need_tool python3)"
ASSETS_DIR="${AERO_GLASS_ASSETS_DIR:-$([ -d "$ROOT_DIR/result-assets/share/aerospace" ] && echo "$ROOT_DIR/result-assets/share/aerospace" || echo /run/current-system/sw/share/aerospace)}"
WALLPAPER="${WALLPAPER:-$ASSETS_DIR/win7-wallpaper.jpg}"
export XDG_RUNTIME_DIR="$WORK/runtime" XDG_CONFIG_HOME="$WORK/config" AERO_GLASS_ASSETS_DIR="$ASSETS_DIR"
export XDG_DATA_DIRS="$(dirname "$APPLETS_BIN")/share:/run/current-system/sw/share:${XDG_DATA_DIRS:-/usr/share}" PATH="$APPLETS_BIN:/run/current-system/sw/bin:$PATH" XCURSOR_THEME=Win7OS-cursors
CFG="$XDG_CONFIG_HOME/cosmic"
mkdir -p "$XDG_RUNTIME_DIR" "$CFG"; chmod 700 "$XDG_RUNTIME_DIR"

seed_standard_cosmic "$ROOT_DIR" "$WALLPAPER" 40; seed_aero_glass "$ASSETS_DIR"
nested_start "$WORK" "$COMP_BIN" "$PANEL_BIN" "$WIDTH" "$HEIGHT" "$OUT_DIR/logs"
cap() { "$GRIM" "$1"; }; mov() { "$XDO" mousemove --sync "$1" "$2" 2>/dev/null || true; }

cap "$OUT_DIR/shots/soak-start.png"
read -r CPU_TASKS CPU_START CPU_PANEL CPU_COMP < <("$PY" - "$XDG_RUNTIME_DIR" "$SOAK_SECS" <<'PY'
import os, sys, time
rt, secs, names = sys.argv[1].encode(), float(sys.argv[2]), ["aero-tasks", "aero-start", "cosmic-panel", "cosmic-comp"]
def find(n):
    out = []
    for d in os.listdir("/proc"):
        if d.isdigit():
            try:
                if rt in open(f"/proc/{d}/environ", "rb").read() and open(f"/proc/{d}/comm", "rb").read().strip() == n.encode(): out.append(int(d))
            except OSError: pass
    return out
def jiff(ps):
    t = 0
    for p in ps:
        try: st = open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split(); t += int(st[11]) + int(st[12])
        except OSError: pass
    return t
pm = {n: find(n) for n in names}; hz = os.sysconf("SC_CLK_TCK")
t0, j0 = time.monotonic(), {n: jiff(ps) for n, ps in pm.items()}; time.sleep(secs); t1 = time.monotonic()
print(" ".join(f"{100.0*(jiff(pm[n])-j0[n])/max(1e-6,(t1-t0)*hz):.2f}" if pm[n] else "-1.0" for n in names))
PY
)
cap "$OUT_DIR/shots/soak-end.png"

mov 640 400; sleep 0.4; cap "$OUT_DIR/shots/orb-idle.png"; cap "$OUT_DIR/shots/tasks-idle.png"
mov 29 780; sleep 0.5; cap "$OUT_DIR/shots/orb-hover.png"
mov 640 400; sleep 0.4; cap "$OUT_DIR/shots/orb-leave.png"
mov 28 780; "$XDO" click 1 2>/dev/null || true; sleep 0.8; cap "$OUT_DIR/shots/app-aero-start-popup.png"; "$XDO" key Escape 2>/dev/null || true; sleep 0.4

TERM_BIN=""; for c in cosmic-term foot; do command -v "$c" >/dev/null 2>&1 && { TERM_BIN="$c"; break; }; done
[ -n "$TERM_BIN" ] || { echo "FAIL: no terminal binary found"; exit 1; }
setsid "$TERM_BIN" >"$OUT_DIR/logs/term.log" 2>&1 & TERM_PID="$!"; NESTED_PIDS+=("$TERM_PID"); sleep 2.0
cap "$OUT_DIR/shots/cap-idle.png"

mov 88 780; sleep 0.5; cap "$OUT_DIR/shots/tasks-hover.png"
mov 640 400; sleep 0.4; cap "$OUT_DIR/shots/tasks-leave.png"

CAPTION_JSON="$OUT_DIR/logs/caption.json"
"$PY" - "$OUT_DIR/shots/cap-idle.png" "$CAPTION_JSON" "$ROOT_DIR/scripts/stage2-visual-loop" <<'PY'
import json, sys; sys.path.insert(0, sys.argv[3]); from PIL import Image; from _img import find_red_close_box
im = Image.open(sys.argv[1]).convert("RGB"); cb = find_red_close_box(im)
if not cb: d = {"found": False, "box": [0, 0, 1, 1]}
else:
    x0, y0, x1, y1 = cb; w, cy = max(16, x1 - x0), (y0 + y1) // 2
    d = {"found": True, "close": [(x0+x1)//2, cy], "max": [x0 - w//2, cy], "min": [x0 - int(1.5*w), cy], "box": [x0 - 2*w, max(0, y0 - 4), min(im.width, x1 + 4), min(im.height, y1 + 4)]}
open(sys.argv[2], "w").write(json.dumps(d))
PY
if grep -q '"found": true' "$CAPTION_JSON"; then
  read -r MIN_X MIN_Y MAX_X MAX_Y CLS_X CLS_Y < <("$PY" -c "import json,sys;d=json.load(open(sys.argv[1]));print(*d['min'],*d['max'],*d['close'])" "$CAPTION_JSON")
  for p in "min:$MIN_X:$MIN_Y:1" "max:$MAX_X:$MAX_Y:0" "close:$CLS_X:$CLS_Y:1"; do
    IFS=: read -r n x y pr <<< "$p"; mov "$x" "$y"; sleep 0.35; cap "$OUT_DIR/shots/cap-hover-$n.png"
    if [ "$pr" = 1 ]; then "$XDO" mousedown 1 2>/dev/null || true; sleep 0.25; cap "$OUT_DIR/shots/cap-press-$n.png"; "$XDO" mouseup 1 2>/dev/null || true; sleep 0.25; fi
  done
  mov 640 400; sleep 0.35; cap "$OUT_DIR/shots/cap-leave.png"
fi
kill -TERM -- "-$TERM_PID" "$TERM_PID" 2>/dev/null || true; sleep 0.4

for ab in cosmic-files cosmic-settings cosmic-edit; do
  rb="$(resolve_tool "$ab" || true)"
  if [ -n "$rb" ]; then setsid "$rb" >"$OUT_DIR/logs/$ab.log" 2>&1 & AP="$!"; NESTED_PIDS+=("$AP"); sleep 2.2; cap "$OUT_DIR/shots/app-$ab.png"; kill -TERM -- "-$AP" "$AP" 2>/dev/null || true; sleep 0.4; fi
done

"$PY" - "$OUT_DIR" "$CFG" "$CAPTION_JSON" "$IDLE_CPU_LIMIT" "$SOAK_SECS" "$CPU_TASKS" "$CPU_START" "$CPU_PANEL" "$CPU_COMP" <<'PY'
import json, os, sys
from PIL import Image, ImageChops, ImageStat
out, cfg, cap_p, lim, soak, ct, cs, cp, cc = sys.argv[1:]; lim, soak = float(lim), int(soak); shots = os.path.join(out, "shots")
def cdiff(a, b, bx):
    pa, pb = os.path.join(shots, a), os.path.join(shots, b)
    if not (os.path.isfile(pa) and os.path.isfile(pb)): return None
    ms = ImageStat.Stat(ImageChops.difference(Image.open(pa).convert("RGB").crop(bx), Image.open(pb).convert("RGB").crop(bx))).mean
    return float(sum(ms) / len(ms))
rcfg = lambda r: open(os.path.join(cfg, r)).read().strip() if os.path.isfile(os.path.join(cfg, r)) else None
oh, ol = cdiff("orb-idle.png","orb-hover.png",(0,760,60,800)), cdiff("orb-idle.png","orb-leave.png",(0,760,60,800))
th, tl = cdiff("tasks-idle.png","tasks-hover.png",(60,760,260,800)), cdiff("tasks-idle.png","tasks-leave.png",(60,760,260,800))
sk = cdiff("soak-start.png","soak-end.png",(300,760,1100,800))
cm = json.load(open(cap_p)); cb = tuple(cm["box"])
cmin, cpmin, cmax, ccls, cpcls, clv = (cdiff("cap-idle.png","cap-hover-min.png",cb), cdiff("cap-hover-min.png","cap-press-min.png",cb), cdiff("cap-idle.png","cap-hover-max.png",cb), cdiff("cap-idle.png","cap-hover-close.png",cb), cdiff("cap-hover-close.png","cap-press-close.png",cb), cdiff("cap-idle.png","cap-leave.png",cb)) if cm["found"] else (None,)*6
checks = {
    "config_auto_switch_false": rcfg("com.system76.CosmicTheme.Mode/v1/auto_switch") == "false",
    "config_is_dark_false": rcfg("com.system76.CosmicTheme.Mode/v1/is_dark") == "false",
    "config_light_frosted_windows_false": rcfg("com.system76.CosmicTheme.Light/v2/frosted_windows") == "false",
    "aero_start_hover_and_leave": oh is not None and oh > 1.5 and ol is not None and ol < 1.0,
    "aero_tasks_hover_and_leave": th is not None and th > 1.0 and tl is not None and tl < 1.0,
    "aero_tasks_idle_cpu": 0.0 <= float(ct) <= lim,
    "blur_soak_retained": sk is not None and sk < 3.0,
    "ssd_caption_hover_press_leave": cm["found"] and all(v is not None for v in (cmin, cpmin, cmax, ccls, cpcls, clv)) and cmin > 0.5 and cpmin > 0.3 and cmax > 0.5 and ccls > 0.5 and cpcls > 0.3 and clv < 0.8,
}
s = {"all_passed": all(checks.values()), "checks": checks, "metrics": {"soak_secs": soak, "idle_cpu_limit_pct": lim, "cpu_pct": {"aero_tasks": float(ct), "aero_start": float(cs), "cosmic_panel": float(cp), "cosmic_comp": float(cc)}, "pixel_diffs": {"orb_hover": oh, "orb_leave": ol, "tasks_hover": th, "tasks_leave": tl, "soak_superbar": sk, "caption_hover_min": cmin, "caption_press_min": cpmin, "caption_hover_max": cmax, "caption_hover_close": ccls, "caption_press_close": cpcls, "caption_leave": clv}, "caption_detection": cm}, "shots": sorted(os.listdir(shots))}
open(os.path.join(out, "summary.json"), "w").write(json.dumps(s, indent=2)); print(json.dumps(s, indent=2)); sys.exit(0 if s["all_passed"] else 1)
PY
