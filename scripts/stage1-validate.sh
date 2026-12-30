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
SHADERS=$(find "$ROOT_DIR/assets/shaders" "$TMP_WORK/comp" -name "aero_*.frag" -o -name "aero_*.vert" | sort)
[ -z "$SHADERS" ] && { echo "FAIL: No Aero shaders found in assets/shaders or patched cosmic-comp"; exit 1; }
for sh in $SHADERS; do
  stage="frag"; [[ "$sh" == *.vert ]] && stage="vert"
  glslangValidator -S "$stage" "$sh" >/dev/null
done
python3 - "$ROOT_DIR/assets/shaders" "$TMP_WORK/comp" <<'PYEOF'
import pathlib, re, sys
shaders_dir, comp_root = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
frag = "\n".join(
    p.read_text()
    for p in (*shaders_dir.rglob("aero_*.frag"), *comp_root.rglob("aero_*.frag"))
)
rs = "\n".join(p.read_text() for p in comp_root.rglob("*.rs"))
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

echo "=== GATE 4 - Stage 2 Script Syntax, Rubric Validity & Nix Multi-Host Eval ==="
bash -n "$ROOT_DIR"/scripts/stage2-visual-loop/*.sh
python3 -m py_compile "$ROOT_DIR"/scripts/stage2-visual-loop/*.py
jq empty "$ROOT_DIR/scripts/stage2-visual-loop/RUBRIC.json"
python3 - "$ROOT_DIR/scripts/stage2-visual-loop/RUBRIC.json" <<'PYEOF'
import json, pathlib, sys
checks = json.loads(pathlib.Path(sys.argv[1]).read_text())["checks"]
if not checks or any(not c.get("id") for c in checks): sys.exit("FAIL: RUBRIC.json has no checks or a check without an id")
PYEOF
nix flake check "$ROOT_DIR" --no-build
for pkg in cosmic-comp cosmic-panel aero-applets aero-glass-assets atp-assets; do
  nix build --no-link "$ROOT_DIR#$pkg"
done
echo "Gate 4 PASS."

echo "=== GATE 5 - Headless / Nested Compositor Bench Test ==="
bash "$ROOT_DIR/scripts/stage1-bench.sh"
echo "=== ALL STAGE 1 GATES (1-5) PASSED 100% GREEN! ==="
