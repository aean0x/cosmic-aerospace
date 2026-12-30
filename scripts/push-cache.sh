#!/usr/bin/env bash
# Push the COSMIC Aerospace Nix outputs to the public Cachix cache.
# Token comes from CACHIX_AUTH_TOKEN or ~/.config/cachix; never commit it.
set -euo pipefail
ROOT="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/.." && pwd)"
CACHE="${CACHIX_CACHE:-cosmic-aerospace}"
if ! command -v cachix >/dev/null 2>&1; then
  echo "push-cache: cachix is not installed" >&2
  exit 1
fi
if [ -z "${CACHIX_AUTH_TOKEN:-}" ] && [ ! -f "$HOME/.config/cachix/cachix.dhall" ]; then
  echo "push-cache: set CACHIX_AUTH_TOKEN or configure ~/.config/cachix" >&2
  exit 1
fi
mapfile -t OUTPUTS < <(
  nix --extra-experimental-features 'nix-command flakes' build \
    "$ROOT#aero-applets" "$ROOT#aero-glass-assets" "$ROOT#atp-assets" \
    "$ROOT#openxplorer" "$ROOT#cosmic-comp" "$ROOT#cosmic-panel" \
    "$ROOT#cosmic-workspaces-epoch" "$ROOT#cosmic-settings" \
    "$ROOT#cosmic-files" "$ROOT#aerospace-src" \
    --no-link --print-out-paths
)
cachix push "$CACHE" "${OUTPUTS[@]}"
echo "push-cache: pushed ${#OUTPUTS[@]} outputs to $CACHE"
