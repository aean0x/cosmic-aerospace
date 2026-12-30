# COSMIC-convention build/install entry points for the Aerospace workspace.
set shell := ["bash", "-euo", "pipefail", "-c"]

rootdir := ""
prefix := "/usr"
target_dir := env("CARGO_TARGET_DIR", "target")

build:
    cargo build --release --locked --bins

install:
    python3 packaging/install_workspace.py --rootdir "{{rootdir}}" --prefix "{{prefix}}" --bin-dir "{{target_dir}}/release"

clean:
    cargo clean

package target="pop-26.04":
    scripts/distro-install/build.sh {{target}}

binaries:
    packaging/build-binaries.sh

cache-push:
    scripts/push-cache.sh

distro-gc:
    scripts/distro-test-env/distro-vm gc

distro-du:
    scripts/distro-test-env/distro-vm du

smoke image="pop-cosmic" package="":
    scripts/distro-test-env/smoke-aerospace.sh {{image}} {{package}}
