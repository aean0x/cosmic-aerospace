---
name: cosmic-aerospace-start-menu-perf-bench
description: "Measure Start menu performance in an isolated nested GPU session on the build host: weston kiosk, cosmic-comp winit, trace instrumentation, pointer injection, attribution probes, and 30 Hz commit-cadence diagnosis."
---

# Cosmic Aerospace Start-menu perf benchmark

Use when measuring `aero-start`, `cosmic-panel`, and `cosmic-comp` Start menu performance without touching the live desktop.

## Setup

- Instrument a scratch worktree and writable vendor copy of `aero-start`'s crates (libcosmic and iced); never run against the live session.
- Build instrumented `aero-start` with `nix develop . -c bash -c 'CARGO_TARGET_DIR=<shared target> cargo build --release -p aero-start'`.
- Add compositor and panel instrumentation as numbered overlay patches in the scratch worktree, then `nix build --no-link --print-out-paths <worktree>#cosmic-comp <worktree>#cosmic-panel`.
- Outer compositor: `weston --backend=headless --renderer=gl --shell=kiosk-shell.so --width=1920 --height=1080 --no-config --socket <outer>`. `kiosk-shell.so` is required; without it nested cosmic-comp winit renders 1280x800.
- Inner compositor: `COSMIC_BACKEND=winit WINIT_UNIX_BACKEND=wayland WAYLAND_DISPLAY=<outer>` with isolated `XDG_RUNTIME_DIR`, `XDG_CONFIG_HOME`, and `HOME`. Verify frame events report `output_w=1920, output_h=1080`.
- Seed config with `scripts/stage2-visual-loop/_nested.sh` (`seed_standard_cosmic`, `seed_aero_glass`) under the isolated environment.
- Pointer injection: env-gated Unix socket in instrumented cosmic-comp calling Smithay pointer motion and button; log `inject_motion` and `inject_button` timestamps. Use ASCII lines `M x y` and `B 272 1/0`.
- Backdrop: `mpv --vo=wlshm --geometry=1920x1040 --loop-file=inf --no-audio` with an ffmpeg `testsrc2` 60fps loop. Windowed 1920x1040 keeps panel clicks reachable; fullscreen mpv steals panel input.
- For llvmpipe comparison only: Xvfb 1920x1080 plus weston X11 pixman kiosk-shell outer and nested comp with Mesa EGL `50_mesa.json`, `LIBGL_ALWAYS_SOFTWARE=1`, `GALLIUM_DRIVER=llvmpipe`, and `MESA_LOADER_DRIVER_OVERRIDE=llvmpipe`.

## Instrumentation traps

- Trace JSON must quote Rust Debug IDs (`{:?}` -> `"{:?}"`) and write `line + "\n"` in one write; verify every line parses with `json.loads` before benchmarking.
- Cargo may not rebuild edited vendored git crates: remove `target/release/.fingerprint/iced_winit-*`, `iced_tiny_skia-*`, `deps/libiced_winit*`, and `libiced_tiny_skia*`, then rebuild.
- Popup `view` is invoked through the `app_popup` closure in `app.rs::open_popup`, not `view_window`; instrument that closure to log `ev:view, kind:popup, dur_us, mw, mgh, rows`.
- `cosmic-comp` winit emits about 60 Hz idle frame events (`damage_rects=0, damage_px2=-1`); count only frames with damage for presented FPS.
- Scratch `AERO_FORCE_MAX_BLUR` instrumentation makes comp report a 792x942 blur rect even when the visible menu is smaller. Derive grip and category coordinates from the actual layout or seed `aero-start.ron` `popup_height: 824` before starting panel; open via orb click and click the category at `(262, menu_y+30)`.
- Cold-start probe: production initializes `last_refresh_at=Some(now)`, so fresh start is warm. Add scratch `AERO_COLD_START=1` (`last_refresh_at=None`) to exercise the 60 s or longer branch, or wait 65 s.
- `PanelSpace::render` popup loop `send_frames_surface_tree(p.s_surface)` often sees 0 pending callbacks. Smithay `Window::send_frame` (called in the bar render loop for the embedded aero-start 57x40 xdg_toplevel window at surface 22) sends callbacks to the window and all popups (`desktop/wayland/window.rs:323-341`). The two popup frame callbacks are drained during `panel_bar_render`, queued, and flushed after `PanelSpace::render` (`s_dh.flush_clients()`, `xdg_shell_wrapper/mod.rs:158-168`), so aero receives them after popup render. Log the true send timestamp in the bar `window.send_frame` loop, not only the popup loop.
- Panel `dirty_popup` is often redundant: aero-start's companion 57x40 xdg_toplevel commits every popup cycle and `panel_dirty_window` sets `is_dirty` and `needs_layout` first (surface 22). Gating only `dirty_popup` leaves about 3.1 ms `panel_bar_render` per cycle intact. To isolate bar-render cost, also gate `dirty_window` or skip the bar branch.
- `panel_render_call` gating fields (`popup_dirty_entry`, `popup_pending_entry`) show passes with dirty=true and pending=false while waiting on `c_popup.has_frame`; `dirty_popup` to `p_popup_render` delta is about 22 ms when `has_frame=false` versus about 2.4 ms when true.

## Analysis rules

- Active windows: combine aero update/view/present, `panel_popup`, popup `blur_capture`, and damaged comp frames; split gaps over 80 ms, drop clusters under 30 ms, and pad 30 ms. Aero-only clusters miss blur reallocations and tails.
- Idle traces contain periodic about 2 Hz full-surface redraws and comp output clusters. Compute `backlog_drain_ms` from the first quiet gap over 100 ms after last input, not the last frame in the window.
- Diagnose live blur versus velocity gate carefully: `AERO_KEEP_LIVE_BLUR=1,AERO_DISABLE_VEL_GATE=1` may coalesce blur updates before comp (`apply_blur` much greater than `panel_blur` or distinct comp heights), while `AERO_KEEP_LIVE_BLUR=1` alone can trigger backpressure and many reallocations. Report panel and comp blur event counts alongside visual FPS.
- Attribution probes: blur-off `AERO_DISABLE_COMP_BLUR=1`, shadow-off `AERO_DISABLE_SHADOW=1`, compositor-only `AERO_ABLATE_FILE` synthetic rect with a static client, client redraw cost from `present.raster_us` bucketed by geometry, and max-size shadow artifact (`popup_stage.shadow_w>=790` and `shadow_h>=900` with smaller or absent blur).
- 30 Hz commit cadence: filter cycles over 40 ms before decomposing. Compare `c_popup_frame_rx` interval to comp `frame` interval; correlate each callback with preceding comp `frame.ts_ns + frame_us` (post-submit). In nested winit, comp renders every ~16.67 ms with `submit_us` ~16.34 ms (blocking EGL `swap_buffers` in smithay winit backend), then `state.send_frames` runs after submit (`src/backend/winit.rs:82-96`); a panel commit during the submit window misses that frame's callbacks and gets a callback only on the following frame, giving a 33.3 ms callback interval (2 comp frames per callback) and ~57% of the cycle waiting for the next callback. KMS sends callbacks on vblank/`send_frame_callbacks` after non-blocking `queue_frame` with per-sequence dedup (`backend/kms/surface/mod.rs:891,1335-1384,1465-1471`; `state.rs:1313-1354`), so the 30 Hz lock is nested-winit-specific; live KMS is not measured.
- Aero-start frame receipts: instrument iced_winit `CompositorHandler::frame` (`aero_frame_rx`, status before and after) and `pre_present_notify` (`aero_surface_frame_req`). Two popup callbacks arrive as a pair each cycle (`requested_redraw` to `ready`, `ready` to `ready`); pair interval about 33.33 ms and receipt-to-present start about 0.16 ms proves callback arrival itself is 30 Hz, not 60 Hz arrival throttled to 30 Hz dispatch.

## Cleanup

- Confirm the main worktree `git status --porcelain` is empty; no processes reference run directories; live session PIDs are untouched.
- Re-run analysis after any analyzer or window-definition change and keep `summary.json` and the report consistent.
