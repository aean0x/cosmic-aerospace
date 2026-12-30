#!/usr/bin/env bash
# A release tag must be v* and must point at a commit reachable from origin/main.
set -euo pipefail
TAG="${1:?usage: check-release-tag.sh <tag>}"
case "$TAG" in
  v*) ;;
  *) echo "release tag $TAG is not a v* tag" >&2; exit 1 ;;
esac
GIT_TERMINAL_PROMPT=0 git fetch --no-tags --quiet origin main
if ! git rev-parse -q --verify "refs/tags/$TAG^{commit}" >/dev/null 2>&1; then
  GIT_TERMINAL_PROMPT=0 git fetch --no-tags --quiet origin "refs/tags/$TAG:refs/tags/$TAG" || true
fi
COMMIT="$(git rev-parse -q --verify "refs/tags/$TAG^{commit}" || true)"
if [ -z "$COMMIT" ]; then
  echo "release tag $TAG does not exist on origin" >&2
  exit 1
fi
if ! git merge-base --is-ancestor "$COMMIT" origin/main; then
  echo "release tag $TAG ($COMMIT) does not point at a main commit" >&2
  exit 1
fi
echo "release tag $TAG points at main commit $COMMIT"
