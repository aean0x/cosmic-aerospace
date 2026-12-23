#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# Auto-enter devShells.default so this script has zero host-PATH assumptions
if [ -z "${IN_NIX_SHELL:-}" ]; then
  exec nix develop "$ROOT_DIR" --command bash "$0" "$@"
fi

TMP_WORK="$ROOT_DIR/.stage1-tmp"
trap 'rm -rf "$TMP_WORK"' EXIT
rm -rf "$TMP_WORK"
mkdir -p "$TMP_WORK"

echo "================================================================"
echo " COSMIC Aerospace — Stage 1 Validation Suite (Gates 1–5)"
echo "================================================================"

# Unpack exact pinned nixpkgs epoch-1.12.0 sources for Gates 1 & 2
COMP_SRC="$(nix eval --raw "$ROOT_DIR#packages.$(nix eval --impure --raw --expr builtins.currentSystem).cosmic-comp.src")"
PANEL_SRC="$(nix eval --raw "$ROOT_DIR#packages.$(nix eval --impure --raw --expr builtins.currentSystem).cosmic-panel.src")"
nix build --no-link "$ROOT_DIR#packages.$(nix eval --impure --raw --expr builtins.currentSystem).cosmic-comp.src" >/dev/null
nix build --no-link "$ROOT_DIR#packages.$(nix eval --impure --raw --expr builtins.currentSystem).cosmic-panel.src" >/dev/null

cp -r "$COMP_SRC" "$TMP_WORK/cosmic-comp"
chmod -R u+w "$TMP_WORK/cosmic-comp"
cp -r "$PANEL_SRC" "$TMP_WORK/cosmic-panel"
chmod -R u+w "$TMP_WORK/cosmic-panel"

# ------------------------------------------------------------------
# GATE 2a (Apply patches first so Gate 1 validates the exact patched shaders)
# ------------------------------------------------------------------
echo ""
echo "[Gate 2a] Applying patches to exact nixpkgs epoch-1.12.0 sources..."
(
  cd "$TMP_WORK/cosmic-comp"
  git init -q
  git config user.name "stage1"
  git config user.email "stage1@localhost"
  git add -A
  git commit -q -m "base"
  git apply --check "$ROOT_DIR/patches/cosmic-comp/0001-aero-glass-blur-and-reflection.patch"
  git apply "$ROOT_DIR/patches/cosmic-comp/0001-aero-glass-blur-and-reflection.patch"
  git apply --check "$ROOT_DIR/patches/cosmic-comp/0002-win7-ssd-glass-frame-and-captions.patch"
  git apply "$ROOT_DIR/patches/cosmic-comp/0002-win7-ssd-glass-frame-and-captions.patch"
  if [ -n "$(git status --porcelain Cargo.toml Cargo.lock)" ]; then
    echo "FAIL: cosmic-comp patches modified Cargo.toml or Cargo.lock!" >&2
    exit 1
  fi
)
(
  cd "$TMP_WORK/cosmic-panel"
  git init -q
  git config user.name "stage1"
  git config user.email "stage1@localhost"
  git add -A
  git commit -q -m "base"
  git apply --check "$ROOT_DIR/patches/cosmic-panel/0001-win7-superbar-gloss-background.patch"
  git apply "$ROOT_DIR/patches/cosmic-panel/0001-win7-superbar-gloss-background.patch"
  if [ -n "$(git status --porcelain Cargo.toml Cargo.lock cosmic-panel-bin/Cargo.toml)" ]; then
    echo "FAIL: cosmic-panel patch modified Cargo.toml or Cargo.lock!" >&2
    exit 1
  fi
)
echo "[Gate 2a] PASS: All 3 patches apply cleanly to nixpkgs epoch-1.12.0 with ZERO Cargo.toml/Cargo.lock diff."

# ------------------------------------------------------------------
# GATE 1 — Static GLSL ES 1.00 Shader & Uniform Contract Gate
# ------------------------------------------------------------------
echo ""
echo "[Gate 1] Validating GLSL ES 1.00 shaders with glslangValidator + uniform contract check..."
SHADER_DIR="$TMP_WORK/cosmic-comp/src/backend/render/shaders"
for frag in aero_glass.frag aero_reflect.frag aero_corner_glow.frag; do
  echo "  -> Checking $frag (default)..."
  glslangValidator -S frag "$SHADER_DIR/$frag"
  for def in DEBUG_FLAGS NO_ALPHA; do
    echo "  -> Checking $frag (#define $def)..."
    sed "s|//_DEFINES_|#define $def 1|" "$SHADER_DIR/$frag" > "$TMP_WORK/${frag%.frag}_${def}.frag"
    glslangValidator -S frag "$TMP_WORK/${frag%.frag}_${def}.frag"
  done
done

python3 - "$SHADER_DIR" "$TMP_WORK/cosmic-comp/src/backend/render/wayland/blur_effect.rs" <<'PY'
import re, sys, pathlib

shader_dir = pathlib.Path(sys.argv[1])
blur_rs = pathlib.Path(sys.argv[2]).read_text()

# Built-in Smithay texture shader uniforms provided automatically by GlesRenderer
SMITHAY_BUILTINS = {"tex", "alpha", "tint"}

checks = {
    "aero_glass.frag": "AERO_GLASS_SHADER",
    "aero_reflect.frag": "AERO_REFLECT_SHADER",
    "aero_corner_glow.frag": "AERO_CORNER_GLOW_SHADER",
}

for frag_name, const_name in checks.items():
    src = (shader_dir / frag_name).read_text()
    frag_uniforms = set(re.findall(r"^\s*uniform\s+\w+\s+(\w+)\s*;", src, re.M)) - SMITHAY_BUILTINS
    m = re.search(rf"compile_custom_texture_shader\(\s*{const_name}\s*,\s*&\[(.*?)\]\s*,?\s*\)", blur_rs, re.S)
    assert m, f"Missing compile_custom_texture_shader call for {const_name}"
    rust_uniforms = set(re.findall(r'UniformName::new\(\s*"(\w+)"', m.group(1)))
    if frag_uniforms != rust_uniforms:
        raise SystemExit(
            f"Uniform mismatch for {frag_name}: shader={sorted(frag_uniforms)} vs rust={sorted(rust_uniforms)}"
        )
    print(f"  -> Uniform contract OK for {frag_name}: {sorted(rust_uniforms)}")
PY
echo "[Gate 1] PASS: All 3 GLSL ES 1.00 shaders compiled cleanly and match blur_effect.rs uniforms 1:1."

# ------------------------------------------------------------------
# GATE 2b — Unit tests for DWM math & geometry invariants
# ------------------------------------------------------------------
echo ""
echo "[Gate 2b] Running DWM colorization & radial LUT math parity tests..."
cargo test -p aero-common -- --nocapture
echo "[Gate 2b] PASS: DWM balance/HSV parity and radial glow LUT tests green."

# ------------------------------------------------------------------
# GATE 3 — Tier B 5-Crate Rust Workspace Gate
# ------------------------------------------------------------------
echo ""
echo "[Gate 3] Checking, testing, linting (clippy -D warnings), and building Tier B workspace..."
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace --release
echo "[Gate 3] PASS: All 5 Tier B crates clean under test, clippy -D warnings, and release build."

# ------------------------------------------------------------------
# GATE 4 — Nix Flake Check, All Package Builds & Stage 2 Syntax-Only Check
# ------------------------------------------------------------------
echo ""
echo "[Gate 4] Running Stage 2 syntax-only checks (STRICTLY NOT EXECUTING STAGE 2)..."
for shfile in "$ROOT_DIR"/scripts/stage2-visual-loop/*.sh; do
  bash -n "$shfile"
  echo "  -> bash -n OK: $(basename "$shfile")"
done
for pyfile in "$ROOT_DIR"/scripts/stage2-visual-loop/*.py; do
  python3 -m py_compile "$pyfile"
  echo "  -> py_compile OK: $(basename "$pyfile")"
done
jq empty "$ROOT_DIR/scripts/stage2-visual-loop/RUBRIC.json"
echo "  -> jq empty OK: RUBRIC.json"
python3 - "$ROOT_DIR/scripts/stage2-visual-loop/RUBRIC.json" "$ROOT_DIR/STAGE2_VISUAL_RUNBOOK.md" <<'PY'
import json, pathlib, sys
rubric = json.loads(pathlib.Path(sys.argv[1]).read_text())
runbook = pathlib.Path(sys.argv[2]).read_text()
missing = [c["id"] for c in rubric["checks"] if f"`{c['id']}`" not in runbook]
if missing:
    raise SystemExit(f"FAIL: RUBRIC check IDs missing from STAGE2_VISUAL_RUNBOOK.md Tweak Lookup Table: {missing}")
print(f"  -> Rubric-to-runbook ID parity OK: {len(rubric['checks'])}/{len(rubric['checks'])} IDs mapped")
PY

echo "[Gate 4] Building all Nix flake outputs & running nix flake check (laptop + desktop-pc evals)..."
nix flake check "$ROOT_DIR" --print-build-logs
nix build "$ROOT_DIR#aero-glass-assets" --no-link
nix build "$ROOT_DIR#atp-assets" --no-link
nix build "$ROOT_DIR#aero-applets" --no-link
nix build "$ROOT_DIR#cosmic-panel" --no-link
nix build "$ROOT_DIR#cosmic-comp" --no-link
echo "[Gate 4] PASS: nix flake check + all 5 package derivations built cleanly."

# ------------------------------------------------------------------
# GATE 5 — Headless / Nested Compositor Bench Test
# ------------------------------------------------------------------
echo ""
echo "[Gate 5] Running headless/nested cosmic-comp + cosmic-panel + Tier B bench test..."
bash "$ROOT_DIR/scripts/stage1-bench.sh"
echo "[Gate 5] PASS: Headless/nested compositor bench green."

echo ""
echo "================================================================"
echo " ALL STAGE 1 GATES (1–5) PASSED 100% GREEN!"
echo " (Stage 2 was syntax-checked only and NOT executed.)"
echo "================================================================"
