#!/usr/bin/env bash
# Package release targets from packaging/release-manifest.json and its tarball.
# Compilation is retired to packaging/build-binaries.sh (one portable compile).
set -euo pipefail
SELF="$(readlink -f "${BASH_SOURCE[0]}")"
ROOT="$(cd "$(dirname "$SELF")/../.." && pwd)"
if ! command -v nfpm >/dev/null 2>&1 && [ -z "${DISTRO_TEST_ENV:-}" ]; then
  exec nix --extra-experimental-features 'nix-command flakes' develop "$ROOT#distro-test-env" \
    --command env DISTRO_TEST_ENV=1 "$SELF" "$@"
fi
TARGET="${1:?usage: build.sh <target|all>}"
VM_HOME="${VM_HOME:-$HOME/vm/aerospace-test}"
MANIFEST="${AEROSPACE_MANIFEST:-$ROOT/packaging/release-manifest.json}"
OUT="${AEROSPACE_PACKAGE_OUT:-$VM_HOME/release/packages}"
TARBALL="${AEROSPACE_TARBALL:-}"
if [ -z "$TARBALL" ]; then
  TARBALL="$VM_HOME/release/dist/$(python3 - "$MANIFEST" <<'PY'
import json, sys
print(json.load(open(sys.argv[1]))["tarball"])
PY
)"
fi
if [ "$TARGET" = all ]; then
  exec python3 "$ROOT/packaging/build.py" package-all \
    --manifest "$MANIFEST" --tarball "$TARBALL" --out "$OUT"
fi
exec python3 "$ROOT/packaging/build.py" package \
  --manifest "$MANIFEST" --tarball "$TARBALL" --target "$TARGET" --out "$OUT"
