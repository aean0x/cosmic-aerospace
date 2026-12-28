---
name: cosmic-nested-test-window
description: "Run an isolated COSMIC Aerospace session or offscreen Xvfb capture harness without touching the live desktop, including socket, Xwayland, pointer-capture, and cleanup traps."
---

# COSMIC nested test window

Use for an interactive nested COSMIC Aerospace session (visible in the host session) or an offscreen Xvfb capture harness. Never touch the live desktop.

## Interactive nested window

- Run nested `cosmic-comp` with `COSMIC_BACKEND=winit WINIT_UNIX_BACKEND=wayland`. Give it the host Wayland socket as an absolute path in `WAYLAND_DISPLAY` (`/run/user/<uid>/wayland-N`) while `XDG_RUNTIME_DIR` points at an isolated runtime dir. A relative `WAYLAND_DISPLAY` fails after changing `XDG_RUNTIME_DIR`.
- After the nested compositor creates `$XDG_RUNTIME_DIR/wayland-N`, set `WAYLAND_DISPLAY` to that basename for `cosmic-bg`, `cosmic-panel`, applets, and clients.
- The host compositor owns the outer window, pointer input, cursor rendering, focus, and resize. Do not run Xvfb for this mode.
- Fallback: `WINIT_UNIX_BACKEND=x11` with a host `DISPLAY`.
- Isolate `HOME`, `XDG_RUNTIME_DIR`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME`, and `XDG_DATA_HOME`. Copy host `~/.config/{cosmic,aerospace,gtk-3.0,gtk-4.0,dconf}` if needed. Preserve `XCURSOR_PATH`, `XCURSOR_THEME=Win7OS-cursors`, `XCURSOR_SIZE`, and keep `/run/current-system/sw/share` in `XDG_DATA_DIRS` so applet `.desktop` files resolve.

## Nested Xwayland

- `cosmic-comp` spawns `Xwayland` as its own child with `WAYLAND_SOCKET`; it does not use inherited `WAYLAND_DISPLAY`.
- Find the Xwayland child with `ps -o pid= --ppid "$comp_pid"` and its display with `lsof -a -U -p "$xpid" -Fn` (pattern `^n/tmp/.X11-unix/X\([0-9][0-9]*\)`, strip ` type=STREAM`).
- Export that nested display to nested X11 clients only; unset the host display otherwise so X11 apps do not leak onto the host Xwayland.

## Offscreen Xvfb harness (`scripts/stage2-visual-loop/_nested.sh`)

- The omp bash session persists exported variables between calls. Leaked `DISPLAY`, `WAYLAND_DISPLAY`, `XDG_RUNTIME_DIR`, or `XDG_CONFIG_HOME` can make nested `cosmic-comp` start without an X11 window and make `grim` hang. Run capture scripts with a clean environment: `env -i HOME="$HOME" USER="$USER" LANG=C.UTF-8 PATH="$tools:/run/current-system/sw/bin:/usr/bin:/bin" BASH_ENV="$find_override" bash scripts/stage2-visual-loop/validate-polish.sh`.
- `BASH_ENV` must override the omp bash `find` builtin with external GNU find, for example `find() { /usr/bin/find "$@"; }`. Otherwise `wait_wayland_socket` in `_nested.sh` sees no `-type s` socket.
- Put `grim`, `xdotool`, `Xvfb`, and a Pillow-capable `python3` in `$tools` (or let `_nested.sh`'s store fallbacks resolve). Set `COMP_BIN`, `PANEL_BIN`, `APPLETS_BIN`, and `OUT_DIR` to freshly built repo outputs instead of stale system packages.
- After the nested socket appears, `nested_start` finds the `Smithay` window, moves and sizes it, and focuses it. Without that focus, `grim` can block indefinitely; wrap ad-hoc captures in `/usr/bin/timeout -s KILL 8 grim ...`.
- Keep start, capture, and cleanup in one foreground script with an `EXIT` trap. Background jobs from separate omp bash calls are killed at the tool deadline; do not leave orphan compositors, Xvfb, or clients.

## Capturing hover and underglow states

- Idle: move the pointer well away and capture.
- Entry and warm-up: enter the task edge and send a second tiny motion (winit/cosmic-comp may deliver only `CursorEntered` on surface entry). Capture immediately for the warm-up frame and after ~300 ms for settled.
- Tracking and gap transfer: sample inside the task, then each side of the 2 px group gap. The group gap should match the adjacent task's edge state, with transfer at the gap center line.
- Cool-down: leave the taskbar and capture immediately, then after ~300 ms for baseline.
- Task previews open around 275 ms of hover. Keep total hover time below that when testing glow-only states, or expect the preview popup.
- Measure target crops with PIL luminance or per-column difference metrics; screenshots alone can hide small motion.

## Traps

- Under `set -euo pipefail`, `ps -o pid= --ppid "$pid"` exits 1 when no children exist yet; append `|| true`.
- `cosmic-comp` may log `[EGL] BAD_SURFACE eglQuerySurface` on winit Wayland; not fatal.
- If the host display is DPMS-off or blanked, `grim` stalls on host and nested sockets and nested winit frame callbacks stall (panel applets may not spawn). Wake the display first.
- The host window title is `Smithay` (winit default).
- `validate-polish.sh` has two aggregate-report artifacts: its CPU matcher checks `/proc/<pid>/comm` for bare names, while Nix wrappers report truncated names such as `.aero-tasks-wra` and `.cosmic-panel-w`, so CPU values can be `-1`; and it compares pre-terminal `tasks-idle` against post-terminal `tasks-leave`. Verify targeted frames directly and via `summary.json` and screenshots.
- Headless verification without a host display: run nested `cosmic-comp` under headless weston kiosk (`weston --backend=headless --renderer=gl --shell=kiosk-shell.so --width=1280 --height=800 --no-config --socket=wl-outer`), then capture the nested socket with `grim`.
- Cleanup must kill only PIDs started by the script; clear the trap inside cleanup.
