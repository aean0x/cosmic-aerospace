#!/usr/bin/env bash
# Fetch and verify the current Pop!_OS COSMIC ISO. Stdout must be only the ISO path.
set -euo pipefail

POP_VERSION="${POP_VERSION:-26.04}"
POP_CHANNEL="${POP_CHANNEL:-generic}"
API_URL="${POP_ISO_API:-https://api.pop-os.org/builds/${POP_VERSION}/${POP_CHANNEL}?arch=amd64}"
[ -n "${VM_CACHE_DIR:-}" ] || { echo "fetch.sh: VM_CACHE_DIR is unset" >&2; exit 1; }
[ -n "${VM_HOME:-}" ] || { echo "fetch.sh: VM_HOME is unset" >&2; exit 1; }

mkdir -p "$VM_CACHE_DIR" "$VM_HOME/images/pop-cosmic"
meta_tmp=$(mktemp)
trap 'rm -f "$meta_tmp"' EXIT

curl -fsSL "$API_URL" -o "$meta_tmp"
url=$(jq -r '.url // empty' "$meta_tmp")
sha=$(jq -r '.sha_sum // empty' "$meta_tmp")
version=$(jq -r '.version // empty' "$meta_tmp")
build=$(jq -r '.build // empty' "$meta_tmp")
channel=$(jq -r '.channel // empty' "$meta_tmp")
size=$(jq -r '.size // 0' "$meta_tmp")
[ -n "$url" ] && [ -n "$sha" ] && [ -n "$version" ] || {
  echo "fetch.sh: incomplete API response from $API_URL" >&2
  exit 1
}
[[ "$url" == https://* ]] || { echo "fetch.sh: unexpected ISO URL: $url" >&2; exit 1; }

name=$(basename "${url%%\?*}")
target="$VM_CACHE_DIR/$name"
if [ -f "$target" ] && printf '%s  %s\n' "$sha" "$target" | sha256sum -c - >/dev/null 2>&1; then
  echo "fetch.sh: using verified cached $name" >&2
else
  part="$target.part"
  echo "fetch.sh: downloading $url" >&2
  curl -fL -C - --retry 3 --retry-delay 2 -o "$part" "$url" >&2
  printf '%s  %s\n' "$sha" "$part" | sha256sum -c - >&2
  mv -f "$part" "$target"
fi

jq -n \
  --arg version "$version" --arg url "$url" --arg sha256 "$sha" \
  --arg build "$build" --arg channel "$channel" --argjson bytes "$size" \
  --arg fetched_at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  '{version: $version, url: $url, sha256: $sha256, build: $build, channel: $channel, bytes: $bytes, fetched_at: $fetched_at}' \
  >"$VM_HOME/images/pop-cosmic/media.json"

printf '%s\n' "$target"
