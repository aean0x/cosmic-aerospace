#!/usr/bin/env bash
# Fetch the rolling Arch cloud image. Stdout must be only the image path.
set -euo pipefail
[ -n "${VM_CACHE_DIR:-}" ] || { echo "fetch.sh: VM_CACHE_DIR is unset" >&2; exit 1; }
[ -n "${VM_HOME:-}" ] || { echo "fetch.sh: VM_HOME is unset" >&2; exit 1; }
url="${ARCH_CLOUD_URL:-https://geo.mirror.pkgbuild.com/images/latest/Arch-Linux-x86_64-cloudimg.qcow2}"
expected="${ARCH_CLOUD_SHA256:-3de1de012f79d1a1f7b06be245563f37074f02502361016419e3dcb35e64cb29}"
mkdir -p "$VM_CACHE_DIR" "$VM_HOME/images/arch"
target="$VM_CACHE_DIR/arch-cloud.qcow2"
if [ ! -s "$target" ]; then
  part="$target.part"
  echo "fetch.sh: downloading $url" >&2
  curl -fL --retry 3 --retry-delay 2 -o "$part" "$url" >&2
  mv -f "$part" "$target"
fi
sha=$(sha256sum "$target" | awk '{print $1}')
if [ "$sha" != "$expected" ]; then
  rm -f "$target"
  echo "fetch.sh: sha256 mismatch for $url: expected $expected, got $sha" >&2
  exit 1
fi
jq -n --arg url "$url" --arg sha256 "$sha" --arg fetched_at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  '{version: "rolling", url: $url, sha256: $sha256, fetched_at: $fetched_at}' \
  >"$VM_HOME/images/arch/media.json"
printf '%s\n' "$target"
