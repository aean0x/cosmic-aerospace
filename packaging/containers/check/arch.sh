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
  # .MTREE paths. Skip only fileownership and py_mtime (the MTREE reader).
  namcap --exclude fileownership,py_mtime "$PKG"
  echo "namcap: PASS"
fi
check_ldd
