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
# Prefer the aerospace outputs in the deployed system closure so the cache
# contains exactly the outputs a deploy switch used. Fall back to the flake
# outputs when there is no deployed system (or none of its outputs are aerospace).
AEROSPACE_RE='^/nix/store/[0-9a-z]+-(aero-applets|aerospace-applets|aerospace-glass-assets|aerospace-atp-assets|openxplorer-native|cosmic-comp|cosmic-panel|cosmic-workspaces-epoch|cosmic-settings|cosmic-files|aerospace-src)-[0-9]'
OUTPUTS=()
if [ -e /run/current-system ]; then
  mapfile -t OUTPUTS < <(
    nix --extra-experimental-features 'nix-command flakes' path-info -r /run/current-system 2>/dev/null \
      | grep -E "$AEROSPACE_RE" || true
  )
fi
if [ "${#OUTPUTS[@]}" -eq 0 ]; then
  OUT_LOG="$(mktemp)"
  if ! OUTPUTS_TEXT="$(nix --extra-experimental-features 'nix-command flakes' build \
    "$ROOT#aero-applets" "$ROOT#aero-glass-assets" "$ROOT#atp-assets" \
    "$ROOT#openxplorer" "$ROOT#cosmic-comp" "$ROOT#cosmic-panel" \
    "$ROOT#cosmic-workspaces-epoch" "$ROOT#cosmic-settings" \
    "$ROOT#cosmic-files" "$ROOT#aerospace-src" \
    --no-link --print-out-paths 2>"$OUT_LOG")"; then
    cat "$OUT_LOG" >&2
    rm -f "$OUT_LOG"
    exit 1
  fi
  cat "$OUT_LOG" >&2
  rm -f "$OUT_LOG"
  mapfile -t OUTPUTS <<<"$OUTPUTS_TEXT"
fi
set +e
push_out="$(nix --extra-experimental-features 'nix-command flakes' run nixpkgs#cachix -- \
  push "$CACHE" "${OUTPUTS[@]}" 2>&1)"
rc=$?
set -e
if [ "$rc" -ne 0 ]; then
  if printf '%s\n' "$push_out" | grep -Eqi 'doesn.t exist|does not exist|not authorized|unauthorized'; then
    echo "push-cache: Cachix cache $CACHE does not exist or the token lacks access; create it at https://app.cachix.org/cache/$CACHE; skipping push"
    exit 0
  fi
  printf '%s\n' "$push_out" >&2
  exit "$rc"
fi
printf '%s\n' "$push_out"
echo "push-cache: pushed ${#OUTPUTS[@]} outputs to $CACHE"
