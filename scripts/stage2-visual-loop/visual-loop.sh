#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
RUBRIC="$SCRIPT_DIR/RUBRIC.json"; PROBE="$SCRIPT_DIR/probe-metrics.py"
BUG_LOG="${BUG_LOG:-$ROOT_DIR/VISUAL_BUGS.md}"; MAX_ITERS="${MAX_ITERS:-5}"
VISION_MODEL="${VISION_MODEL:-deepseek/deepseek-v4.1-flash-1214}"
VISION_API_URL="${VISION_API_URL:-https://openrouter.ai/api/v1/chat/completions}"
VISION_MAX_TOKENS="${VISION_MAX_TOKENS:-4096}"

if ! python3 -c "import PIL" >/dev/null 2>&1; then
  [ -z "${IN_NIX_SHELL:-}" ] && command -v nix >/dev/null 2>&1 && exec nix develop "$ROOT_DIR" --command bash "$0" "$@"
  echo "ERROR: Python 3 with Pillow is required." >&2; exit 1
fi
jq empty "$RUBRIC"

run_single_check_api() {
  local cap="$1" chk="$2" met="$3" out="$4"
  if [ -n "${VISION_CMD:-}" ]; then "$VISION_CMD" "$cap/$(jq -r '.crop' "$chk")" "$chk" "$met" "$out"; return 0; fi
  [ -n "${OPENROUTER_API_KEY:-}" ] || { echo "ERROR: Set OPENROUTER_API_KEY (or provider-agnostic VISION_CMD) before running Stage 2." >&2; exit 1; }
  python3 - "$cap" "$chk" "$met" "$out" "$VISION_MODEL" "$VISION_API_URL" "$VISION_MAX_TOKENS" <<'PY'
import base64, json, os, pathlib, re, sys, urllib.request
from PIL import Image
cap, chk, met, out, model, url, mtok = pathlib.Path(sys.argv[1]), json.loads(pathlib.Path(sys.argv[2]).read_text()), json.loads(pathlib.Path(sys.argv[3]).read_text()), pathlib.Path(sys.argv[4]), sys.argv[5], sys.argv[6], int(sys.argv[7])
cp = cap / chk["crop"]
if not cp.exists():
    out.write_text(json.dumps({"check_id": chk["id"], "pass": False, "score": 0, "blocker": chk["severity"] == "blocker", "failure_reason": f"Missing crop file: {chk['crop']}"}, indent=2) + "\n"); raise SystemExit(0)
with Image.open(cp) as im:
    cw, ch = im.size
    if cw > 800 or ch > 800: raise SystemExit(f"REFUSED: {cp} is {cw}x{ch} (>800x800).")
b64 = base64.b64encode(cp.read_bytes()).decode("ascii")
sys_p = 'You are a strict visual QA judge for Windows 7 Aero on COSMIC DE. You receive ONE tight zoomed crop (<=800x800 px) and exact deterministic pixel metrics from probe-metrics.py. Never guess pixel counts or RGB values; trust the attached metrics.json values. Answer ONLY with a single raw JSON object: {"check_id": "<id>", "pass": true|false, "score": 0..100, "blocker": true|false, "failure_reason": "<concise reason or empty string>"}'
usr_t = json.dumps({"check_id": chk["id"], "severity": chk["severity"], "crop": chk["crop"], "crop_size_px": [cw, ch], "question": chk["question"], "deterministic_metrics": met}, indent=2)
payload = {"model": model, "temperature": 0, "max_tokens": mtok, "response_format": {"type": "json_object"}, "messages": [{"role": "system", "content": sys_p}, {"role": "user", "content": [{"type": "text", "text": usr_t}, {"type": "image_url", "image_url": {"url": f"data:image/png;base64,{b64}", "detail": "original"}}]}]}
req = urllib.request.Request(url, data=json.dumps(payload).encode(), headers={"Authorization": f"Bearer {os.environ['OPENROUTER_API_KEY']}", "Content-Type": "application/json"}, method="POST")
with urllib.request.urlopen(req, timeout=120) as r: raw = json.loads(r.read().decode())["choices"][0]["message"]["content"]
p = json.loads(re.sub(r"^```(?:json)?\s*|\s*```$", "", raw.strip()))
out.write_text(json.dumps({"check_id": chk["id"], "pass": bool(p.get("pass", False)), "score": max(0, min(100, int(round(float(p.get("score", 0)))))), "blocker": bool(p.get("blocker", (not bool(p.get("pass", False))) and chk["severity"] == "blocker")), "failure_reason": str(p.get("failure_reason", "")).strip()}, indent=2) + "\n")
PY
}

aggregate_iteration() {
  python3 - "$1" "$RUBRIC" "$1/metrics.json" "$1/summary.json" "$2" "$BUG_LOG" <<'PY'
import json, pathlib, sys
cap, rub, mdoc, out, it, bug = pathlib.Path(sys.argv[1]), json.loads(pathlib.Path(sys.argv[2]).read_text()), json.loads(pathlib.Path(sys.argv[3]).read_text()), pathlib.Path(sys.argv[4]), int(sys.argv[5]), pathlib.Path(sys.argv[6])
am, chks, fails, tw, ws, blk = mdoc.get("metrics", {}), [], [], 0, 0.0, 0
for c in rub["checks"]:
    r = json.loads((cap / "checks" / f"{c['id']}.json").read_text())
    sc, ok = max(0, min(100, int(r["score"]))), bool(r["pass"])
    ib = (c["severity"] == "blocker") and (not ok or bool(r.get("blocker", False)))
    blk += int(ib); tw += int(c["weight"]); ws += sc * int(c["weight"])
    e = {"check_id": c["id"], "failure_id": c["failure_id"], "crop": c["crop"], "weight": int(c["weight"]), "severity": c["severity"], "pass": ok, "score": sc, "blocker": ib, "failure_reason": r.get("failure_reason", ""), "metrics": {k: am.get(k) for k in c.get("metrics_keys", [])}}
    chks.append(e)
    if not ok: fails.append(e)
wscore = int(round(ws / tw)) if tw else 0
ms, mb = int(rub["pass_threshold"]["min_weighted_score"]), int(rub["pass_threshold"]["max_blockers"])
conv = wscore >= ms and blk <= mb
out.write_text(json.dumps({"iteration": it, "weighted_score": wscore, "min_weighted_score": ms, "blockers": blk, "max_blockers": mb, "converged": conv, "metrics_summary": mdoc.get("summary", {}), "all_crops_within_800x800": mdoc.get("all_crops_within_800x800", False), "checks": chks, "failed_checks": fails}, indent=2) + "\n")
lines = [f"\n## Iteration {it} — weighted_score={wscore}/{ms}, blockers={blk} (max {mb}), converged={conv}\n"]
lines += ["- All checks passed.\n"] if not fails else [f"- **[{x['severity'].upper()}] `{x['failure_id']}`** (score={x['score']}, crop=`{cap / x['crop']}`): {x['failure_reason'] or 'Check failed'}\n  - `metrics.json` excerpt: `{json.dumps(x['metrics'], separators=(',', ':'))}`\n" for x in fails]
with bug.open("a") as f: f.writelines(lines)
PY
}

echo "# COSMIC Aerospace Stage 2 Visual Bug Log" > "$BUG_LOG"
for iter in $(seq 1 "$MAX_ITERS"); do
  echo "=== Stage 2 Visual Loop — Iteration ${iter}/${MAX_ITERS} (model=${VISION_MODEL}) ==="
  CAP_DIR="$ROOT_DIR/stage2-captures/iter-${iter}"; mkdir -p "$CAP_DIR/checks" "$CAP_DIR/work"
  bash "$SCRIPT_DIR/capture-suite.sh" "$CAP_DIR"
  python3 "$PROBE" "$CAP_DIR" "$CAP_DIR/metrics.json"; jq empty "$CAP_DIR/metrics.json"
  for idx in $(seq 0 $(( $(jq '.checks | length' "$RUBRIC") - 1 ))); do
    CID="$(jq -r ".checks[$idx].id" "$RUBRIC")"
    jq ".checks[$idx]" "$RUBRIC" > "$CAP_DIR/work/$CID.check.json"
    jq --slurpfile m "$CAP_DIR/metrics.json" '(.metrics_keys // []) | reduce .[] as $k ({}; .[$k] = ($m[0].metrics[$k] // null))' "$CAP_DIR/work/$CID.check.json" > "$CAP_DIR/work/$CID.metrics.json"
    echo "  -> Auditing single crop for check '${CID}' (detail=original, max_tokens=${VISION_MAX_TOKENS})..."
    run_single_check_api "$CAP_DIR" "$CAP_DIR/work/$CID.check.json" "$CAP_DIR/work/$CID.metrics.json" "$CAP_DIR/checks/$CID.json"
    jq empty "$CAP_DIR/checks/$CID.json"
  done
  aggregate_iteration "$CAP_DIR" "$iter"; SUMMARY="$CAP_DIR/summary.json"; jq empty "$SUMMARY"
  echo "Iteration ${iter} result: $(jq -r '"weighted_score=\(.weighted_score)/\(.min_weighted_score), blockers=\(.blockers) (max \(.max_blockers)), summary='"$SUMMARY"'"' "$SUMMARY")"
  if [ "$(jq -r '.converged' "$SUMMARY")" = "true" ]; then echo "CONVERGED on iteration ${iter}! COSMIC Aerospace passed Stage 2 visual validation."; exit 0; fi
  if [ -n "${AUTO_TWEAK_CMD:-}" ]; then "$AUTO_TWEAK_CMD" "$SUMMARY" "$BUG_LOG"
  else echo "Consult Tweak Lookup Table in STAGE2_VISUAL_RUNBOOK.md for failed IDs in ${SUMMARY}."; read -r -p "Apply mapped tweak(s) and press Enter for next iteration (or Ctrl+C to stop): " _; fi
done
echo "Reached MAX_ITERS=${MAX_ITERS} without convergence. See ${BUG_LOG}." >&2; exit 1
