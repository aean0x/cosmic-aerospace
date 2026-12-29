#!/usr/bin/env bash
set -euo pipefail
[ -n "${VM_CACHE_DIR:-}" ] || { echo "fetch.sh: VM_CACHE_DIR is unset" >&2; exit 1; }
[ -n "${VM_HOME:-}" ] || { echo "fetch.sh: VM_HOME is unset" >&2; exit 1; }
snapshot="${OPENSUSE_SNAPSHOT:-20261227}"
url="${OPENSUSE_CLOUD_URL:-https://download.opensuse.org/tumbleweed/appliances/openSUSE-Tumbleweed-Minimal-VM.x86_64-1.0.0-Cloud-Snapshot${snapshot}.qcow2}"
expected="${OPENSUSE_CLOUD_SHA256:-06daeb6544083458f65399a98e87f4006f618e6658b225f052dd036ee8ab27a3}"
mkdir -p "$VM_CACHE_DIR" "$VM_HOME/images/opensuse"
target="$VM_CACHE_DIR/opensuse-cloud.qcow2"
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
jq -n --arg url "$url" --arg sha256 "$sha" --arg snapshot "$snapshot" --arg fetched_at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  '{snapshot: $snapshot, url: $url, sha256: $sha256, fetched_at: $fetched_at}' \
  >"$VM_HOME/images/opensuse/media.json"
printf '%s\n' "$target"
