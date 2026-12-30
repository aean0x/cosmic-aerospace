#!/usr/bin/env bash
# Print the tag of the first GitHub release (including drafts) that contains an
# asset with the given name. Empty output means no asset was found.
set -euo pipefail
NAME="${1:?usage: find-release-asset.sh <asset-name>}"
if [ -n "${GITHUB_REPOSITORY:-}" ]; then
  REPO="$GITHUB_REPOSITORY"
else
  REPO="$(gh repo view --json nameWithOwner -q .nameWithOwner)"
fi
gh api "repos/$REPO/releases?per_page=100" --paginate \
  --jq ".[] | select(.assets[]?.name == \"$NAME\") | .tag_name" | head -n 1
