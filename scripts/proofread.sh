#!/usr/bin/env bash
# Single-verdict documentation & repository-structure guard for COSMIC Aerospace.
# Safe to run on any host (no compilation). Each failing finding prints one line
# prefixed by its gate name. The final line is always "proofread: ok" or "proofread: fail".

set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 2

fail=0
BT=$(printf '\140')   # backtick, used by the shared-module path matcher

md_files() { git ls-files --cached --others --exclude-standard -- '*.md' | sort -u; }

# Gate 1 (docs-ban): no docs/ or plans/ directory or file, tracked or untracked.
for banned in docs plans; do
  if [ -e "$banned" ] || [ -L "$banned" ]; then
    echo "docs-ban $banned (no docs/ or plans/ allowed)"
    fail=1
  fi
done

# Markdown allowlist and line caps.
doc_allowed() {
  case "$1" in
    README.md|AGENTS.md|CONTRIBUTING.md|upstream.md|reference/BENCHMARKS.md|reference/PERFORMANCE_GUIDE.md|reference/FLUENT_AERO_DESIGN.md|reference/patch-surface.md) return 0 ;;
    */AGENTS.md) return 0 ;;
    .agents/skills/*/SKILL.md|.omp/skills/*/SKILL.md) return 0 ;;
  esac
  return 1
}

doc_cap() {
  case "$1" in
    README.md|upstream.md) echo 130 ;;
    reference/BENCHMARKS.md) echo 200 ;;
    reference/PERFORMANCE_GUIDE.md|reference/FLUENT_AERO_DESIGN.md|reference/patch-surface.md) echo 200 ;;
    AGENTS.md|CONTRIBUTING.md|*/AGENTS.md) echo 130 ;;
    .agents/skills/*/SKILL.md|.omp/skills/*/SKILL.md) echo 330 ;;
    *) echo 0 ;;
  esac
}

while IFS= read -r md; do
  [ -n "$md" ] || continue
  [ -f "$md" ] || continue
  # Gate 2 (md-allowlist)
  if ! doc_allowed "$md"; then
    echo "md-allowlist $md"
    fail=1
  fi
  # Gate 3 (doc-lines)
  n=$(wc -l < "$md" | tr -d ' ')
  cap=$(doc_cap "$md")
  if [ "$n" -gt "$cap" ]; then
    echo "doc-lines $md $n (cap $cap)"
    fail=1
  fi
done < <(md_files)

# Gate 4 (doc-link): every relative markdown link [...](target) in any .md file resolves.
while IFS= read -r file; do
  [ -n "$file" ] || continue
  [ -f "$file" ] || continue
  dir=$(dirname "$file")
  while IFS= read -r ref; do
    [ -n "$ref" ] || continue
    ref="${ref#'<'}"; ref="${ref%'>'}"
    case "$ref" in
      *://*|mailto:*|'#'*|"") continue ;;
    esac
    ref="${ref%%#*}"
    ref="${ref%%\?*}"
    [ -n "$ref" ] || continue
    ref=$(printf '%b' "${ref//%/\\x}")
    case "$ref" in
      /*) target="$ref" ;;
      *) target="$dir/$ref" ;;
    esac
    if [ ! -e "$target" ] && { [ "$dir" = "." ] || [ ! -e "$ref" ]; }; then
      echo "doc-link $file $ref"
      fail=1
    fi
  done < <(grep -oE '\]\([^)[:space:]]+\)' "$file" | sed -E 's/^\]\(//; s/\)$//' | sort -u)
done < <(md_files)

# Gate 5 (shared-module): every backticked path under "## Shared modules" in AGENTS.md exists.
expand_braces() {
  local p="$1"
  if [[ "$p" =~ ^([^{}]*)\{([^{}]+)\}(.*)$ ]]; then
    local pre="${BASH_REMATCH[1]}"
    local mid="${BASH_REMATCH[2]}"
    local post="${BASH_REMATCH[3]}"
    local IFS=','
    local item
    for item in $mid; do
      expand_braces "${pre}${item}${post}"
    done
  else
    printf '%s\n' "$p"
  fi
}

if [ ! -f AGENTS.md ]; then
  echo "shared-module AGENTS.md (missing)"
  fail=1
else
  while IFS= read -r token; do
    [ -n "$token" ] || continue
    while IFS= read -r p; do
      [ -n "$p" ] || continue
      if [ ! -e "$p" ]; then
        echo "shared-module $p"
        fail=1
      fi
    done < <(expand_braces "$token")
  done < <(awk '/^## Shared modules/{f=1;next} /^## /{f=0} f' AGENTS.md | grep -oE "$BT[^$BT[:space:]]+$BT" | tr -d "$BT")
fi

# Gate 6 (retired-name): the pre-rename project name must not appear anywhere.
# scripts/proofread.sh is excluded only because it spells the pattern below.
retired_re='aero''theme[-_ ]?cosmic'
while IFS= read -r hit; do
  [ -n "$hit" ] || continue
  echo "retired-name $hit"
  fail=1
done < <(git grep -inI --untracked --exclude-standard -E "$retired_re" -- . ':(exclude)scripts/proofread.sh' 2>/dev/null || true)

# Private coordination IDs, internal machine paths, and private network addresses in markdown.
private_id_re='(^|[^A-Za-z0-9_])(ANG-[0-9]+|t[0-9]+u)([^A-Za-z0-9_]|$)|a2a/coord|omp-collab|100\.[0-9]+\.[0-9]+\.[0-9]+|/home/box|/workspace/'
while IFS= read -r file; do
  [ -n "$file" ] || continue
  [ -f "$file" ] || continue
  while IFS= read -r hit; do
    [ -n "$hit" ] || continue
    echo "private-id $file:$hit"
    fail=1
  done < <(grep -nE "$private_id_re" "$file" || true)
done < <(md_files)

# .claude/skills/ symlinks must match .agents/skills/ (no missing or orphaned links).
for skill_dir in .agents/skills/*; do
  [ -d "$skill_dir" ] || continue
  name=$(basename "$skill_dir")
  link=".claude/skills/$name"
  if [ ! -L "$link" ] || [ ! -d "$link" ]; then
    echo "skill-link $link"
    fail=1
  fi
done
for link in .claude/skills/*; do
  [ -e "$link" ] || [ -L "$link" ] || continue
  name=$(basename "$link")
  if [ ! -L "$link" ] || [ ! -d ".agents/skills/$name" ]; then
    echo "skill-link $link (orphaned)"
    fail=1
  fi
done


# Gate 7 (shared-init-tracing): crates outside aero-common must use aero_common::init_tracing!().
while IFS= read -r hit; do
  [ -n "$hit" ] || continue
  echo "shared-init-tracing $hit (use aero_common::init_tracing!())"
  fail=1
done < <(git grep -nI 'tracing_subscriber::EnvFilter' -- 'crates/' ':(exclude)crates/aero-common/' 2>/dev/null || true)

# Gate 8 (lean-rules-present): AGENTS.md keeps both Shared modules and Reuse & Lean Codebase Rules.
if [ -f AGENTS.md ]; then
  for heading in "^## Shared modules" "^## Reuse & Lean Codebase Rules"; do
    if ! grep -qE "$heading" AGENTS.md; then
      echo "lean-rules-present AGENTS.md missing $heading"
      fail=1
    fi
  done
fi

# Gate 9 (caption-band-parity): shared caption-band.json matches cosmic-comp defaults.
if [ -f assets/config/caption-band.json ] && [ -f patches/cosmic-comp/0010-aero-window-and-layer-glass-frames.patch ]; then
  if ! python3 -c '
import json, re, sys
band = json.load(open("assets/config/caption-band.json"))
patch = open("patches/cosmic-comp/0010-aero-window-and-layer-glass-frames.patch").read()
pairs = [("min_w", "CAPTION_MIN_W"), ("max_w", "CAPTION_MAX_W"), ("close_w", "CAPTION_CLOSE_W"), ("height", "CAPTION_H"), ("top_pad", "CAPTION_TOP_PAD")]
for key, sym in pairs:
    m = re.search(rf"^\+pub const {sym}: f64 = ([0-9.]+);", patch, re.M)
    if not m or float(m.group(1)) != float(band[key]):
        print(f"caption-band-parity {sym} mismatch: json={band[key]} patch={m.group(1) if m else None}")
        sys.exit(1)
' ; then
    fail=1
  fi
fi

if [ "$fail" -eq 0 ]; then
  echo "proofread: ok"
else
  echo "proofread: fail"
fi
exit "$fail"
