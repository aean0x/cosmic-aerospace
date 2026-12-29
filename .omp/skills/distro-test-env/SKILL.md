---
name: distro-test-env
description: "Build, reset, drive, and inspect disposable headless QEMU VMs of other distributions (Pop!_OS COSMIC baseline) to test COSMIC Aerospace installs, with snapshots, SSH, screenshots, and log collection."
---

# Disposable distro test environment

Use for testing COSMIC Aerospace installs on non-NixOS distributions. Each image is a real KVM guest with headless graphical output, an immutable fresh-install baseline, and a qcow2 overlay that resets in seconds. The VM tier proves the graphical COSMIC session; keep image definitions free of VM-only assumptions so a future lightweight container tier can reuse their package/session facts for fast non-graphical checks.

## Design

Use rootless `qemu-system-x86_64` from a Nix dev shell, KVM, OVMF UEFI, QMP, SSH over a loopback `hostfwd`, and qcow2 backing overlays. Rejected alternatives:

- libvirt/quickemu: needs a daemon/root or another configuration layer; direct QEMU is scriptable and rootless.
- NixOS VM tests: NixOS-specific; cannot install a foreign distro.
- microvm: not a full distro boot; containers/systemd-nspawn/distrobox cannot prove a COSMIC Wayland compositor session.
- A separate lightweight container tier was not added: the KVM boot is fast enough, and install-script tests need real systemd/package state. Packaging uses project-local rootless Podman builder containers (`scripts/distro-install/podman.sh`) for fast compile/package loops.

No window, VNC viewer, SPICE UI, or host display is used. QEMU renders to a headless QXL framebuffer and QMP `screendump` captures it. Do not touch a live desktop or `display-manager.service`.

## Prerequisites

- Nix with flakes; enter with `nix develop .#distro-test-env` or let `distro-vm` re-exec automatically.
- `/dev/kvm` read-write. No `sudo`, no system configuration changes.
- At least 25 GiB free under `$VM_HOME` (default `~/vm/aerospace-test`).

## Commands

Run from the repo root; `distro-vm` re-execs into the dev shell:

```bash
scripts/distro-test-env/distro-vm pop-cosmic rebuild      # fetch current ISO, build baseline (detached worker)
scripts/distro-test-env/distro-vm pop-cosmic up           # boot overlay from baseline, wait for SSH + ready
scripts/distro-test-env/distro-vm pop-cosmic reset        # discard overlay/efivars/known_hosts, boot pristine
scripts/distro-test-env/distro-vm pop-cosmic run 'cat /etc/os-release'
scripts/distro-test-env/distro-vm pop-cosmic push ./file /tmp/file
scripts/distro-test-env/distro-vm pop-cosmic pull /tmp/result ./result
scripts/distro-test-env/distro-vm pop-cosmic shot out.png
scripts/distro-test-env/distro-vm pop-cosmic collect outdir
scripts/distro-test-env/distro-vm pop-cosmic session show
scripts/distro-test-env/distro-vm pop-cosmic session set 'start-aerospace' 'pgrep -f start-aerospace'
scripts/distro-test-env/distro-vm pop-cosmic down           # power off and delete overlay/UEFI vars copy
scripts/distro-test-env/distro-vm pop-cosmic status
scripts/distro-test-env/distro-vm pop-cosmic destroy      # delete base, cache, runtime for this image
scripts/distro-test-env/distro-vm gc                      # prune ISOs, stale overlays, build caches, dangling Podman images
scripts/distro-test-env/distro-vm du                      # report footprint against the 40 GiB cap
scripts/distro-test-env/smoke-aerospace.sh pop-cosmic ~/vm/aerospace-test/packaging/dist/cosmic-aerospace_0.1.0_1_amd64.deb
```

`run` executes `bash -lc` as the guest harness user and returns its exit status. `push`/`pull` use scp over the forwarded port. `shot` defaults to `~/vm/aerospace-test/shots/<image>-<UTC>.png`. `collect` defaults to `~/vm/aerospace-test/results/<image>-<UTC>/` and writes `os-release.txt`, `journal.txt`, `failed-units.txt`, `sessions.txt`, `processes.txt`, `meta.json`, QEMU/serial logs, and `artifacts.tar` if the guest has `/tmp/distro-test-artifacts`.

`rebuild` runs a detached worker (survives tool timeouts) and logs to `~/vm/aerospace-test/build/<image>.log`; repeated invocation waits for the running worker. `reset` and `down` never touch other images. After a base is built the worker compresses `base.qcow2` with `qemu-img convert -c` and deletes fetched ISOs (URL/SHA-256 stay in `provenance.json`). `gc` also prunes stale overlays and project packaging caches; `du` fails above the 40 GiB cap.

## Distro install smoke test

`scripts/distro-test-env/smoke-aerospace.sh <image> <package-file> [outdir]` is the one-command proof for a distro install: reset -> install package -> launch the Aerospace session non-interactively -> activate cosmic-files/cosmic-settings and screenshot -> switch to stock COSMIC and screenshot -> restore user state -> uninstall -> diff package and system-path lists against baseline. It writes `aerospace.png`, `aerospace-files.png`, `aerospace-settings.png`, `stock-clean.png`, session/activation logs, `collect` logs, and empty `packages.diff`/`paths.diff` on success. The Pop build wrapper is `scripts/distro-install/build.sh pop-26.04` (with `--skip-build` to restage); staged packaging lives under `packaging/` (manifest, ordered patch list, rootfs session/config, nFPM config generation).

## Session selection and capture

Every VM boots the baseline autologin session. To test an alternative session (for example an "Aerospace" Wayland session next to stock COSMIC), run `session set <command> [ready-cmd]`. The image's `set-session.sh` hook writes the guest autologin/display-manager configuration and records the chosen command; core reboots the VM and waits for SSH plus `ready-cmd` (saved in `instances/<image>/ready.cmd`, overriding `READY_CMD`). Omit `ready-cmd` to reuse the image default. `reset` removes the override and restores the baseline session.

`session show` prints the selected command marker, `loginctl list-sessions`, per-session details (`Type`, `Desktop`, `Service`, `Leader`), and COSMIC processes. `collect` saves the same report as `session.txt`. Always capture `session show` or `session.txt` with a screenshot so the running session is provable. `README`/scripts using this must not assume the stock `start-cosmic` command; pass the installed session command explicitly.

Runtime state stays under `instances/<image>/`; a future fast container tier can use `containers/<image>/` and optional image hooks without changing VM lifecycle. `image.conf` may carry distro version variables (`POP_VERSION`, `POP_CHANNEL`) so a second release is another image directory with the same contract.

## State and reset model

Under `$VM_HOME`:

```
cache/<image>/                     media cache; empty after a base is built (re-fetchable)
images/<image>/base.qcow2          golden fresh install, read-only and compressed
images/<image>/base-efivars.fd     golden OVMF NVRAM boot entries
images/<image>/provenance.json     source URL, sha256, version, build time
instances/<image>/                 overlay.qcow2, efivars.fd, qmp.sock, logs, known_hosts
build/<image>.log                  detached rebuild log
results/<image>-<UTC>/             collect output
```

UEFI variables are part of the snapshot: `up` copies `base-efivars.fd` to the instance and creates `overlay.qcow2` with `-b base.qcow2`. `reset` deletes the instance directory (overlay, vars copy, known_hosts, logs) and boots a fresh overlay. A marker in `/var/tmp` or `/etc` disappears after reset; `/tmp` may be tmpfs and is not a valid reset proof. The base disk is never booted writable.

## Image contract

Add a distribution as one directory `scripts/distro-test-env/images/<name>/`; core code has no image-name branches.

- `image.conf`: shell variables `IMAGE_LABEL`, `DISK_GB`, `MEMORY_MB`, `VCPUS`, `GUEST_USER`, `READY_CMD` (guest shell test run after SSH succeeds).
- `fetch.sh`: populate `$VM_CACHE_DIR`, verify hashes, print only the absolute media path on stdout. May write `$VM_HOME/images/<image>/media.json`.
- `build.sh <staging-dir>`: source `scripts/distro-test-env/lib.sh`, load image env (`IMAGE`, `VM_MEDIA`, `VM_SSH_PUBKEY`, `DISK_GB`, `OVMF_CODE`, `OVMF_VARS`), create `disk.qcow2` and `efivars.fd` in staging. It must produce a bootable fresh install that accepts the supplied SSH key for `GUEST_USER` and starts SSH. All distro-specific installer logic lives here.
- Optional `set-session.sh <command>`: host-side hook (SSH env exported) that writes the guest display-manager autologin command and records it under `/var/lib/distro-test-env/session-command`. Required for `session set`.
- Optional per-image first-boot/post-install hook: used by the image's own `build.sh` during baseline construction (never by shared lifecycle code) for harness setup and first-login suppression. Pop ships `guest-firstboot.sh`, which also writes the COSMIC `~/.config/cosmic-initial-setup-done` marker so screenshots start on a clean desktop.

Runtime lifecycle, QEMU args, SSH/scp, QMP snapshots, screenshots, collection, and locks stay in `lib.sh`/`distro-vm`.

## Pop!_OS COSMIC image

- `fetch.sh` resolves the current generic amd64 build from `https://api.pop-os.org/builds/26.04/generic?arch=amd64`; observed 2026-12-29: 26.04 LTS, build 9, COSMIC Epoch 1.12, SHA-256 recorded in `provenance.json`. It verifies SHA-256 and records provenance.
- Pop has no supported unattended installer (open issue pop-os/iso#352). `build.sh` boots the ISO's kernel/initrd through a generated systemd-boot FAT disk with `rd.break=pre-pivot`, reaches the dracut shell over serial, uses the already-mounted live root `/sysroot` and live ISO `/run/initramfs/live`, and runs `distinst` from the live chroot on a virtio disk (GPT: 1 GiB ESP + ext4 root, user `tester`, UEFI). Omit `--tz` because distinst's timezone step fails when the base lacks `/etc/timezone`; firstboot sets the timezone. Pop 24.04 is a second image directory with the same contract, its own version/channel variables and installer hook if its live boot differs.
- A firstboot systemd unit on the installed disk runs `guest-firstboot.sh`: sets the timezone, installs `openssh-server`, installs the SSH key, adds NOPASSWD sudo for `tester`, configures `sshd`, writes `/etc/greetd/cosmic-greeter.toml` to auto-login `start-cosmic` (falls back to `cosmic-session`), writes `~/.config/cosmic-initial-setup-done` for `tester` to suppress the first-login setup wizard, runs `bootctl install`, marks `/var/lib/distro-test-env/ready`, and removes itself. `set-session.sh` rewrites `[initial_session].command` for a chosen session. The baseline therefore contains test-harness state beyond stock Pop; this is required for headless automation.
- The installed boot is verified by waiting for SSH + `ready`, then powering off cleanly. `base-efivars.fd` and `base.qcow2` are the resulting state.
- The proof screenshot is saved at `~/vm/aerospace-test/proof-cosmic-session.png`; proof logs at `~/vm/aerospace-test/results/proof/`.

## Arch Linux image

- `arch` uses the official rolling `Arch-Linux-x86_64-cloudimg.qcow2` (UEFI) with a NoCloud cloud-init seed creating `tester`, installing the COSMIC package set (`cosmic-session`, `cosmic-comp`, `cosmic-panel`, `cosmic-workspaces`, `cosmic-applets`, `cosmic-settings`, `cosmic-files`, greeter/components), enabling `cosmic-greeter.service`, and writing the initial-setup suppression marker. `set-session.sh` rewrites `/etc/greetd/cosmic-greeter.toml`.
- `packaging/targets/arch.toml` builds in `localhost/arch-builder:rolling`, applies Arch's libdisplay-info 0.4 compatibility patch for `cosmic-comp`, and packages an Arch package with nFPM. Smoke tests use `pacman -U`, `pacman -R`, and remove only dependency packages that were absent before install so baseline package lists match.

## Fedora COSMIC image

- `fedora` uses the official Fedora 45 UEFI UKI cloud image (`Fedora-Cloud-Base-UEFI-UKI-45-1.4.x86_64.qcow2`) with a NoCloud seed, installs COSMIC 1.12 packages from Fedora, enables `cosmic-greeter.service`, and writes `/etc/greetd/cosmic-greeter.toml` plus the initial-setup marker.
- `packaging/targets/fedora.toml` builds in `localhost/fedora-builder:45` and packages an RPM with nFPM. The Fedora 45 builder registers `cups-filesystem` in the RPM database only because the single-ID userns cannot chown its `lp` files; `TMPDIR` is a bind-mounted `/target/tmp` to avoid the GCC 16 temp-file link failure under rootless overlay storage.
- Smoke tests use `dnf install`, `dnf remove`, and remove only dependency packages that were absent before install; directory entries for Aerospace roots are included in packages so RPM uninstall removes them.

## openSUSE Tumbleweed image

- `opensuse` uses the official Tumbleweed Minimal VM Cloud snapshot qcow2 (pinned snapshot date in `fetch.sh`/`media.json`), creates user `tester`, installs OSS COSMIC packages (`cosmic-session` 1.7.0 at observation), enables `cosmic-greeter.service`, and writes `/etc/greetd/cosmic-greeter.toml` and `config.toml`.
- `packaging/targets/opensuse.toml` builds in `localhost/opensuse-builder:tumbleweed`; the builder registers `system-user-lp` and `dbus-1-daemon` in the RPM DB only to avoid non-root chown failures in the single-ID userns, and supplies a pkg-config shim for `libseat` (Tumbleweed ships only `libseat1`). RPM filenames include the target id (`...-1.opensuse.x86_64.rpm`).
- Stock openSUSE 1.7 logs EGL driver warnings under headless QEMU and can capture a dark first frame; the smoke check still verifies stock `/usr/bin` binaries, no Aerospace processes, and empty package/path diffs after uninstall.

## Gotchas

- Headless display: `-vga qxl -display none` with software rendering in the guest. If `cosmic-comp` fails EGL, switch only the display device in `lib.sh` to `-display egl-headless -device virtio-vga-gl` and re-verify; never open a host window.
- Never edit or boot the base disk directly. Keep UEFI vars paired with the disk in every reset.
- `reset` must remove `known_hosts`; a fresh overlay regenerates SSH host keys.
- Long builds and downloads must outlive tool timeouts; `rebuild` and fetch are detached and logged. Check `status` and the build log rather than rerunning blindly.
- First boot needs guest network (QEMU user networking) for `apt-get`; failure leaves logs in the build workdir and fails the build. Do not fix it with host/root networking changes.
- Do not install root/system packages or change host config. If `/dev/kvm` or disk limits block work, report `Blocked: <exact requirement>`.
- Screenshots capture the virtual framebuffer, not a host window. Verify the PNG is non-blank and shows COSMIC before claiming a session works.
- Disk use (measured after `gc` at phase 1): compressed Pop base 3.9 GiB, no ISO cached, project packaging cache 2.8 GiB, Podman builder storage 2.0 GiB, total 8.5 GiB against the 40 GiB cap (`distro-vm du`). Before `gc` the full package build used 22 GiB; `gc` freed 14 GiB by pruning target/work/stage and overlays. Measured timings: `up`/`reset` ~16 s, full Pop rebuild ~2-3 min, full native package build ~13 min warm cargo cache. Check `distro-vm du` before builds; failed builds keep `build/<image>-work/` for logs, successful builds delete it.

## Verification loop

```bash
D=scripts/distro-test-env/distro-vm
$D pop-cosmic rebuild
$D pop-cosmic reset
$D pop-cosmic run 'cat /etc/os-release; pgrep -a cosmic-comp; pgrep -af cosmic-panel'
$D pop-cosmic shot ~/vm/aerospace-test/proof-cosmic-session.png
$D pop-cosmic collect ~/vm/aerospace-test/results/proof
$D pop-cosmic session show
$D pop-cosmic run 'touch /var/tmp/distro-test-dirty'
$D pop-cosmic reset
$D pop-cosmic run 'test ! -e /var/tmp/distro-test-dirty'
```

Static checks for changes to this harness: `bash -n scripts/distro-test-env/distro-vm scripts/distro-test-env/lib.sh scripts/distro-test-env/images/*/*.sh`, `python3 -m py_compile scripts/distro-test-env/vmqmp.py scripts/distro-test-env/serial_exec.py`, `bash scripts/proofread.sh`, `nix flake check --no-build`. CI runs only static checks; never add VM builds to CI.
