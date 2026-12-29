#!/usr/bin/env bash
set -euo pipefail
[ -n "${VM_CACHE_DIR:-}" ] || { echo "fetch.sh: VM_CACHE_DIR is unset" >&2; exit 1; }
[ -n "${VM_HOME:-}" ] || { echo "fetch.sh: VM_HOME is unset" >&2; exit 1; }
snapshot="${OPENSUSE_SNAPSHOT:-20261227}"
url="${OPENSUSE_CLOUD_URL:-https://download.opensuse.org/tumbleweed/appliances/openSUSE-Tumbleweed-Minimal-VM.x86_64-1.0.0-Cloud-Snapshot${snapshot}.qcow2}"
mkdir -p "$VM_CACHE_DIR" "$VM_HOME/images/opensuse"
target="$VM_CACHE_DIR/opensuse-cloud.qcow2"
if [ ! -s "$target" ]; then
  part="$target.part"
  echo "fetch.sh: downloading $url" >&2
  curl -fL --retry 3 --retry-delay 2 -o "$part" "$url" >&2
  mv -f "$part" "$target"
fi
sha=$(sha256sum "$target" | awk '{print $1}')
jq -n --arg url "$url" --arg sha256 "$sha" --arg fetched_at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  '{snapshot: "20261227", url: $url, sha256: $sha256, fetched_at: $fetched_at}' \
  >"$VM_HOME/images/opensuse/media.json"
printf '%s\n' "$target"
