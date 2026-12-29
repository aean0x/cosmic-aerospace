#!/usr/bin/env bash
# Rootless Podman with project-local storage. On NixOS hosts where /run is nosuid
# the setuid newuidmap helper cannot elevate, so fall back to a single-id user
# namespace plus Podman's ignore_chown_errors; both modes stay rootless on the host.
set -euo pipefail
VM_HOME="${VM_HOME:-$HOME/vm/aerospace-test}"
STORAGE="${PODMAN_STORAGE:-$VM_HOME/containers/storage}"
HOST_UID="$(id -u)"
RUNTIME_BASE="${XDG_RUNTIME_DIR:-/run/user/$HOST_UID}"
RUNROOT="${PODMAN_RUNROOT:-$RUNTIME_BASE/containers}"
mkdir -p "$STORAGE" "$RUNROOT/tmp" "$RUNTIME_BASE/libpod/tmp"

if command -v podman >/dev/null 2>&1 && podman --root "$STORAGE" --runroot "$RUNROOT" info >/dev/null 2>&1; then
  exec podman --root "$STORAGE" --runroot "$RUNROOT" --tmpdir "$RUNROOT/tmp" "$@"
fi

PODMAN_REAL="$(readlink -f "$(command -v podman)")"
CRUN_REAL="${CRUN_BIN:-$(command -v crun 2>/dev/null || true)}"
if [ -z "$CRUN_REAL" ] || [ ! -x "$CRUN_REAL" ]; then
  CRUN_REAL="$(ls -d /nix/store/*-crun-*/bin/crun 2>/dev/null | head -n 1 || true)"
fi
[ -n "$CRUN_REAL" ] && [ -x "$CRUN_REAL" ] || { echo "podman.sh: cannot locate crun" >&2; exit 1; }
SYS_REAL="$(readlink -f /run/current-system 2>/dev/null || true)"
CRUN_WRAP="$VM_HOME/containers/bin/crun"
mkdir -p "$(dirname "$CRUN_WRAP")"
SED_REAL="$(readlink -f "$(command -v sed)")"
cat >"$CRUN_WRAP" <<WRAP
#!/bin/sh
REAL=$CRUN_REAL
SED=$SED_REAL
prev=""
for a in "\$@"; do
  if [ "\$prev" = "--bundle" ] && [ -f "\$a/config.json" ]; then
    "\$SED" -i 's/"gid=5"/"gid=0"/' "\$a/config.json"
  fi
  prev="\$a"
done
exec "\$REAL" "\$@"
WRAP
chmod +x "$CRUN_WRAP"
export PODMAN_STORAGE="$STORAGE" PODMAN_RUNROOT="$RUNROOT" PODMAN_REAL="$PODMAN_REAL" CRUN_WRAP SYS_REAL HOST_UID
exec unshare -Ur -m bash -c '
  set -e
  if [ -n "$SYS_REAL" ] && [ -d "$SYS_REAL/sw/bin" ]; then export PATH="$SYS_REAL/sw/bin:/bin"; fi
  mount --make-rprivate / 2>/dev/null || true
  if [ -n "$SYS_REAL" ] && [ -x "$SYS_REAL/sw/bin/mount" ]; then
    "$SYS_REAL/sw/bin/mount" -t tmpfs tmpfs /run
    "$SYS_REAL/sw/bin/mount" -t tmpfs tmpfs /root 2>/dev/null || true
    "$SYS_REAL/sw/bin/mkdir" -p /run/crun /run/lock /run/user/$HOST_UID/containers/tmp /run/user/$HOST_UID/libpod/tmp
    export XDG_RUNTIME_DIR=/run/user/$HOST_UID
  fi
  exec "$PODMAN_REAL" --root "$PODMAN_STORAGE" --runroot "$PODMAN_RUNROOT" \
    --tmpdir "$PODMAN_RUNROOT/tmp" --storage-driver=overlay \
    --storage-opt ignore_chown_errors=true --cgroup-manager=cgroupfs --runtime "$CRUN_WRAP" "$@"
' bash "$@"
