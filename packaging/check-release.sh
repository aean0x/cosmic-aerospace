#!/usr/bin/env bash
# Run lintian/rpmlint/namcap and throwaway per-family install + ldd checks.
set -euo pipefail
ROOT="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/.." && pwd)"
MANIFEST="${AEROSPACE_MANIFEST:-$ROOT/packaging/release-manifest.json}"
PKG_DIR="${AEROSPACE_PACKAGES:-$HOME/vm/aerospace-test/release/packages}"
LOG_DIR="${AEROSPACE_CHECK_LOG:-$HOME/vm/aerospace-test/release/checks}"
LINT="${AEROSPACE_CHECK_LINT:-1}"
ONLY="${AEROSPACE_CHECK_FAMILY:-}"
while [ "$#" -gt 0 ]; do
  case "$1" in
    --manifest) MANIFEST="$2"; shift 2 ;;
    --packages) PKG_DIR="$2"; shift 2 ;;
    --log-dir) LOG_DIR="$2"; shift 2 ;;
    --family) ONLY="$2"; shift 2 ;;
    --no-lint) LINT=0; shift ;;
    *) echo "check-release: unknown argument $1" >&2; exit 2 ;;
  esac
done
if [ -n "${AEROSPACE_CONTAINER_CMD:-}" ]; then
  read -r -a ENGINE <<<"$AEROSPACE_CONTAINER_CMD"
elif command -v docker >/dev/null 2>&1; then
  ENGINE=(docker)
elif [ -x "$ROOT/scripts/distro-install/podman.sh" ] && command -v podman >/dev/null 2>&1; then
  ENGINE=("$ROOT/scripts/distro-install/podman.sh")
elif command -v podman >/dev/null 2>&1; then
  ENGINE=(podman)
else
  echo "check-release: no docker or podman container runtime found" >&2
  exit 1
fi
PKG_DIR="$(cd "$PKG_DIR" && pwd)"
mkdir -p "$LOG_DIR"
VERSION="$(python3 - "$MANIFEST" <<'PY'
import json, sys
print(json.load(open(sys.argv[1]))["version"])
PY
)"
image_of() {
  python3 - "$ROOT/packaging/targets/$1.toml" <<'PY'
import sys, tomllib
print(tomllib.load(open(sys.argv[1], "rb"))["base_image"])
PY
}
run_family() {
  local family="$1" target="$2" script="$3" pkg="$4" image
  if [ -n "$ONLY" ] && [ "$ONLY" != "$family" ]; then
    return 0
  fi
  image="$(image_of "$target")"
  [ -f "$PKG_DIR/$pkg" ] || { echo "check-release: missing package $PKG_DIR/$pkg" >&2; exit 1; }
  echo "== check $family: $pkg ($image) =="
  "${ENGINE[@]}" run --rm --network=host \
    -v "$ROOT:/repo:ro" -v "$PKG_DIR:/packages:ro" \
    "$image" bash "/repo/packaging/containers/check/$script" "/packages/$pkg" "$LINT" \
    2>&1 | tee "$LOG_DIR/$family.log"
  echo "== $family: PASS =="
}
run_family ubuntu pop-26.04 ubuntu.sh "cosmic-aerospace_${VERSION}_1_amd64.deb"
run_family arch arch arch.sh "cosmic-aerospace-${VERSION}-1-x86_64.pkg.tar.zst"
run_family fedora fedora fedora.sh "cosmic-aerospace-${VERSION}-1.fedora.x86_64.rpm"
run_family opensuse opensuse opensuse.sh "cosmic-aerospace-${VERSION}-1.opensuse.x86_64.rpm"
echo "check-release: all selected checks PASS"
