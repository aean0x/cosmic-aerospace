---
name: distro-vm-testing
description: "Use when COSMIC Aerospace needs a real distro VM or cleanup: test Pop!_OS/Arch/Fedora/openSUSE x86_64 installs, session and user-unit behavior, package layout changes, or a new distro."
---

# Distro VM testing

Use a VM for a COSMIC Epoch rebase; session/greetd, systemd or user-unit changes; package layout or dependency changes; and new distros. Do **not** use a VM for routine releases: compile once on nix-pc with `packaging/build-binaries.sh` (Ubuntu 26.04 / glibc 2.43 container) and package with `scripts/distro-install/build.sh all` or CI. Scope is **x86_64 only**; never validate aarch64.

## Images and commands

Images: `pop-cosmic` (Pop!_OS 26.04), `arch`, `fedora` (45), `opensuse` (Tumbleweed). `distro-vm` re-execs into the `distro-test-env` Nix shell. State is under `$VM_HOME` (default `~/vm/aerospace-test`).

```bash
D=scripts/distro-test-env/distro-vm
$D <image> rebuild                 # fetch pinned image, build baseline (detached worker)
$D <image> up                      # boot overlay and wait for READY_CMD
$D <image> reset                   # discard overlay, efivars copy, known_hosts; boot clean
$D <image> run 'command'           # bash -lc as GUEST_USER; preserves exit status
$D <image> shot out.png            # QMP screendump -> PPM -> PNG (stdlib only)
$D <image> session show
$D <image> session set '<cmd>' '<ready-shell-test>'  # rewrite autologin, reboot
$D <image> collect outdir          # os-release, journal, units, sessions, processes, logs
$D <image> down|status|destroy
$D gc && $D du                     # prune caches; du fails above the 40 GiB cap
```

`image.conf` keys: `IMAGE_LABEL`, `DISK_GB`, `MEMORY_MB`, `VCPUS`, `GUEST_USER`, `READY_CMD`; Pop also uses `POP_VERSION` and `POP_CHANNEL`. `READY_CMD` must prove the running session, not just SSH (for stock images verify `/usr/bin/cosmic-comp` and `/usr/bin/cosmic-panel`; after install use the private binaries and `aero-start`/`aero-tasks`). `set-session.sh` is the image hook that writes the guest greeter/autologin config; `reset` removes the override.

Each image directory owns `fetch.sh`, `build.sh`, `image.conf`, and `set-session.sh`; core lifecycle stays in `distro-vm`/`lib.sh`. Pop has no unattended installer, so `build.sh` drives `distinst` from the live ISO; omit `--tz` and let firstboot set the timezone. Cloud images use NoCloud/cloud-init or firstboot to add the SSH key, sudo, user, and `~/.config/cosmic-initial-setup-done`. Build baselines only in `rebuild`; never boot the read-only base writable.

## Package and smoke loop

Build the portable binaries once, package without compiling, then smoke the exact artifact:

```bash
packaging/build-binaries.sh                   # one compile; draft release + release-manifest.json
scripts/distro-install/build.sh all           # packages from the manifest tarball
packaging/check-release.sh                    # lintian/rpmlint/namcap + per-family ldd containers
scripts/distro-test-env/smoke-aerospace.sh <image> <package-file> [outdir]
```

`build-binaries.sh` builds the `aerospace-src` flake output in project-local rootless Podman, keys the tarball by the `aerospace-src` NAR hash (skipping compile when a local or draft-release tarball exists), stages the `/usr/lib/aerospace` tree, and writes `packaging/release-manifest.json`. `build.py` verifies the tarball SHA-256 before nfpm packaging. Per-distro compile containers are retired; the release workflow finds and reuses the tarball already built for that hash and never runs cargo or nix builds. Feature PRs target `dev`, must be up to date with `dev` before merging (auto-merge rebases and the building lane re-tests), and only the owner fast-forwards `main` from `dev` with `git push origin <dev-sha>:main`; releases publish only `v*` tags that point at `main` commits.

`smoke-aerospace.sh` resets the VM, installs with the family's package manager (`dpkg`/apt, `pacman`, `dnf`, `zypper`), launches `/usr/lib/aerospace/bin/cosmic-aerospace-session`, verifies private comp/panel and app activation, records `aerospace-session.png`, launches private Files and Settings, switches to stock `start-cosmic`, records `stock-clean.png`, restores user state, uninstalls, and diffs package/path lists against baseline. It must end with `PASS`, empty `packages.diff` and `paths.diff`, `user-restore-ok`, and `visual: PASS` in `aerospace-visual.txt`.

### Visual proof

`check-aerospace-shot.py` decodes the PNG with stdlib only and fails on a blank/flat screen, a missing/flat bottom taskbar band (column/row luminance variance), or a flat start-orb region. The smoke captures the bare `aerospace-session.png` after the session is ready and before app windows open; tune thresholds against the new bare captures, never by skipping the check. QMP screenshots use headless QXL; never open a host window or touch the live desktop.

### Checksum and signature pinning

- `packaging/sha256sums.json` pins every upstream source tarball; `packaging/build.py` fails on mismatch. Cloud images pin SHA-256 in each `images/<image>/fetch.sh` (`ARCH_CLOUD_SHA256`, `FEDORA_CLOUD_SHA256`, `OPENSUSE_CLOUD_SHA256`); Pop verifies the checksum returned by the Pop build API. Record URL/hash in `media.json`/`provenance.json`.
- openSUSE writer/image setup must use `zypper --gpg-auto-import-keys` and keep signature checks on; never add `--no-gpg-checks`. A locally built unsigned RPM is installed only with a scoped `zypper install --allow-unsigned-rpm <file>` in the smoke test. `zypper --allow-unsigned-rpm` is an `install` subcommand option.
- Arch's `latest` cloud image rotates: a fetch mismatch means update the `ARCH_CLOUD_SHA256` pin (and media metadata), never disable verification. openSUSE uses a pinned snapshot URL and checksum.

## Gotchas

- **First-login accessibility dialog:** COSMIC's initial setup/a11y wizard covers the desktop on a fresh user. Every image writes `~/.config/cosmic-initial-setup-done` for `tester`; if a screenshot shows the wizard, fix the image hook rather than clicking through.
- **openSUSE stock dark frame:** OSS COSMIC 1.7 logs EGL driver warnings under headless QEMU and can capture a dark/black `stock-clean.png` even with stock `cosmic-comp`/`cosmic-panel` running. Wait a settle period, then verify stock `/usr/bin` processes, no Aerospace processes, and clean uninstall; document the limitation instead of treating it as an install failure.
- **Arch image checksum rotation:** see pinning above; also the rolling Arch builder needs the target-specific `libdisplay-info` 0.4 compatibility patch and package names `seatd`/`dav1d` (not `libseat`/`libdav1d`).
- **Builder single-ID namespace traps:** Fedora's `cups-filesystem` and openSUSE's `system-user-lp`/`dbus-1-daemon` trigger chown failures; register those RPM DB entries without unpacking and install the rest normally. Fedora uses `TMPDIR=/target/tmp` to avoid GCC temp-file failures; openSUSE supplies a `libseat.pc` shim because only `libseat1` is shipped. Do not rework these into host changes.
- **aarch64 emulation orphans:** do not run `qemu-system-aarch64`, binfmt, or cross-arch emulation. It is out of scope and leaves orphaned emulator processes; clean only QEMU processes this harness started.
- **Package manager cleanup:** Arch `pacman -Rns` can remove baseline dependency packages; remove `cosmic-aerospace` with `pacman -R`, then remove only newly added dependency names before diffing. RPM smoke removes only packages absent from baseline. `readlink -f /proc/<pid>/exe` must resolve to `/usr/lib/aerospace/bin` for private processes.

## Cleanup procedure

Run after the proof is saved, without rebooting or touching the live desktop/display-manager:

1. Stop VMs (`$D <image> down` for each) and prune project-local Podman: stopped containers, dangling images, build cache, and the release-builder/check images (`scripts/distro-install/podman.sh image prune -a -f`); they rebuild from the repo.
2. Keep small smoke logs and PNG proofs under `$VM_HOME/results/` (archive if over 50 MB). Delete `$VM_HOME/{cache,images,instances,packaging,containers,build,locks,shots,ssh}` and stray root proof files after moving the proof PNG into `results/`.
3. Remove stale worktrees for merged `feat/distro-*` and `feat/distro-test-env` branches (`git worktree remove`/`git worktree prune`), but keep the main/current lane checkout usable and do not discard its untracked files.
4. Run `nix-collect-garbage` for user profiles. Keep the newest 5 system generations: `nix-env --delete-generations +5 --profile /nix/var/nix/profiles/system`, then `nix-store --gc`. Do not run switch-to-configuration, rebuild boot entries, or reboot.
5. Fast-forward/update the main checkout used by the wake hook (`git -C <main-checkout> pull --ff-only`; if stale local history blocks it, preserve untracked files and move main to `origin/main` only after inspecting divergence).
6. Report `df -h /` before and after. Budget: total test/build footprint must stay below 40 GiB; compressed bases plus shared cargo cache made the four-family phase ~24 GiB before cleanup.
