# AGENTS.md — Compositor, Panel & Applet Patches (`patches/`)

Read root `AGENTS.md`, `reference/patch-surface.md`, and `.agents/skills/aero-design-reference/SKILL.md` before editing any patch.

## Patch inventory (20 patches across 7 upstream repos)

Pure upstreamable fixes sit first in each series with zero Aero code; Aero features live in isolated new modules with thin upstream hooks.

| Patch | Scope |
| --- | --- |
| `patches/cosmic-comp/0001-upstream-layer-scale-and-minimize-order.patch` | Upstream bug fix: layer-surface `OutputId::namespace_for_workspace`, layer-popup fractional scale, floating recalculate, and maximize-restore order |
| `patches/cosmic-comp/0002-upstream-x11-workarea-and-toast-clamp.patch` | Upstream bug fix: XWayland `_NET_WORKAREA` (conditional on layer change), maximized X11 workarea clamp, override-redirect toast clamp, and full margins |
| `patches/cosmic-comp/0003-upstream-honor-workspace-rename.patch` | Upstream feature: advertise `WorkspaceCapabilities::Rename` and handle `zcosmic_workspace_handle_v2::Request::Rename` |
| `patches/cosmic-comp/0004-upstream-fractional-output-and-popup-workarea.patch` | Upstream bug fix: fractional-scale logical output ceiling (`to_i32_ceil`) and layer-popup work-area constraint |
| `patches/cosmic-comp/0005-upstream-dragged-windows-below-top-layer.patch` | Upstream bug fix: z-order `CosmicElement::MoveGrab` beneath Top-layer panels |
| `patches/cosmic-comp/0006-upstream-hold-client-buffers-until-vblank.patch` | Upstream bug fix: retain KMS sampled client buffers until `on_vblank` for explicit-sync drivers (NVIDIA) and expose `ClippedSurfaceRenderElement` storage |
| `patches/cosmic-comp/0007-aero-glass-blur-and-shaders.patch` | Aero blur engine, grow-only FBOs, software-GL cap, GL target restore, popup fade, shadow cutout/cache, `aero_config.rs`, `aero_shaders.rs`, `aero_popup_fade.rs`; loads all 5 GLSL shaders from `assets/shaders/` |
| `patches/cosmic-comp/0008-aero-window-and-layer-glass-frames.patch` | SSD/CSD window glass frames, caption sprites & hover glow, universal floating layer/popup glass frames, SSD enforcement, and tiled/maximized parity (`aero_decorations.rs`, `aero_frame.rs`, `aero_layer_glass.rs`) |
| `patches/cosmic-comp/0009-aero-window-animations-and-minimize.patch` | Aero open/close/minimize/unminimize curves, taskbar minimize-origin IPC, and animated snap preview (`aero_minimize.rs`, `floating/aero_anim.rs`, `grabs/aero_snap.rs`) |
| `patches/cosmic-comp/0010-aero-peek.patch` | Desktop Aero Peek Unix socket IPC and wireframe glass sheets (`aero_peek.rs`) |
| `patches/smithay/0001-output-logical-size-ceil.patch` | Upstream bug fix (vendored `smithay`): `.to_i32_ceil()` for layer-map and `xdg-output` fractional logical sizes |
| `patches/cosmic-panel/0001-upstream-panel-popup-and-dmabuf-fixes.patch` | Upstream bug fixes: `blur_hook` inversion + `unset_blur_region`, decoupled `dirty_popup` + frame-0 skip, dmabuf v4 default feedback, popup keyboard focus preservation, and popup EGL surface recreation |
| `patches/cosmic-panel/0002-aero-superbar-and-tray-framing.patch` | Superbar 2 px edge bevel, transparent glass fill, narrow tray cells, unified tray hover framing, Start self-glass marker, and shortcut grab forwarding (`space/aero_tray.rs`) |
| `patches/cosmic-notifications/0001-honor-config-anchor.patch` | Upstream bug fix: honor `NotificationsConfig.anchor` at startup and on live config updates when no notifications applet is in a panel |
| `patches/cosmic-workspaces/0001-upstream-inline-workspace-rename.patch` | Upstream feature: click-to-rename workspace labels via `zcosmic_workspace_handle_v2::rename` |
| `patches/cosmic-workspaces/0002-aero-glass-overview.patch` | Overview glass sidebar/cards, non-overlapping blur strips, shadowed labels, and Aero close/pin buttons (`src/aero.rs`) |
| `patches/cosmic-applets/0001-audio-middle-click-mute.patch` | Upstream feature: middle-click mute toggle on `cosmic-applet-audio` tray icon |
| `patches/cosmic-apps/0001-libcosmic-hide-headerbar-close-when-ssd.patch` | Vendored `libcosmic` (`cosmic-settings`, `cosmic-files`): hide inner `×` when SSD disables minimize and maximize |
| `patches/cosmic-apps/0002-libcosmic-iced-skip-noop-present-and-damage.patch` | Upstream perf fix (vendored `iced` in `aero-applets`, `cosmic-applets`): skip unchanged presents, send partial damage, and deduplicate Wayland frame callbacks |
| `patches/cosmic-apps/0003-libcosmic-layer-live-settings-after-surface-creation.patch` | Upstream bug fix (vendored `libcosmic` in `aero-applets`): create layer surface before attaching live-settings blur |

## Non-negotiables for `patches/`

1. **Keep patches narrow, isolated, and zero-fuzz:** Never fork upstream COSMIC repos. Put Aero logic in isolated new modules (`aero_*.rs`, `aero.rs`, `aero_tray.rs`) and keep GLSL shaders in `assets/shaders/`. Every patch must pass `git apply --check --whitespace=error` with zero fuzz.
2. **Preserve DWM glass physics:** Keep the Win7 3-term additive colorization equation, screen-space reflection anchoring, and `0.40` inactive scaling in `.agents/skills/aero-design-reference/SKILL.md`.
3. **Preserve locked CSD browser geometry:** Keep the hollow `ShadowShader` cutout, translucent headerbar height inspection, and seamless titlebar-to-side-border luminance parity on Chromium/Brave/Firefox.
4. **Glass tint follows the live COSMIC theme accent:** Derive every client-side glass overlay from `theme.cosmic().accent_color()` with the shared `glass_overlay_stops` curve (`aero-common` `dwm.rs`).
5. **Universal popup frames live in `cosmic-comp`:** Applets and `cosmic-panel` submit popup content only; self-glassed popups opt out with an explicit protocol corner radius.

## Verify

- **Never compile `cosmic-comp` on an edit-only host** (fat-LTO `rustc` uses ~11.4 GiB RSS).
- On `nix-pc`: `nix build .#cosmic-comp .#cosmic-panel .#cosmic-workspaces-epoch .#aero-glass-assets` and `./scripts/stage2-visual-loop/visual-loop.sh` (nested session only; never reboot `nix-pc` or kill `display-manager.service`).
