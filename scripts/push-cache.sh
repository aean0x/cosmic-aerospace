#!/usr/bin/env bash
# Push the COSMIC Aerospace Nix outputs to the public Cachix cache.
# Uses `nix run nixpkgs#cachix`; token comes from CACHIX_AUTH_TOKEN or
# ~/.config/cachix/cachix.dhall and is never committed.
set -euo pipefail
ROOT="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/.." && pwd)"
CACHE="${CACHIX_CACHE:-cosmic-aerospace}"
if [ -z "${CACHIX_AUTH_TOKEN:-}" ] && [ ! -f "$HOME/.config/cachix/cachix.dhall" ]; then
  echo "push-cache: no Cachix auth token configured; skipping push to $CACHE"
  exit 0
fi
set +e
preflight="$(nix --extra-experimental-features 'nix-command flakes' run nixpkgs#cachix -- push "$CACHE" 2>&1)"
rc=$?
set -e
if [ "$rc" -ne 0 ]; then
  if printf '%s\n' "$preflight" | grep -Eqi 'doesn.t exist|does not exist|not authorized'; then
    echo "push-cache: Cachix cache $CACHE does not exist or the token lacks access; create it at https://app.cachix.org/cache/$CACHE; skipping push"
    exit 0
  fi
  printf '%s\n' "$preflight" >&2
  exit "$rc"
fi
mapfile -t OUTPUTS < <(
  nix --extra-experimental-features 'nix-command flakes' build \
    "$ROOT#aero-applets" "$ROOT#aero-glass-assets" "$ROOT#atp-assets" \
    "$ROOT#openxplorer" "$ROOT#cosmic-comp" "$ROOT#cosmic-panel" \
    "$ROOT#cosmic-workspaces-epoch" "$ROOT#cosmic-settings" \
    "$ROOT#cosmic-files" "$ROOT#aerospace-src" \
    --no-link --print-out-paths
)
nix --extra-experimental-features 'nix-command flakes' run nixpkgs#cachix -- \
  push "$CACHE" "${OUTPUTS[@]}"
echo "push-cache: pushed ${#OUTPUTS[@]} outputs to $CACHE"
