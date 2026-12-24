#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
[ -z "${IN_NIX_SHELL:-}" ] && exec nix develop "$ROOT_DIR" --command bash "$0" "$@"

TMP_WORK="$ROOT_DIR/.stage1-tmp"
trap 'rm -rf "$TMP_WORK"' EXIT
rm -rf "$TMP_WORK"; mkdir -p "$TMP_WORK"

echo "=== COSMIC Aerospace - Stage 1 Validation Suite (Gates 1-5) ==="
COMP_SRC="$(nix eval --raw "$ROOT_DIR#packages.$(nix eval --impure --raw --expr builtins.currentSystem).cosmic-comp.src")"
PANEL_SRC="$(nix eval --raw "$ROOT_DIR#packages.$(nix eval --impure --raw --expr builtins.currentSystem).cosmic-panel.src")"
nix build --no-link "$ROOT_DIR#packages.$(nix eval --impure --raw --expr builtins.currentSystem).cosmic-comp.src" >/dev/null
nix build --no-link "$ROOT_DIR#packages.$(nix eval --impure --raw --expr builtins.currentSystem).cosmic-panel.src" >/dev/null

cp -r "$COMP_SRC" "$TMP_WORK/comp"; chmod -R u+w "$TMP_WORK/comp"
cp -r "$PANEL_SRC" "$TMP_WORK/panel"; chmod -R u+w "$TMP_WORK/panel"

apply_patches() {
  local dir="$1" pat="$2"
  for p in $pat; do
    [ -e "$p" ] || continue
    if grep -qE '^\+\+\+ b/(Cargo\.toml|Cargo\.lock)$' "$p"; then echo "FAIL: $p touches Cargo.toml/Cargo.lock"; exit 1; fi
    patch -d "$dir" -p1 --no-backup-if-mismatch < "$p" >/dev/null
  done
}
echo "=== GATE 2a - Patch Application & Cargo.lock Cleanliness ==="
apply_patches "$TMP_WORK/comp" "$ROOT_DIR/patches/cosmic-comp/"*.patch
apply_patches "$TMP_WORK/panel" "$ROOT_DIR/patches/cosmic-panel/"*.patch
echo "Gate 2a PASS: all patches applied cleanly without touching Cargo.toml/Cargo.lock."

echo "=== GATE 1 - GLSL Static Validation & Uniform Contract Check ==="
SHADERS=$(find "$TMP_WORK/comp" -name "aero_*.frag" -o -name "aero_*.vert" | sort)
[ -z "$SHADERS" ] && { echo "FAIL: No Aero shaders found in patched cosmic-comp"; exit 1; }
for sh in $SHADERS; do
  stage="frag"; [[ "$sh" == *.vert ]] && stage="vert"
  glslangValidator -S "$stage" "$sh" >/dev/null
done
python3 - "$TMP_WORK/comp" <<'PYEOF'
import pathlib, re, sys
root = pathlib.Path(sys.argv[1])
frag = "\n".join(p.read_text() for p in root.rglob("aero_*.frag"))
rs = "\n".join(p.read_text() for p in root.rglob("*.rs") if "aero" in p.name or "shaders" in str(p))
uniforms = set(re.findall(r"uniform\s+\w+\s+(\w+)\s*;", frag))
skip = {"tex", "size", "alpha", "tint", "tex_matrix", "matrix", "input_to_geo", "tex_size", "output_size"}
missing = sorted(u for u in uniforms - skip if f'"{u}"' not in rs and f"'{u}'" not in rs)
if missing: sys.exit(f"FAIL: Unbound Aero GLSL uniforms: {missing}")
print(f"Verified {len(uniforms)} Aero GLSL uniforms bound in Rust.")
PYEOF
echo "Gate 1 PASS."

echo "=== GATE 2b - aero-common Unit & Determinism Tests ==="
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p aero-common -- --nocapture
echo "Gate 2b PASS."

echo "=== GATE 3 - Workspace Check, Test, Clippy & Release Build ==="
cargo check --manifest-path "$ROOT_DIR/Cargo.toml" --workspace --all-targets
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" --workspace
cargo clippy --manifest-path "$ROOT_DIR/Cargo.toml" --workspace --all-targets -- -D warnings
cargo build --manifest-path "$ROOT_DIR/Cargo.toml" --workspace --release
echo "Gate 3 PASS."

echo "=== GATE 4 - Stage 2 Script Syntax, Rubric Parity & Nix Multi-Host Eval ==="
bash -n "$ROOT_DIR"/scripts/stage2-visual-loop/*.sh
python3 -m py_compile "$ROOT_DIR"/scripts/stage2-visual-loop/*.py
jq empty "$ROOT_DIR/scripts/stage2-visual-loop/RUBRIC.json"
python3 - "$ROOT_DIR/scripts/stage2-visual-loop/RUBRIC.json" "$ROOT_DIR/STAGE2_VISUAL_RUNBOOK.md" <<'PYEOF'
import json, pathlib, sys
rubric, runbook = json.loads(pathlib.Path(sys.argv[1]).read_text()), pathlib.Path(sys.argv[2]).read_text()
missing = [c["id"] for c in rubric["checks"] if c["id"] not in runbook]
if missing: sys.exit(f"FAIL: RUBRIC check IDs missing from STAGE2_VISUAL_RUNBOOK.md: {missing}")
PYEOF
nix flake check "$ROOT_DIR" --no-build
for pkg in cosmic-comp cosmic-panel cosmic-applets aero-applets aero-glass-assets atp-assets; do
  nix build --no-link "$ROOT_DIR#$pkg"
done
echo "Gate 4 PASS."

echo "=== GATE 5 - Headless / Nested Compositor Bench Test ==="
bash "$ROOT_DIR/scripts/stage1-bench.sh"
echo "=== ALL STAGE 1 GATES (1-5) PASSED 100% GREEN! ==="
