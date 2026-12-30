---
name: cosmic-rebase
description: "Use to move COSMIC Aerospace to a new COSMIC Epoch: update Nix and packaging version/source/hash pins, reconcile patches and upstream.md, rebuild, smoke all four distros, and land the change."
---

# COSMIC Epoch rebase

## Order of work

1. Branch from `origin/dev`; feature PRs target `dev` and must be up to date with `dev` before merging (auto-merge rebases; the building lane re-tests after a rebase). The owner fast-forwards `main` from `dev` only with OK (`git push origin <dev-sha>:main`); releases/tags are cut from `main` only. Record old and new COSMIC Epoch tags and upstream release notes.
2. Update the Nix pin: `flake.nix` nixpkgs URL/rev and description (`epoch-<version>`); update `flake.lock` (`nix flake update nixpkgs`); confirm `pkgs.cosmic-comp.version`; update the minimum-version assertion in `nix/modules/nixos.nix`, the expected `cosmic_comp_version` in `nix/checks/multi-host-eval.nix`, and any renamed overlay attributes.
3. Update packaging pins: `packaging/patches.toml` component `version` and `source` URLs for `cosmic-comp`, `cosmic-panel`, `cosmic-workspaces-epoch`, `cosmic-applets`, `cosmic-settings`, `cosmic-files`; refresh every tarball hash in `packaging/sha256sums.json` (the packager verifies these and fails on mismatch); update `packaging/manifest.toml` if the workspace package set changes; update `packaging/targets/*.toml` runtime deps, target compatibility patches, and pinned base-image digests as needed.
4. Update Rust/vendor state: refresh `Cargo.lock` (or upstream component `Cargo.lock`s) and build in each target container so `cargo fetch --locked` refreshes the shared cache. Update Nix hashes that change (`cargoHash` in `nix/pkgs/aero-applets.nix`, asset hashes under `nix/lib`/`nix/pkgs` if touched); never hand-edit a hash without a build error proving the replacement. If a vendored crate's source changes, verify `nix/lib/iced-patch.nix` and the libcosmic helper still find their crate directories.
5. Reconcile patches in `patches/` with `packaging/patches.toml` and `upstream.md` (below).
6. Rebuild and smoke on the build host only (below), then update `upstream.md` and any support/version docs, commit with the repo author, and open/stack the PR.

## Patch reconciliation

`packaging/patches.toml` is the single source of truth: `packaging/build_inside.py` applies direct `patches` and the union of `vendored` patches, and `nix/overlays.nix` reads the same lists. Never hardcode a patch list or `hideHeaderbarPatch` in Nix.

- Direction patches: drop any patch that upstream merged (delete the file, remove its list entry, remove its row and counts from `upstream.md`); re-diff every failing hunk against the new source and verify each file applies cleanly in order. Use `.omp/skills/nix-cosmic-comp-patch-series-regen/SKILL.md` for sequential `cosmic-comp` series edits and regeneration.
- Vendored `libcosmic` patches in `cosmic-settings`/`cosmic-files`: drive them through `vendoredPatches` and `patchVendoredLibcosmic`, not special-case variables. `cosmic-comp` vendored `smithay` uses `patchVendoredCrate "smithay"`.
- `cosmic-applets` and `aero-applets` vendored `iced` patches use `nix/lib/iced-patch.nix`: it patches the root `iced-0.14.0` workspace, copies `tiny_skia`/`wgpu`/`winit` sources into the per-crate `iced_tiny_skia`/`iced_wgpu`/`iced_winit` vendor directories Cargo actually builds, and resets `.cargo-checksum.json`. Do not replace this with a root-only patch.
- In `packaging`, vendored patches are applied once per Cargo git checkout after `cargo fetch`; reset cached checkouts before applying so a previous run cannot contaminate a rebuild.

## Rebase and conflict lessons

- Keep `main`'s newer patches when a stacked branch conflicts: add new entries such as `cosmic-comp/0029-…` and `cosmic-panel/0007-…` to `packaging/patches.toml` and keep the component-patch overlay; never resolve by taking only one side.
- New packaging files must be `git add`ed before `nix flake check --no-build`; otherwise Nix warns/errors that a path is not tracked by Git.
- Asset path rewrites must scan only asset roots (`usr/share/aerospace`, themes, icons, sounds, fonts). Binaries may legitimately contain `/nix/store` build-path constants; do not reject all binaries.
- Systemd user units: put `Environment=` under `[Service]`, never under `[Unit]`. `.path` units carry no `Environment=`; put it on the triggered service.
- `aerospace-config.sh` must export `XDG_CONFIG_HOME` before calling `gsettings` or other config tools.
- Packaging compatibility traps seen in the 1.12 stack: Arch needs the libdisplay-info 0.4 compatibility patch and target package names such as `seatd` and `dav1d`; Fedora/openSUSE builders need the DB-only user-package and `TMPDIR`/`libseat` workarounds; openSUSE keeps GPG checks on and uses a scoped `install --allow-unsigned-rpm` for the locally built RPM. Portable release builds bundle libdisplay-info 0.3 under `/usr/lib/aerospace/lib` with `$ORIGIN/../lib` RPATH on cosmic-comp; the tarball/deb/Arch keep mode 0644 while RPM config overrides it to 0755 for lint rules.
- Do not fork COSMIC or libcosmic. Keep the private `/usr/lib/aerospace/bin` install and stock `/usr/bin` session isolated; `cosmic-applets`/`cosmic-panel`/`cosmic-comp` changes stay in numbered overlays under `patches/`.

## Build and proof on the build host

Compile on the build host only (never an edit-only host):

```bash
bash scripts/proofread.sh
nix flake check --no-build
nix build .#aerospace-src
packaging/build-binaries.sh --no-upload
scripts/distro-install/build.sh all
packaging/check-release.sh
```

`aerospace-src` and the overlays read the same `packaging/patches.toml` and `packaging/sha256sums.json`; the release compile container is Ubuntu 26.04 (glibc 2.43, oldest supported baseline). Compare the staged tree and package sizes with the previous build. Read the build log; do not add host packages or use host root networking to fix a container failure. After a nix-pc deploy/build, push outputs with `scripts/push-cache.sh` (token from `CACHIX_AUTH_TOKEN` or `~/.config/cachix`).

Then smoke all four x86_64 families with the exact artifacts using `.omp/skills/distro-vm-testing/SKILL.md`:

```bash
scripts/distro-test-env/smoke-aerospace.sh pop-cosmic ~/vm/aerospace-test/release/packages/cosmic-aerospace_0.1.0_1_amd64.deb
scripts/distro-test-env/smoke-aerospace.sh arch ~/vm/aerospace-test/release/packages/cosmic-aerospace-0.1.0-1-x86_64.pkg.tar.zst
scripts/distro-test-env/smoke-aerospace.sh fedora ~/vm/aerospace-test/release/packages/cosmic-aerospace-0.1.0-1.fedora.x86_64.rpm
scripts/distro-test-env/smoke-aerospace.sh opensuse ~/vm/aerospace-test/release/packages/cosmic-aerospace-0.1.0-1.opensuse.x86_64.rpm
```

Each must pass the visual taskbar/start-orb pixel check, private-vs-stock session checks, clean uninstall (`packages.diff`/`paths.diff` empty), and `user-restore-ok`. Refresh pinned cloud-image checksums if an image rotated, and rebuild the baseline before rerunning smoke. Update `upstream.md` (patch counts, rows, highest-leverage asks) after patch changes; update the README support matrix only if supported families change. Commit as `aean <3682177+aean0x@users.noreply.github.com>`; use one PR per change and provide the smoke result paths and disk report.
