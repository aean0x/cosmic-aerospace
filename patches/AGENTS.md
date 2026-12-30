# AGENTS.md — Compositor, Panel & Applet Patches (`patches/`)

Read root `AGENTS.md` and `.agents/skills/aero-design-reference/SKILL.md` before editing any patch.

## Patch inventory

| Patch | Scope |
| --- | --- |
| `patches/cosmic-comp/0001-aero-glass-blur-and-reflection.patch` | `aero_glass.frag` / `aero_config.rs`: 2-pass Gaussian blur (`σ = 3.0 px`), Win7 3-term additive colorization, `0.40` inactive airy scaling, screen-space `13%` parallax reflection, CSD browser adaptive frost & shimmer |
| `patches/cosmic-comp/0002-win7-ssd-glass-frame-and-captions.patch` | `30 px` top / `8 px` side-bottom SSD glass frames, `29/27/49 × 20 px` caption cluster, `ShadowShader` `8 px` hollow cutout for CSD browsers |
| `patches/cosmic-comp/0003-win7-enforce-ssd-and-no-active-hint.patch` | Enforces SSD framing and suppresses COSMIC's default active-window focus ring |
| `patches/cosmic-comp/0004-win7-aero-window-animations.patch` | Evolved Aero open/close/minimize, Aero Snap preview, and Aero Peek glass animations |
| `patches/cosmic-comp/0005-win7-layer-scale-and-minimize-order.patch` | Wayland layer-shell fractional-scale namespace/popup fix and SSD minimize geometry ordering |
| `patches/cosmic-comp/0006-win7-aero-peek-hook.patch` | Compositor IPC hook for Aero Peek preview |
| `patches/cosmic-comp/0007-win7-x11-workarea-and-toast-clamp.patch` | XWayland `_NET_WORKAREA` publisher, maximized X11 workarea clamp, and override-redirect toast clamp |
| `patches/cosmic-comp/0008-win7-popup-drop-shadows.patch` | Compositor-level Aero `ShadowShader` drop shadows behind layer-shell panel popups with inset-blur hugging, tooltip filtering, and cached element `Id` reuse |
| `patches/cosmic-comp/0009-gtk3-advertise-ssd-default.patch` | Advertises SSD as default decoration mode for GTK3 clients |
| `patches/cosmic-comp/0010-aero-popup-fade-in.patch` | Synchronized 140 ms popup glass/blur/shadow fade-in with weak `seen_blur` pruning and zero max-size shadow artifacts |
| `patches/cosmic-comp/0011-restore-blur-capture-gl-target.patch` | Restores outer EGL surface and GL framebuffer/viewport/scissor/blend after offscreen blur capture |
| `patches/cosmic-comp/0012-browser-tab-strip-halo.patch` | Soft top-band tab-strip halo over dark wallpapers for CSD browsers |
| `patches/cosmic-comp/0013-keep-popup-shadow-on-last-blur-rect.patch` | Keeps large popup drop shadows locked to the last committed inset blur rect when a frame momentarily drops the blur region (rapid open/close), instead of flashing the full max-size surface |
| `patches/cosmic-comp/0014-aero-minimize-button-origin.patch` | Reads per-app minimize button origin rects from `aero-tasks` for taskbar-anchored minimize animations |
| `patches/cosmic-comp/0015-clip-corner-glow-damage.patch` | Clips corner-glow shader work to visible corner regions |
| `patches/cosmic-comp/0016-universal-aero-glass-parity.patch` | Unifies glass gradient and border strokes across window frames, CSD apps, and the Superbar |
| `patches/cosmic-comp/0017-aero-caption-hover-glow.patch` | AeroThemePlasma `smodglow` caption-button hover glow textures on SSD titlebars |
| `patches/cosmic-comp/0018-config-driven-glass-layer-frames.patch` | Default-on universal Aero glass frame for floating Top/Overlay layer surfaces (e.g. `cosmic-launcher`) and depth-1 layer xdg popups; self-glassed surfaces opt out with a protocol corner radius |
| `patches/cosmic-comp/0022-aero-perf-hotpaths.patch` | Stabilizes caption/indicator/peek element ids, shares resolved Aero config and assets via `Arc`, clips ring/shadow interior damage, skips dead frost/no-op work, and removes hot-path allocations |
| `patches/cosmic-comp/0025-aero-layer-popup-glass-frame.patch` | Frames depth-1 layer popups and nested popups of non-exclusive floating layers (notification stacks); self-glazed and panel-hosted nested popups stay unframed |
| `patches/cosmic-comp/0026-aero-fractional-output-and-popup-workarea.patch` | Ceils logical output geometry at fractional scale, constrains framed layer-shell popups to the work area (`8 px` frame pad, `7 px` panel gap, `4 px` edge/stack gaps), and keeps uncovered popups clipped offscreen instead of shrinking at fractional scale |
| `patches/cosmic-comp/0027-aero-window-close-animation.patch` | Reverse-open Aero close animation for floating windows, deferred close dispatch through shell/SSD/toplevel-management close requests |
| `patches/cosmic-comp/0028-aero-snap-csd-frame-inset.patch` | Insets snapped CSD glass window client geometry by the compositor-drawn 8 px L/R/B Aero frame margins (all sides for modal dialogs) so the visible frame fits the snap preview target |
| `patches/cosmic-comp/0029-hold-client-buffers-until-vblank.patch` | Upstream candidate, not Aerospace-specific: holds queued KMS frame client buffers until vblank so explicit-sync release points do not fire while the GPU still samples them on drivers without implicit dmabuf fences (NVIDIA); clipped surface elements expose their buffer for lifetime tracking while staying ineligible for scanout. Submit upstream after shell polishing stabilizes; drop after merge |
| `patches/cosmic-comp/0030-aero-csd-caption-top-pad.patch` | Derives CSD caption hover glow/hit top pad directly from the Wayland surface's translucent headerbar height (`round((top_h - 20) / 2)` for GTK `NavButtonProviderGtk` `needed_height = 20 DIP`, `CAPTION_TOP_PAD` for flush-top CSS clients) with Fitts-law maximized hit-testing |
| `patches/cosmic-comp/0031-aero-maximized-and-tiled-parity.patch` | Unifies maximized and tiled Aero glass framing, bevels, shadows, and blur with floating via shared `outer_frame_extents`/`aero_outer_radii` (wired into tiling layout, gaps, hit-testing, and active hint) and clamps exclusive-zone panel blur capture |
| `patches/smithay/0001-output-logical-size-ceil.patch` | Vendored `smithay` layer-map and xdg-output logical size ceiling at fractional scale (matches `Space::output_geometry`) |
| `patches/cosmic-panel/0001-win7-superbar-gloss-background.patch` | `40 px` glossy Superbar background surface |
| `patches/cosmic-panel/0002-win7-tray-hover-framing.patch` | Unified Win7 tray hover framing (twin faded 1px vertical glass borders + bottom-anchored triangular glow spike, full panel height), ~25% narrower single-icon right-wing tray cells, and an explicit corner-radius self-glass marker on the Start menu popup |
| `patches/cosmic-panel/0003-fix-inverted-blur-hook-and-unset.patch` | Isolated fix for inverted `blur_hook` comparison and missing `unset_blur_region` commit hook in `ext_background_effect.rs` |
| `patches/cosmic-panel/0004-decouple-popup-dirty-and-render-order.patch` | Stops `dirty_popup` from dirtying/relayouting the Superbar and renders dirty popups ahead of the bar, skipping empty frame-0 popup commits |
| `patches/cosmic-panel/0005-dmabuf-v4-default-feedback.patch` | Advertises `zwp_linux_dmabuf_v1` v4 default feedback on the embedded panel server so `wgpu` applets pick the hardware GPU |
| `patches/cosmic-panel/0007-recreate-popup-egl-surface.patch` | Recreates popup EGL surfaces at the configured size instead of in-place `wl_egl_window_resize`, so the first popup frame after a configure does not draw into the stale placeholder back buffer and flash shadow-only |
| `patches/cosmic-workspaces/0001-aero-glass-overview.patch` | `cosmic-workspaces-epoch` overview: Aero glass sidebar rail and per-window glass cards (blur tracked on the outer card), shadowed icon+title headers, small Aero close buttons |
| `patches/cosmic-apps/0001-libcosmic-hide-headerbar-close-when-ssd.patch` | Vendored `libcosmic` `header_bar.rs` in `cosmic-settings` and `cosmic-files`: skips the inner `×` when `show_minimize()` and `show_maximize()` are both `false` (our SSD `CosmicTk` config), so only the Aero SSD caption cluster remains |
| `patches/cosmic-apps/0002-libcosmic-iced-skip-noop-present-and-damage.patch` | Vendored `libcosmic` `iced` in `aero-applets`: skips unchanged window presents (`wgpu` static scene snapshot + `tiny_skia` empty damage), sends partial `present_with_damage` rects, and deduplicates Wayland popup `wl_surface.frame()` callbacks |
| `patches/cosmic-apps/0003-libcosmic-layer-live-settings-after-surface-creation.patch` | Vendored `libcosmic`: create layer surfaces before applying live-settings blur so blur attaches cleanly |
| `patches/cosmic-notifications/0001-honor-config-anchor.patch` | Upstream bug fix: makes `cosmic-notifications` honor `NotificationsConfig.anchor` (`com.system76.CosmicNotifications/v1/anchor`) when no `CosmicAppletNotifications` panel/dock applet is present, at startup, and on live config updates; frame-pad and gap compensation live in `cosmic-comp` (`0025`/`0026`) |

## Non-negotiables for `patches/`

1. **Keep patches narrow and numbered:** Never fork `cosmic-comp`, `cosmic-panel`, or `cosmic-files`. Patches apply cleanly via `nix/overlays.nix` on pinned upstream sources until upstream COSMIC Epoch 3 region shaders arrive.
2. **Preserve DWM glass physics:** Keep the exact Win7 3-term additive colorization equation, screen-space reflection anchoring (so titlebar and `8 px` side borders never seam), and `0.40` inactive scaling documented in `.agents/skills/aero-design-reference/SKILL.md`.
3. **Preserve locked CSD browser geometry:** Do not regress the `8 px` hollow `ShadowShader` cutout or break seamless titlebar-to-side-border luminance parity on Chromium/Brave. Keep dark-wallpaper tab legibility via subtle frosted `colorBalance` / shimmer floor without turning bright-wallpaper glass opaque.
4. **Update hunk counts & tests cleanly:** When editing unified diffs by hand, verify `@@` hunk line counts and matching unit tests in `aero_config.rs` before building on `nix-pc`.
5. **Glass tint follows the live COSMIC theme accent:** Derive every client-side glass overlay from `theme.cosmic().accent_color()` with the shared `glass_overlay_stops` curve (`aero-common` `dwm.rs`). Never bake Sky, slate, or any other fixed blue RGB into a new glass surface.
6. **Universal popup frames live in `cosmic-comp`:** Applets and `cosmic-panel` submit popup content only; mark a self-glassed popup with an explicit protocol corner radius instead of adding a namespace exception.

## Verify

- **Never compile `cosmic-comp` on `belpointe-lenovo`** (fat-LTO `rustc` uses ~11.4 GiB RSS).
- On `nix-pc` only:
  ```bash
  nix build .#cosmic-comp
  ./scripts/stage2-visual-loop/visual-loop.sh
  ```
- Verify in an isolated nested compositor session with both SSD windows and CSD Chromium/Brave over dark and light wallpapers; never reboot `nix-pc` or kill `display-manager.service`.
