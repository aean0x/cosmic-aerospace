#!/usr/bin/env bash
set -euo pipefail
source /repo/packaging/containers/check/common.sh
PKG="${1:?package path}"
LINT="${2:-1}"
if [ -f /etc/pacman.conf ]; then
  sed -i 's/^DownloadUser/#DownloadUser/; s/^#DisableSandboxSyscalls/DisableSandboxSyscalls/' /etc/pacman.conf
fi
pacman -Syu --noconfirm --needed >/dev/null
if [ "$LINT" = 1 ]; then
  pacman -S --noconfirm --needed namcap >/dev/null
fi
pacman -U --noconfirm "$PKG" >/dev/null
if [ "$LINT" = 1 ]; then
  echo "== namcap =="
  # nfpm's Arch packager writes uid/gid 0:0 but leaves uname/gname empty on
  # regular files (pacman installs root:root) and does not escape spaces in its
  # .MTREE paths. Exclude py_mtime (the MTREE reader; namcap's repeated
  # --exclude has a bug that re-enables earlier entries) and filter the known
  # fileownership false positives.
  namcap_log="$(mktemp)"
  if ! namcap --exclude py_mtime "$PKG" >"$namcap_log" 2>&1; then
    cat "$namcap_log"
    rm -f "$namcap_log"
    exit 1
  fi
  grep -v 'is owned by 0:0' "$namcap_log" || true
  rm -f "$namcap_log"
  echo "namcap: PASS"
fi
check_ldd
