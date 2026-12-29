#!/usr/bin/env bash
set -euo pipefail
SELF="$(readlink -f "${BASH_SOURCE[0]}")"
ROOT="$(cd "$(dirname "$SELF")/../.." && pwd)"
if [ -z "${DISTRO_TEST_ENV:-}" ]; then
  exec nix --extra-experimental-features 'nix-command flakes' develop "$ROOT#distro-test-env" \
    --command env DISTRO_TEST_ENV=1 "$SELF" "$@"
fi
exec python3 "$ROOT/packaging/build.py" "$@"
