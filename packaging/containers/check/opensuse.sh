#!/usr/bin/env bash
set -euo pipefail
source /repo/packaging/containers/check/common.sh
PKG="${1:?package path}"
LINT="${2:-1}"
zypper --non-interactive --gpg-auto-import-keys refresh >/dev/null
if is_single_id_userns; then
  # The single-ID userns cannot chown system-user-lp/dbus files; register DB-only.
  mkdir -p /tmp/users-db
  zypper --non-interactive --gpg-auto-import-keys --pkg-cache-dir /tmp/users-db download system-user-lp dbus-1-daemon >/dev/null 2>&1 || true
  rpm -i --justdb --nodeps --noscripts /tmp/users-db/*/*/*.rpm >/dev/null 2>&1 || true
  rm -rf /tmp/users-db
fi
if [ "$LINT" = 1 ]; then
  zypper --non-interactive --gpg-auto-import-keys install --no-recommends -y rpmlint >/dev/null
fi
zypper --non-interactive --gpg-auto-import-keys install --no-recommends -y --allow-unsigned-rpm "$PKG" >/dev/null
if [ "$LINT" = 1 ]; then
  echo "== rpmlint =="
  rpmlint -r /repo/packaging/containers/check/rpmlintrc \
    -r /repo/packaging/containers/check/rpmlintrc-opensuse "$PKG"
  echo "rpmlint: PASS"
fi
check_ldd
