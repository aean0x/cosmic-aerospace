#!/usr/bin/env bash
# Sign release packages with the repository release GPG key.
# Secret: RELEASE_GPG_PRIVATE_KEY (ASCII-armored private key); optional
# RELEASE_GPG_PASSPHRASE, optional RELEASE_GPG_KEY_ID.
set -euo pipefail
DIR="${1:?usage: sign-packages.sh <package-dir>}"
if [ -z "${RELEASE_GPG_PRIVATE_KEY:-}" ]; then
  echo "sign-packages: RELEASE_GPG_PRIVATE_KEY is not set" >&2
  exit 1
fi
umask 077
TMP="$(mktemp -d)"
cleanup() {
  if [ -d "${GNUPGHOME:-}" ]; then
    gpgconf --homedir "$GNUPGHOME" --kill gpg-agent >/dev/null 2>&1 || true
  fi
  rm -rf "$TMP"
}
trap cleanup EXIT
export GNUPGHOME="$TMP/gnupg"
mkdir -m 0700 "$GNUPGHOME"
printf '%s' "$RELEASE_GPG_PRIVATE_KEY" | gpg --batch --import
if [ -n "${RELEASE_GPG_KEY_ID:-}" ]; then
  KEYID="$RELEASE_GPG_KEY_ID"
else
  KEYID="$(gpg --batch --list-secret-keys --with-colons | awk -F: '$1 == "fpr" { print $10; exit }')"
fi
[ -n "$KEYID" ] || { echo "sign-packages: no secret key found after import" >&2; exit 1; }
SIGN_ARGS=(--batch --yes --detach-sign --local-user "$KEYID")
if [ -n "${RELEASE_GPG_PASSPHRASE:-}" ]; then
  printf '%s' "$RELEASE_GPG_PASSPHRASE" >"$TMP/passphrase"
  chmod 600 "$TMP/passphrase"
  SIGN_ARGS+=(--pinentry-mode loopback --passphrase-file "$TMP/passphrase")
fi
count=0
for pkg in "$DIR"/*.deb "$DIR"/*.rpm; do
  [ -f "$pkg" ] || continue
  gpg "${SIGN_ARGS[@]}" --armor --output "$pkg.asc" "$pkg"
  gpg --batch --verify "$pkg.asc" "$pkg" >/dev/null 2>&1
  count=$((count + 1))
  echo "signed: $pkg.asc"
done
for pkg in "$DIR"/*.pkg.tar.zst; do
  [ -f "$pkg" ] || continue
  gpg "${SIGN_ARGS[@]}" --output "$pkg.sig" "$pkg"
  gpg --batch --verify "$pkg.sig" "$pkg" >/dev/null 2>&1
  count=$((count + 1))
  echo "signed: $pkg.sig"
done
[ "$count" -gt 0 ] || { echo "sign-packages: no packages found in $DIR" >&2; exit 1; }
echo "sign-packages: signed $count packages"
