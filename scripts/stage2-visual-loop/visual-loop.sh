#!/usr/bin/env bash
# Stage 2 Autonomous Vision-Model Visual Validation & Tweak Loop (DeepSeek v4.1 Flash / nix-pc)
# STRICTLY DO NOT EXECUTE IN STAGE 1 — Run only on live nix-pc COSMIC session.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
RUBRIC="$SCRIPT_DIR/RUBRIC.json"
PROBE="$SCRIPT_DIR/probe-metrics.py"
BUG_LOG="${BUG_LOG:-$ROOT_DIR/VISUAL_BUGS.md}"
MAX_ITERS="${MAX_ITERS:-5}"
VISION_MODEL="${VISION_MODEL:-deepseek/deepseek-v4.1-flash-1214}"
VISION_API_URL="${VISION_API_URL:-https://openrouter.ai/api/v1/chat/completions}"
VISION_MAX_TOKENS="${VISION_MAX_TOKENS:-4096}"

# Auto-enter devShell if Pillow is unavailable
if ! python3 -c "import PIL" >/dev/null 2>&1; then
  if [ -z "${IN_NIX_SHELL:-}" ] && command -v nix >/dev/null 2>&1; then
    exec nix develop "$ROOT_DIR" --command bash "$0" "$@"
  fi
  echo "ERROR: Python 3 with Pillow is required." >&2
  exit 1
fi

jq empty "$RUBRIC"

run_single_check_api() {
  local capture_dir="$1"
  local check_json_file="$2"
  local metrics_snippet_file="$3"
  local out_json="$4"

  if [ -n "${VISION_CMD:-}" ]; then
    local crop_rel crop_path
    crop_rel="$(jq -r '.crop' "$check_json_file")"
    crop_path="$capture_dir/$crop_rel"
    "$VISION_CMD" "$crop_path" "$check_json_file" "$metrics_snippet_file" "$out_json"
    return 0
  fi

  if [ -z "${OPENROUTER_API_KEY:-}" ]; then
    echo "ERROR: Set OPENROUTER_API_KEY (or provider-agnostic VISION_CMD) before running Stage 2." >&2
    exit 1
  fi

  python3 - "$capture_dir" "$check_json_file" "$metrics_snippet_file" "$out_json" \
    "$VISION_MODEL" "$VISION_API_URL" "$VISION_MAX_TOKENS" <<'PY'
import base64
import json
import os
import pathlib
import re
import sys
import urllib.request
from PIL import Image

cap_dir = pathlib.Path(sys.argv[1])
check = json.loads(pathlib.Path(sys.argv[2]).read_text())
metrics_snippet = json.loads(pathlib.Path(sys.argv[3]).read_text())
out_path = pathlib.Path(sys.argv[4])
model = sys.argv[5]
api_url = sys.argv[6]
max_tokens = int(sys.argv[7])

crop_path = cap_dir / check["crop"]
if not crop_path.exists():
    result = {
        "check_id": check["id"],
        "pass": False,
        "score": 0,
        "blocker": check["severity"] == "blocker",
        "failure_reason": f"Missing crop file: {check['crop']}",
    }
    out_path.write_text(json.dumps(result, indent=2) + "\n")
    raise SystemExit(0)

with Image.open(crop_path) as im:
    cw, ch = im.size
    if cw > 800 or ch > 800:
        raise SystemExit(
            f"REFUSED: {crop_path} is {cw}x{ch} (>800x800). Never send uncropped high-res frames to ds4.1f."
        )

b64 = base64.b64encode(crop_path.read_bytes()).decode("ascii")

system_prompt = (
    "You are a strict visual QA judge for Windows 7 Aero on COSMIC DE. "
    "You receive ONE tight zoomed crop (<=800x800 px) and exact deterministic pixel metrics from probe-metrics.py. "
    "Never guess pixel counts or RGB values; trust the attached metrics.json values for exact pixel measurements. "
    "Answer ONLY with a single raw JSON object matching this exact schema (no markdown fences, no commentary): "
    '{"check_id": "<id>", "pass": true|false, "score": 0..100, "blocker": true|false, "failure_reason": "<concise reason or empty string>"}'
)

user_text = json.dumps(
    {
        "check_id": check["id"],
        "severity": check["severity"],
        "crop": check["crop"],
        "crop_size_px": [cw, ch],
        "question": check["question"],
        "deterministic_metrics": metrics_snippet,
    },
    indent=2,
)

payload = {
    "model": model,
    "temperature": 0,
    "max_tokens": max_tokens,
    "response_format": {"type": "json_object"},
    "messages": [
        {"role": "system", "content": system_prompt},
        {
            "role": "user",
            "content": [
                {"type": "text", "text": user_text},
                {
                    "type": "image_url",
                    "image_url": {
                        "url": f"data:image/png;base64,{b64}",
                        "detail": "original",
                    },
                },
            ],
        },
    ],
}

req = urllib.request.Request(
    api_url,
    data=json.dumps(payload).encode("utf-8"),
    headers={
        "Authorization": f"Bearer {os.environ['OPENROUTER_API_KEY']}",
        "Content-Type": "application/json",
    },
    method="POST",
)
with urllib.request.urlopen(req, timeout=120) as resp:
    body = json.loads(resp.read().decode("utf-8"))

raw_text = body["choices"][0]["message"]["content"]
# Strip accidental code fences if a gateway ignores response_format
cleaned = re.sub(r"^```(?:json)?\s*|\s*```$", "", raw_text.strip())
parsed = json.loads(cleaned)

normalized = {
    "check_id": check["id"],
    "pass": bool(parsed.get("pass", False)),
    "score": max(0, min(100, int(round(float(parsed.get("score", 0)))))),
    "blocker": bool(parsed.get("blocker", (not bool(parsed.get("pass", False))) and check["severity"] == "blocker")),
    "failure_reason": str(parsed.get("failure_reason", "")).strip(),
}
out_path.write_text(json.dumps(normalized, indent=2) + "\n")
PY
}

aggregate_iteration() {
  local capture_dir="$1"
  local iter="$2"
  local summary_json="$capture_dir/summary.json"

  python3 - "$capture_dir" "$RUBRIC" "$capture_dir/metrics.json" "$summary_json" "$iter" "$BUG_LOG" <<'PY'
import json
import pathlib
import sys

cap_dir = pathlib.Path(sys.argv[1])
rubric = json.loads(pathlib.Path(sys.argv[2]).read_text())
metrics_doc = json.loads(pathlib.Path(sys.argv[3]).read_text())
summary_path = pathlib.Path(sys.argv[4])
iter_num = int(sys.argv[5])
bug_log_path = pathlib.Path(sys.argv[6])

all_metrics = metrics_doc.get("metrics", {})
checks_out = []
failed_checks = []
total_weight = 0
weighted_sum = 0.0
blocker_count = 0

for check in rubric["checks"]:
    cid = check["id"]
    weight = int(check["weight"])
    severity = check["severity"]
    cfile = cap_dir / "checks" / f"{cid}.json"
    res = json.loads(cfile.read_text())
    score = max(0, min(100, int(res["score"])))
    passed = bool(res["pass"])
    is_blocker = (severity == "blocker") and (not passed or bool(res.get("blocker", False)))
    if is_blocker:
        blocker_count += 1

    total_weight += weight
    weighted_sum += score * weight

    metric_excerpt = {k: all_metrics.get(k) for k in check.get("metrics_keys", [])}
    entry = {
        "check_id": cid,
        "failure_id": check["failure_id"],
        "crop": check["crop"],
        "weight": weight,
        "severity": severity,
        "pass": passed,
        "score": score,
        "blocker": is_blocker,
        "failure_reason": res.get("failure_reason", ""),
        "metrics": metric_excerpt,
    }
    checks_out.append(entry)
    if not passed:
        failed_checks.append(entry)

weighted_score = int(round(weighted_sum / total_weight)) if total_weight > 0 else 0
min_score = int(rubric["pass_threshold"]["min_weighted_score"])
max_blockers = int(rubric["pass_threshold"]["max_blockers"])
converged = (weighted_score >= min_score) and (blocker_count <= max_blockers)

summary = {
    "iteration": iter_num,
    "weighted_score": weighted_score,
    "min_weighted_score": min_score,
    "blockers": blocker_count,
    "max_blockers": max_blockers,
    "converged": converged,
    "metrics_summary": metrics_doc.get("summary", {}),
    "all_crops_within_800x800": metrics_doc.get("all_crops_within_800x800", False),
    "checks": checks_out,
    "failed_checks": failed_checks,
}
summary_path.write_text(json.dumps(summary, indent=2) + "\n")

lines = [
    f"\n## Iteration {iter_num} — weighted_score={weighted_score}/{min_score}, blockers={blocker_count} (max {max_blockers}), converged={converged}\n"
]
if not failed_checks:
    lines.append("- All checks passed.\n")
else:
    for item in failed_checks:
        lines.append(
            f"- **[{item['severity'].upper()}] `{item['failure_id']}`** "
            f"(score={item['score']}, crop=`{cap_dir / item['crop']}`): "
            f"{item['failure_reason'] or 'Check failed'}\n"
            f"  - `metrics.json` excerpt: `{json.dumps(item['metrics'], separators=(',', ':'))}`\n"
        )
with bug_log_path.open("a") as fh:
    fh.writelines(lines)
PY
}

echo "# COSMIC Aerospace Stage 2 Visual Bug Log" > "$BUG_LOG"

for iter in $(seq 1 "$MAX_ITERS"); do
  echo "=== Stage 2 Visual Loop — Iteration ${iter}/${MAX_ITERS} (model=${VISION_MODEL}) ==="
  CAP_DIR="$ROOT_DIR/stage2-captures/iter-${iter}"
  mkdir -p "$CAP_DIR/checks" "$CAP_DIR/work"

  bash "$SCRIPT_DIR/capture-suite.sh" "$CAP_DIR"
  python3 "$PROBE" "$CAP_DIR" "$CAP_DIR/metrics.json"
  jq empty "$CAP_DIR/metrics.json"

  CHECK_COUNT="$(jq '.checks | length' "$RUBRIC")"
  for idx in $(seq 0 $((CHECK_COUNT - 1))); do
    CHECK_ID="$(jq -r ".checks[$idx].id" "$RUBRIC")"
    CHECK_JSON="$CAP_DIR/work/${CHECK_ID}.check.json"
    METRICS_SNIPPET="$CAP_DIR/work/${CHECK_ID}.metrics.json"
    CHECK_OUT="$CAP_DIR/checks/${CHECK_ID}.json"

    jq ".checks[$idx]" "$RUBRIC" > "$CHECK_JSON"
    jq --slurpfile m "$CAP_DIR/metrics.json" \
      '(.metrics_keys // []) | reduce .[] as $k ({}; .[$k] = ($m[0].metrics[$k] // null))' \
      "$CHECK_JSON" > "$METRICS_SNIPPET"

    echo "  -> Auditing single crop for check '${CHECK_ID}' (detail=original, max_tokens=${VISION_MAX_TOKENS})..."
    run_single_check_api "$CAP_DIR" "$CHECK_JSON" "$METRICS_SNIPPET" "$CHECK_OUT"
    jq empty "$CHECK_OUT"
  done

  aggregate_iteration "$CAP_DIR" "$iter"
  SUMMARY="$CAP_DIR/summary.json"
  jq empty "$SUMMARY"

  SCORE="$(jq -r '.weighted_score' "$SUMMARY")"
  BLOCKERS="$(jq -r '.blockers' "$SUMMARY")"
  CONVERGED="$(jq -r '.converged' "$SUMMARY")"
  MIN_SCORE="$(jq -r '.min_weighted_score' "$SUMMARY")"
  MAX_BLOCKERS="$(jq -r '.max_blockers' "$SUMMARY")"

  echo "Iteration ${iter} result: weighted_score=${SCORE}/${MIN_SCORE}, blockers=${BLOCKERS} (max ${MAX_BLOCKERS}), summary=${SUMMARY}"
  if [ "$CONVERGED" = "true" ]; then
    echo "CONVERGED on iteration ${iter}! COSMIC Aerospace passed Stage 2 visual validation."
    exit 0
  fi

  if [ -n "${AUTO_TWEAK_CMD:-}" ]; then
    echo "Running AUTO_TWEAK_CMD for iteration ${iter}..."
    "$AUTO_TWEAK_CMD" "$SUMMARY" "$BUG_LOG"
  else
    echo "Consult Tweak Lookup Table in STAGE2_VISUAL_RUNBOOK.md for failed IDs in ${SUMMARY}."
    read -r -p "Apply mapped tweak(s) and press Enter for next iteration (or Ctrl+C to stop): " _
  fi
done

echo "Reached MAX_ITERS=${MAX_ITERS} without convergence. See ${BUG_LOG}." >&2
exit 1
