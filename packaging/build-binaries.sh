#!/usr/bin/env bash
# Compile the patched aerospace-src tree once in the pinned glibc 2.43 container,
# stage the portable /usr/lib/aerospace tree, upload a draft release asset, and
# write packaging/release-manifest.json.
set -euo pipefail
ROOT="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/.." && pwd)"
VM_HOME="${VM_HOME:-$HOME/vm/aerospace-test}"
OUT_DIR="${AEROSPACE_RELEASE_OUT:-$VM_HOME/release}"
PODMAN="$ROOT/scripts/distro-install/podman.sh"
VERSION=""
RELEASE_TAG=""
NO_UPLOAD=0
ALLOW_DIRTY=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --version) VERSION="${2:?--version needs a value}"; shift 2 ;;
    --release-tag) RELEASE_TAG="${2:?--release-tag needs a value}"; shift 2 ;;
    --no-upload) NO_UPLOAD=1; shift ;;
    --allow-dirty) ALLOW_DIRTY=1; shift ;;
    -h|--help)
      echo "usage: packaging/build-binaries.sh [--version V] [--release-tag TAG] [--no-upload] [--allow-dirty]"
      exit 0 ;;
    *) echo "build-binaries: unknown argument $1" >&2; exit 2 ;;
  esac
done

if [ -z "$VERSION" ]; then
  VERSION="$(python3 - "$ROOT/packaging/manifest.toml" <<'PY'
import sys, tomllib
print(tomllib.load(open(sys.argv[1], "rb")).get("package_version", "0.1.0"))
PY
)"
fi
RELEASE_TAG="${RELEASE_TAG:-v$VERSION}"
if [ "$ALLOW_DIRTY" -ne 1 ] && [ -n "$(git -C "$ROOT" status --porcelain --untracked-files=no)" ]; then
  echo "build-binaries: working tree is not clean; commit first or pass --allow-dirty" >&2
  exit 1
fi
SOURCE_COMMIT="$(git -C "$ROOT" rev-parse HEAD)"
COSMIC_VERSION="$(python3 - "$ROOT/packaging/patches.toml" <<'PY'
import sys, tomllib
for c in tomllib.load(open(sys.argv[1], "rb"))["components"]:
    if c["name"] == "cosmic-comp":
        print(c["version"])
        break
PY
)"
mapfile -t RECIPE < <(python3 - "$ROOT/packaging/release-builder.toml" <<'PY'
import sys, tomllib
d = tomllib.load(open(sys.argv[1], "rb"))
print(d["base_image"])
print(d["container_image"])
print(d["glibc"])
print(d["setup"])
print(d.get("rust", ""))
PY
)
BASE_IMAGE="${RECIPE[0]}"
IMAGE="${RECIPE[1]}"
GLIBC="${RECIPE[2]}"
SETUP="${RECIPE[3]}"
RUST_VERSION="${RECIPE[4]}"

mkdir -p "$OUT_DIR"/{target,work,dist,cargo,stage}
mkdir -p "$OUT_DIR/target/tmp"

echo "build-binaries: resolving aerospace-src NAR hash"
SRC_OUT="$(nix --extra-experimental-features 'nix-command flakes' build "$ROOT#aerospace-src" --no-link --print-out-paths)"
printf '%s\n' "$SRC_OUT" >"$OUT_DIR/source-path.txt"
SRC_NAR_SRI="$(nix --extra-experimental-features 'nix-command flakes' hash path --format sri "$SRC_OUT")"
SRC_NAR_NIX32="$(nix --extra-experimental-features 'nix-command flakes' hash path --format nix32 "$SRC_OUT")"
TARBALL_NAME="aerospace-${VERSION}-${SRC_NAR_NIX32}-x86_64.tar.zst"
TARBALL="$OUT_DIR/dist/$TARBALL_NAME"
REUSED_FROM=""
SHA=""

verify_tarball() {
  local file="$1"
  local sidecar="$file.sha256"
  local actual expected
  [ -f "$file" ] || return 1
  actual="$(sha256sum "$file" | awk '{print $1}')"
  if [ -f "$sidecar" ]; then
    expected="$(awk '{print $1}' "$sidecar")"
    if [ "$expected" != "$actual" ]; then
      echo "build-binaries: sha256 mismatch for reused tarball $file" >&2
      return 2
    fi
  else
    printf '%s  %s\n' "$actual" "$(basename "$file")" >"$sidecar"
  fi
  SHA="$actual"
}

if [ -f "$TARBALL" ]; then
  if ! verify_tarball "$TARBALL"; then
    echo "build-binaries: refusing to reuse invalid local tarball $TARBALL" >&2
    exit 1
  fi
  REUSED_FROM="local $TARBALL"
fi

if [ -z "$REUSED_FROM" ] && command -v gh >/dev/null 2>&1; then
  if source_tag="$(cd "$ROOT" && packaging/find-release-asset.sh "$TARBALL_NAME" 2>/dev/null)" \
    && [ -n "$source_tag" ]; then
    echo "build-binaries: found $TARBALL_NAME in release $source_tag"
    rm -f "$TARBALL" "$TARBALL.sha256"
    if ! (cd "$ROOT" && gh release download "$source_tag" \
      --pattern "$TARBALL_NAME" --dir "$OUT_DIR/dist") >/dev/null 2>&1; then
      echo "build-binaries: failed to download $TARBALL_NAME from $source_tag" >&2
      exit 1
    fi
    (cd "$ROOT" && gh release download "$source_tag" \
      --pattern "$TARBALL_NAME.sha256" --dir "$OUT_DIR/dist") >/dev/null 2>&1 || true
    if ! verify_tarball "$TARBALL"; then
      echo "build-binaries: downloaded tarball $TARBALL_NAME failed verification" >&2
      exit 1
    fi
    REUSED_FROM="release $source_tag"
  fi
fi

if [ -z "$REUSED_FROM" ]; then
  if ! "$PODMAN" images --format '{{.Repository}}:{{.Tag}}' | grep -Fxq "$IMAGE"; then
    "$PODMAN" pull "$BASE_IMAGE"
    NAME="aero-release-builder-setup"
    "$PODMAN" rm -f "$NAME" >/dev/null 2>&1 || true
    "$PODMAN" run --name "$NAME" --network=host --cgroups=disabled \
      -v "$ROOT/packaging/containers/release/setup.sh:/setup.sh:ro" \
      -v "$ROOT/packaging/keys:/keys:ro" \
      "$BASE_IMAGE" bash /setup.sh
    "$PODMAN" commit "$NAME" "$IMAGE" >/dev/null
    "$PODMAN" rm -f "$NAME" >/dev/null
  fi

  echo "build-binaries: compiling in $IMAGE (glibc $GLIBC baseline)"
  "$PODMAN" run --rm --network=host --cgroups=disabled \
    -v "$ROOT:/repo:ro" \
    -v "$SRC_OUT:/src:ro" \
    -v "$OUT_DIR/cargo:/cargo" \
    -v "$OUT_DIR/target:/target" \
    -v "$OUT_DIR/work:/work" \
    -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e CARGO_INCREMENTAL=0 \
    -e SRC=/src -e REPO=/repo -e TMPDIR=/target/tmp \
    "$IMAGE" python3 /repo/packaging/build_inside.py 2>&1 | tee "$OUT_DIR/build.log"

  echo "build-binaries: staging release tree"
  rm -rf "$OUT_DIR/stage"
  python3 "$ROOT/packaging/build.py" stage \
    --src "$SRC_OUT" --bin-dir "$OUT_DIR/target/release" --stage "$OUT_DIR/stage" \
    --version "$VERSION" --libs "$OUT_DIR/target/aerospace-libs"

  rm -f "$TARBALL" "$TARBALL.sha256"
  BUILD_EPOCH="$(date +%s)"
  tar --sort=name --mtime="@$BUILD_EPOCH" --owner=0 --group=0 --numeric-owner \
    -C "$OUT_DIR/stage" -cf - . | zstd -T0 -10 -q -o "$TARBALL"
  SHA="$(sha256sum "$TARBALL" | awk '{print $1}')"
  printf '%s  %s\n' "$SHA" "$TARBALL_NAME" >"$TARBALL.sha256"
else
  echo "build-binaries: skipping compile; reusing $TARBALL_NAME from $REUSED_FROM"
fi

MANIFEST="$ROOT/packaging/release-manifest.json"
python3 - "$MANIFEST" "$VERSION" "$COSMIC_VERSION" "$SOURCE_COMMIT" "$TARBALL_NAME" "$SHA" \
  "$GLIBC" "$RUST_VERSION" "$SRC_NAR_SRI" "$SRC_NAR_NIX32" <<'PY'
import json, sys, time
path, version, cosmic, commit, tarball, sha, glibc, rust, nar_sri, nar_nix32 = sys.argv[1:]
manifest = {
    "version": version,
    "cosmic_version": cosmic,
    "source_commit": commit,
    "aerospace_src_nar_hash": nar_sri,
    "aerospace_src_nar_hash_nix32": nar_nix32,
    "tarball": tarball,
    "sha256": sha,
    "glibc_baseline": glibc,
    "rust_version": rust,
    "built_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
}
open(path, "w").write(json.dumps(manifest, indent=2) + "\n")
PY

if [ "$NO_UPLOAD" -ne 1 ]; then
  command -v gh >/dev/null || { echo "build-binaries: gh is required to upload" >&2; exit 1; }
  if git -C "$ROOT" ls-remote --tags origin "refs/tags/$RELEASE_TAG" | grep -q .; then
    echo "build-binaries: refusing to upload to existing tag $RELEASE_TAG" >&2
    exit 1
  fi
  if (cd "$ROOT" && gh release view "$RELEASE_TAG") >/dev/null 2>&1; then
    is_draft="$(cd "$ROOT" && gh release view "$RELEASE_TAG" --json isDraft --jq .isDraft)"
    if [ "$is_draft" != "true" ]; then
      echo "build-binaries: release $RELEASE_TAG is not a draft; refusing to upload" >&2
      exit 1
    fi
  else
    (cd "$ROOT" && gh release create "$RELEASE_TAG" --draft --target "$SOURCE_COMMIT" \
      --title "$RELEASE_TAG" \
      --notes "Draft release for COSMIC Aerospace $VERSION (portable binaries built on the build host).")
  fi
  (cd "$ROOT" && gh release upload "$RELEASE_TAG" "$TARBALL" "$TARBALL.sha256" --clobber)
  echo "build-binaries: uploaded draft release $RELEASE_TAG"
fi

echo "build-binaries: tarball $TARBALL"
echo "build-binaries: sha256 $SHA"
echo "build-binaries: manifest $MANIFEST"
