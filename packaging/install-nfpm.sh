#!/usr/bin/env bash
# Download the pinned static nfpm binary used by release packaging.
set -euo pipefail
DEST="${1:?usage: install-nfpm.sh <bin-dir>}"
VERSION=2.46.3
ARCHIVE="nfpm_${VERSION}_Linux_x86_64.tar.gz"
SHA256="9170d25ea056d7329def38134b2bcad98d02d221f8331610dcd619e84d28c565"
URL="https://github.com/goreleaser/nfpm/releases/download/v${VERSION}/${ARCHIVE}"
mkdir -p "$DEST"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
curl -fsSL "$URL" -o "$TMP/$ARCHIVE"
echo "$SHA256  $TMP/$ARCHIVE" | sha256sum -c -
tar -xzf "$TMP/$ARCHIVE" -C "$TMP" nfpm
install -m 0755 "$TMP/nfpm" "$DEST/nfpm"
"$DEST/nfpm" --version
