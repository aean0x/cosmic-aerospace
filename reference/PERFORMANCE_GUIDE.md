# COSMIC Aerospace performance guide

Durable engineering rules distilled from the Start menu rendering overhaul (PR #15). Measured numbers live in [BENCHMARKS.md](BENCHMARKS.md); this file says what to do. Applies to every current and future applet, panel patch, and compositor patch.

## 1. Render clients on the GPU

- Draw animated or frequently resized applet surfaces with `wgpu`, not `tiny_skia` + `softbuffer`. Enable it per crate: `libcosmic = { workspace = true, features = ["wgpu"] }`.
- Exception: `aero-tasks` explicitly selects `tiny_skia`/softbuffer (`main.rs`, unless `ICED_BACKEND` is set). Its shallow 40px strip changes only one button-sized region for a hover glow animation. Static hover radiance animated through image opacity on the partial-damage path measured about 1.9-2.1% pinned warm/cool CPU and 3.6-4.9% with four labeled apps, versus 16-22% for full-surface `wgpu` redraws. Keep the partial-damage patch and re-measure before changing this.
- Why: on the RTX 3060 Ti, `aero-start` binds the discrete NVIDIA Vulkan adapter. Resize client draw p95 fell from 10–30 ms to about 0.3 ms, drawer p95 from 45.02 ms to 2.08 ms, and Start menu CPU from 34–62% to 4–11%. Medium and snap resizes went from 0–4 visual FPS to about 28–29.
- `wgpu` also helped on the software path (`llvmpipe` Vulkan CPU adapter): drawer p95 49.32 ms to 4.59 ms. Do not assume software GL makes GPU rendering pointless; measure both.
- Panel applets only see the right GPU when `cosmic-panel` advertises `zwp_linux_dmabuf_v1` v4 default feedback with its render node (`patches/cosmic-panel/0001-upstream-panel-popup-and-dmabuf-fixes.patch`), without gating it on legacy `EGL_WL_bind_wayland_display` (which Mesa Wayland EGL omits). Without it the client sees no dmabuf global or picks the wrong adapter. Keep that patch when adding GPU-rendered applets hosted by the panel.
- Vendored `iced` patches for `aero-applets` are applied in `nix/pkgs/aero-applets.nix` `postConfigure`. Cargo compiles iced from the per-crate vendor directories (`iced_tiny_skia-*`, `iced_wgpu-*`, `iced_winit-*`), not only the `iced-0.14.0` workspace. After patching the workspace, copy each patched subcrate `src/` into its per-crate directory and reset every `iced*-0.14.0/.cargo-checksum.json`. A patch that applies but is not copied silently does nothing.
- New GPU-heavy components (Alt-Tab, workspace applet, previews) start on `wgpu` and reuse `aero-common` rather than introducing a second CPU raster path.

## 2. Redraw and damage hygiene

- Never turn every `CursorMoved` into an app message that redraws. Record the latest pointer position in shared state and return `None` from the event listener. Pointer motion alone must not commit a frame.
- Do not assume `window::frames()` is vblank-throttled in a panel-hosted applet: nested testing showed the taskbar frame subscription spinning at up to about 5000 redraws/s (83-89% CPU) during a 150ms animation. `aero-tasks` caps pointer tracking at 60Hz (`HOVER_FRAME_MS = 16`) and coalesces raw `CursorMoved` into that tick; use a bounded timer when frame callbacks can outpace the display.
- Do not regenerate glow RGBA per animation frame. Cache one static radiance image per quantized cursor x (misses measured ~0.04 ms) and animate widget opacity; keep the running tile's corner/overglow layer under the hover overlay. Profile showed view construction is ~20-24% of taskbar hover CPU and iced render/diff is the rest, so stationary fade-only ticks run at 30Hz (`HOVER_ANIM_FRAME_MS = 32`) while new pointer motion wakes the 60Hz tracker immediately. This halved warm-up/cool-down CPU without changing pointer-tracking cadence.
- Coalesce drags onto frame callbacks: the first motion of a drag sends one kick so the first change is immediate; later motions only set a dirty flag that the next `window::frames()` tick consumes. If a frame passes with no motion, disarm so the next motion kicks again.
- Never velocity-gate pointer drags. Deferring updates while the pointer moves fast produced 0 visual FPS on snap resizes. Apply the latest coalesced position once per frame instead.
- Do not keep text inputs `always_active()`. The idle cursor blink committed the static Start menu at 2 Hz. Focus the field only when it is actually used (for example when the query is non-empty).
- Skip work whose output cannot change: dedupe repeated side effects (orb bleed renders keyed on popup state and hover progress), and rely on `patches/cosmic-apps/0002-libcosmic-iced-skip-noop-present-and-damage.patch`, which skips unchanged presents (`wgpu` static quad/image scene snapshot, `tiny_skia` empty damage), sends partial `present_with_damage` rects, and removes duplicate Wayland popup frame callbacks. A skipped present must restore the frame status so redraws do not stall.
- Use one frame-paced animation path for every transition of the same property. The Start menu width transitions (405, 598, 792 px) share one clock-evaluated ease-out curve driven by `window::frames()`. Evaluate progress from the frame timestamp; do not chain timer ticks that each queue the next blur rect.
- Keep the widget tree shape stable across animation frames (fixed-width clipped containers) so layout does not reflow mid-sweep, and do not build content that is not yet visible (the third column is built only once at least 1 px of it shows).
- Queue `ext-background-effect` blur rects before `request_redraw` so the buffer and its blur region commit on the same frame.

## 3. Panel popup pipeline

- Keep popup dirtiness separate from the bar. `dirty_popup` must not set the Superbar `is_dirty` or `needs_layout`; otherwise every popup commit relayouts and repaints the whole bar (`patches/cosmic-panel/0001-upstream-panel-popup-and-dmabuf-fixes.patch`).
- Render dirty popups before the bar so popup buffer swaps and embedded-client frame callbacks are not queued behind a bar repaint.
- Never commit an empty popup frame. If the embedded client has not committed content yet, forward frame callbacks and wait; committing a blank frame shows the blur backdrop alone and starts the fade before content (frame-0 dark flash).
- Keep `blur_hook` live. It is a pre-commit hook, so a changed region means `current == pending` is false; the inverted comparison dropped changed blur regions until two identical commits arrived, adding about 150 ms to open. `unset_blur_region` must hook commits too (`patches/cosmic-panel/0001-upstream-panel-popup-and-dmabuf-fixes.patch`). Open-to-first-popup-stage latency fell from about 260 ms to about 120 ms.

## 4. Compositor blur, shadows, and GL/EGL state

- Blur scratch buffers are grow-only. Keep fixed-capacity main and scratch FBOs sized to the largest rect seen, and render only the active subrect through a viewport/UV correction (`input_to_geo` scaled by capacity over active size). Resizing per frame caused reallocation churn; after the change, blur FBO reallocations during drags and drawer sweeps were 0 on GPU and `llvmpipe`.
- Cap blur on software GL. When `GL_RENDERER` is llvmpipe, softpipe, or swrast, use at most 2 passes and an extended radius of at most 20.
- Any offscreen pass must restore the outer target. `render_blur` renders through temporary frames that bind texture targets with `EGL_NO_SURFACE` and leave blend and scissor disabled. Save the outer framebuffer, viewport, and scissor box, rebind the outer EGL draw/read surface and framebuffer afterwards, and restore viewport, scissor, scissor test, blend, and blend func (`patches/cosmic-comp/0009-aero-glass-blur-and-shaders.patch`). Missing this made popup content vanish whenever the blur rect changed every frame.
- Never draw a full-surface shadow before the inset blur rect arrives. Suppress the oversized shadow only during the bounded initial blur wait, and only for large xdg popups on the top or overlay layer, so legitimate large popups keep their shadows. Reuse cached shadow element `Id`s and update geometry and uniforms in place so damage tracking stays stable.
- Keep fade bookkeeping bounded: prune dead weak surface references from `seen_blur`.

## 5. Benchmark discipline

- Measure on the GPU and on the `llvmpipe` fallback, before and after, in an isolated nested session. Report visual FPS (frames whose pixels changed), client draw p50/p95, CPU, dropped frames, and open latency. Client commit rate alone hides frozen output.
- Record the environment, scenarios, and which runs were skipped, as in [BENCHMARKS.md](BENCHMARKS.md).
- Capture rapid frame strips (open, close, slow and fast resize, every width transition, typing and refocus) and inspect every frame. The GL/EGL restore bug (now in `cosmic-comp/0009`) was caught by frame strips, not by counters.
- Treat intermittent artifacts as real until a strip rules them out. Check compositor logs for `EGL_BAD_SURFACE` and separate capture artifacts from runtime bugs.
- A change is done only when tests pass and neither renderer nor any inspected strip regresses.

## 6. Shared code

- Put reusable animation, preview, glass, and capture code in `crates/aero-common` on first reuse: `animation` (ease-out cubic, width sweep, clock-driven `EasedTransition`), `config` (shared `com.aerospace.AeroGlass` keys and `DEFAULT_FLYOUT_EDGE_MARGIN_PX`), `preview_layout` (preview layout, card visuals and colors, close button, RGBA downscale), and `screencopy` (foreign-toplevel thumbnail capture).
- Keep GPU device handles (GBM device and DRM fd) per client or capturer: open lazily on first use, reuse across captures, and drop with the owner. Never export `LD_LIBRARY_PATH` from wrappers, because every child process inherits it and it can shadow system driver libraries; put `dlopen()`ed libraries on the binary RUNPATH instead.

## 7. Nested GPU and visual validation

- **Write an objective numeric spec before running:** define explicit pass/fail bounds up front — luminance/std bounds (`mean_luma` 5..250, `std_rgb >= 3`), max compositor stall (`<= 250 ms` inter-capture gap), blur-to-glass border alignment (`<= 1 px` at 100% and 125%), accent channel ordering, bevel/glow luminance lift, idle/hover/pressed RGB deltas, expected `/proc/<pid>/fd` DRM nodes, and log error counts. Never rely on eyeballing alone.
- **Per-GPU isolated nested runs:** pin only the outer headless `weston` to the target vendor EGL JSON (`50_mesa.json` vs `10_nvidia.json`) and verify via `/proc/<pid>/environ` that all inner processes (`cosmic-comp`, `cosmic-panel`, `cosmic-workspaces`, `aero-*`) carry zero vendor env vars (`__EGL_VENDOR_LIBRARY_FILENAMES`, `DRI_PRIME`, `VK_LOADER_DRIVERS_DISABLE`, `WGPU_ADAPTER_NAME` unset). Provide the notifications socketpair (`PANEL_NOTIFICATIONS_FD` / `DAEMON_NOTIFICATIONS_FD`) so `X-NotificationsApplet=true` applets (`aero-clock`) spawn, and validate fractional scaling (125%) in a fresh nested session alongside 100%.
- **Frame-sequence capture and real input:** capture rapid timestamped `grim` sequences (`>= 10` frames) across startup, pointer hover (using real compositor EI/`libei` input, never synthetic pixels), Start open/close, flyouts, and window open/close; report `p50`/`p95`/`max` intervals, duplicate ratio, and distinct states. Account for instant-unmap transitions (popup close produces 2 distinct states, open -> closed, unlike animated opens).
- **Separate measurement artifacts from real regressions:**
  - *Drop shadow vs. glass border:* an achromatic darkening ramp (`R == G == B < 0`) over sharp background texture outside a popup is the compositor drop shadow, not unblurred glass. Detect the glass surface border by its chromatic/bevel transition (`max(R,G,B) - min(R,G,B)` rise + high-frequency drop) and log shadow extent separately.
  - *Nested capture staleness:* rapid back-to-back `grim` (`ext_image_copy_capture`) calls against nested `cosmic-comp` winit trigger per-capture `EGL BAD_SURFACE` / context recreation and can return stale or partial frames (dropped layers or reappearing closed windows), especially on NVIDIA. Use a steady-state probe (spaced `>= 0.8 s` captures vs. rapid back-to-back captures) to distinguish capture-path staleness from real rendering loss, and allow a settle pause before static alignment/state captures.
