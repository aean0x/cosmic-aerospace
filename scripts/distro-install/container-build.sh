#!/usr/bin/env bash
# Build a pinned target builder image when it is absent from project-local Podman storage.
set -euo pipefail
SELF="$(readlink -f "${BASH_SOURCE[0]}")"
ROOT="$(cd "$(dirname "$SELF")/../.." && pwd)"
[ -n "${VM_HOME:-}" ] || export VM_HOME="$HOME/vm/aerospace-test"
PODMAN="$ROOT/scripts/distro-install/podman.sh"
TARGET="${1:?usage: container-build.sh <target-id>}"
TOML="$ROOT/packaging/targets/$TARGET.toml"
[ -f "$TOML" ] || { echo "container-build: missing $TOML" >&2; exit 1; }
IMAGE="$(python3 -c 'import sys,tomllib; print(tomllib.load(open(sys.argv[1],"rb"))["container_image"])' "$TOML")"
BASE="$(python3 -c 'import sys,tomllib; print(tomllib.load(open(sys.argv[1],"rb"))["base_image"])' "$TOML")"
if "$PODMAN" images --format '{{.Repository}}:{{.Tag}}' | grep -Fxq "$IMAGE"; then
  echo "container-build: $IMAGE already present"
  exit 0
fi
"$PODMAN" pull "$BASE"
NAME="dte-build-$(echo "$TARGET" | tr -cd 'A-Za-z0-9._-')"
"$PODMAN" rm -f "$NAME" >/dev/null 2>&1 || true
"$PODMAN" run --name "$NAME" --network=host --cgroups=disabled \
  -v "$ROOT/packaging/keys:/keys:ro" \
  -v "$ROOT/packaging/containers/$TARGET/setup.sh:/setup.sh:ro" \
  "$BASE" bash /setup.sh
"$PODMAN" commit "$NAME" "$IMAGE" >/dev/null
"$PODMAN" rm -f "$NAME" >/dev/null
echo "container-build: built $IMAGE"
