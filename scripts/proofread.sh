#!/usr/bin/env bash
# Single-verdict documentation & agentic-structure guard for aerospace.
# Modeled on the Compass proofread standard; safe to run on any host (no compilation).
# Final line is always "proofread: ok" or "proofread: fail".

set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 2

fail=0

# 0. Reject any docs/ directory (Compass no-docs rule)
if [ -e docs ]; then
  echo "docs-dir docs (no docs/ folder allowed; put design references under .agents/skills/)"
  fail=1
fi

# --------------------------------------------------------------- allowlist
doc_allow="AGENTS.md
CLAUDE.md
CONTRIBUTING.md
README.md
STAGE2_VISUAL_RUNBOOK.md
scripts/demo-video/README.md
crates/AGENTS.md
patches/AGENTS.md
nix/AGENTS.md"

doc_allowed() {
  case "$1" in
    .agents/skills/*/SKILL.md) return 0 ;;
    .agents/skills/*/SOURCE.md) return 0 ;;
    .agents/skills/*/rules/*.md) return 0 ;;
  esac
  printf '%s\n' "$doc_allow" | grep -qxF "$1"
}

doc_cap() {
  case "$1" in
    CLAUDE.md) echo 40 ;;
    README.md) echo 60 ;;
    AGENTS.md|CONTRIBUTING.md|*/AGENTS.md) echo 130 ;;
    .agents/skills/*/SKILL.md|.agents/skills/*/SOURCE.md) echo 330 ;;
    .agents/skills/*/rules/*.md|STAGE2_VISUAL_RUNBOOK.md) echo 360 ;;
    *) echo 330 ;;
  esac
}

# 1. Check allowlisted .md paths and line caps
while IFS= read -r md; do
  [ -n "$md" ] || continue
  [ -f "$md" ] || continue
  if ! doc_allowed "$md"; then
    echo "doc-path $md"
    fail=1
  fi
  n=$(wc -l < "$md" | tr -d ' ')
  cap=$(doc_cap "$md")
  if [ "$n" -gt "$cap" ]; then
    echo "doc-lines $md $n (cap $cap)"
    fail=1
  fi
done < <(git ls-files --cached --others --exclude-standard '*.md')

# 2. Check every local .md link in tracked markdown files
while IFS= read -r file; do
  [ -n "$file" ] || continue
  [ -f "$file" ] || continue
  dir=$(dirname "$file")
  while IFS= read -r ref; do
    [ -n "$ref" ] || continue
    ref="${ref%%#*}"
    case "$ref" in
      http://*|https://*|mailto:*|"") continue ;;
    esac
    if [ ! -f "$dir/$ref" ] && [ ! -f "$ref" ]; then
      echo "doc-link $file $ref"
      fail=1
    fi
  done < <(grep -oE '\]\([^)[:space:]]+\.md(#[^)]+)?\)' "$file" | sed -E 's/^\]\(//; s/\)$//' | sort -u)
done < <(git ls-files --cached --others --exclude-standard '*.md')

# 3. Reject private supervisor/coordination IDs and Tailscale IPs in tracked markdown files
private_id_re='(^|[^A-Za-z0-9_])(ANG-[0-9]+|t[0-9]+u)([^A-Za-z0-9_]|$)|a2a/coord|omp-collab|100\.[0-9]+\.[0-9]+\.[0-9]+'
while IFS= read -r file; do
  [ -n "$file" ] || continue
  [ -f "$file" ] || continue
  while IFS= read -r hit; do
    [ -n "$hit" ] || continue
    echo "private-id $file:$hit"
    fail=1
  done < <(grep -nE "$private_id_re" "$file" || true)
done < <(git ls-files --cached --others --exclude-standard '*.md')

# 4. Check every path listed under "Shared modules" in AGENTS.md exists (brace groups expand)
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

while IFS= read -r token; do
  [ -n "$token" ] || continue
  while IFS= read -r p; do
    [ -n "$p" ] || continue
    if [ ! -e "$p" ]; then
      echo "shared-module $p"
      fail=1
    fi
  done < <(expand_braces "$token")
done < <(awk '/^## Shared modules/{f=1;next} /^## /{f=0} f' AGENTS.md | grep -oE '`(\.agents|crates|nix|patches|assets|scripts)/[A-Za-z0-9_./{},-]+`' | tr -d '`')

# 5. Check .claude/skills/ symlinks match .agents/skills/ (no missing or orphaned links)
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

if [ "$fail" -eq 0 ]; then
  echo "proofread: ok"
else
  echo "proofread: fail"
fi
exit "$fail"
