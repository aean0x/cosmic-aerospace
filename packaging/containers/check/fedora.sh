#!/usr/bin/env bash
set -euo pipefail
source /repo/packaging/containers/check/common.sh
PKG="${1:?package path}"
LINT="${2:-1}"
if is_single_id_userns; then
  # The single-ID userns cannot chown /etc/cups; register cups-filesystem DB-only.
  mkdir -p /tmp/cups-db
  dnf -y download --destdir=/tmp/cups-db cups-filesystem >/dev/null 2>&1 || true
  rpm -i --justdb --nodeps --noscripts /tmp/cups-db/*.rpm >/dev/null 2>&1 || true
  rm -rf /tmp/cups-db
fi
if [ "$LINT" = 1 ]; then
  dnf -y install --setopt=install_weak_deps=False rpmlint >/dev/null
fi
dnf -y install --setopt=install_weak_deps=False "$PKG" >/dev/null
if [ "$LINT" = 1 ]; then
  echo "== rpmlint =="
  rpmlint -r /repo/packaging/containers/check/rpmlintrc "$PKG"
  echo "rpmlint: PASS"
fi
check_ldd
