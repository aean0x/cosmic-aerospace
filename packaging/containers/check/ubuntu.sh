#!/usr/bin/env bash
set -euo pipefail
source /repo/packaging/containers/check/common.sh
PKG="${1:?package path}"
LINT="${2:-1}"
export DEBIAN_FRONTEND=noninteractive
shim_chown_for_userns
cp /repo/packaging/keys/pop-archive-keyring.gpg /usr/share/keyrings/pop-archive-keyring.gpg
cat >/etc/apt/sources.list.d/pop-os.list <<'EOF'
deb [signed-by=/usr/share/keyrings/pop-archive-keyring.gpg] http://apt.pop-os.org/release resolute main
EOF
apt-get update -qq
if [ "$LINT" = 1 ]; then
  apt-get install -y --no-install-recommends lintian >/dev/null
fi
apt-get install -y --no-install-recommends --allow-unauthenticated "$PKG" >/dev/null
if [ "$LINT" = 1 ]; then
  echo "== lintian =="
  # Icon-theme aliases use relative symlinks with two parent hops; valid Debian
  # packaging, but lintian flags it as lengthy-symlink. Check every other tag.
  lintian --fail-on error --suppress-tags lengthy-symlink "$PKG"
  echo "lintian: PASS"
fi
check_ldd
