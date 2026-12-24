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
| `patches/cosmic-comp/0008-win7-popup-drop-shadows.patch` | Compositor-level Aero `ShadowShader` drop shadows behind layer-shell panel popups (previews, Jump Lists, Start Menu, and all COSMIC applet popovers) with inset-blur hugging and tooltip filtering |
| `patches/cosmic-panel/0001-win7-superbar-gloss-background.patch` | `40 px` glossy Superbar background surface |
| `patches/cosmic-panel/0002-win7-tray-hover-framing.patch` | Unified Win7 tray hover framing (twin faded 1px vertical glass borders + bottom-anchored triangular glow spike, full panel height), ~25% narrower single-icon right-wing tray cells, and universal Win7 Aero glass framing (1px dark bevel + 7px translucent glass + 1px white highlight + 7px taskbar clearance + backdrop blur/corners) around stock COSMIC applet popups without double-framing `com.aerospace.*` flyouts |
| `patches/cosmic-apps/0001-libcosmic-hide-headerbar-close-when-ssd.patch` | Vendored `libcosmic` `header_bar.rs` in `cosmic-settings` and `cosmic-files`: skips the inner `×` when `show_minimize()` and `show_maximize()` are both `false` (our SSD `CosmicTk` config), so only the Aero SSD caption cluster remains |

## Non-negotiables for `patches/`

1. **Keep patches narrow and numbered:** Never fork `cosmic-comp`, `cosmic-panel`, or `cosmic-files`. Patches apply cleanly via `nix/overlays.nix` on pinned upstream sources until upstream COSMIC Epoch 3 region shaders arrive.
2. **Preserve DWM glass physics:** Keep the exact Win7 3-term additive colorization equation, screen-space reflection anchoring (so titlebar and `8 px` side borders never seam), and `0.40` inactive scaling documented in `.agents/skills/aero-design-reference/SKILL.md`.
3. **Preserve locked CSD browser geometry:** Do not regress the `8 px` hollow `ShadowShader` cutout or break seamless titlebar-to-side-border luminance parity on Chromium/Brave. Keep dark-wallpaper tab legibility via subtle frosted `colorBalance` / shimmer floor without turning bright-wallpaper glass opaque.
4. **Update hunk counts & tests cleanly:** When editing unified diffs by hand, verify `@@` hunk line counts and matching unit tests in `aero_config.rs` before building on `nix-pc`.

## Verify

- **Never compile `cosmic-comp` on `belpointe-lenovo`** (fat-LTO `rustc` uses ~11.4 GiB RSS).
- On `nix-pc` only:
  ```bash
  nix build .#cosmic-comp
  ./scripts/stage2-visual-loop/visual-loop.sh
  ```
- Verify in an isolated nested compositor session with both SSD windows and CSD Chromium/Brave over dark and light wallpapers; never reboot `nix-pc` or kill `display-manager.service`.
