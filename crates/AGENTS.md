# AGENTS.md — Rust COSMIC Applets (`crates/`)

Read root `AGENTS.md` and `.agents/skills/aero-design-reference/SKILL.md` before editing any crate.

## Crate map

| Crate | Responsibility |
| --- | --- |
| `crates/aero-common/` | Shared core (`lib.rs`: tracing, Wayland subscription/layer-shell macros, atomic config IO), DWM colorization (`dwm.rs`, `color.rs`), config & pins (`config.rs`, `tasks_config.rs`, `pins.rs`, `panel.rs`), UI & glass (`ui.rs`, `glass_tile.rs`, `context_menu.rs`, `radial_glow.rs`, `preview_glass.rs`, `preview_layout.rs`, `workspace_preview.rs`, `animation.rs`, `icons.rs`), IPC & capture (`peek.rs`, `minimize.rs`, `screencopy.rs`, `process.rs`) |
| `crates/aero-start/` | Distro Start orb (300ms fade, click-close grace), Cinnamon-inspired 3-column Evolved Aero Start Menu v2, `pop-launcher` IPC search, XDG catalog/places/recent files, `--toggle` socket, power rail |
| `crates/aero-tasks/` | Superbar task pills, `CombineWhenFull` grouping, 1:1 smooth drag-to-reorder (`reorder.rs`), live thumbnail strip (shared `aero_common::preview_layout`), Wayland toplevel management (`wayland.rs`, capture via `aero_common::screencopy`) |
| `crates/aero-clock/` | Tray clock, calendar popup, and notifications center/puck |
| `crates/aero-show-desktop/` | Right-edge Show Desktop / Aero Peek sliver with native `wlr-layer-shell` bottom-right Fitts corner hitbox (`corner_hitbox.rs`) |
| `crates/aero-workspaces/` | Superbar recessed Aero glass workspace tiles (auto-follow up to 4 + overflow icon, hover preview, ext-workspace activate/scroll) |
| `crates/aero-alttab/` | Resident Windows 7 Aero Alt-Tab switcher daemon & overlay (live screencopy thumbnails via `aero-common::screencopy`, MRU order) |
| `crates/aero-clipboard/` | Aero glass clipboard history tray applet (pin/delete/clear, `wl-paste` watcher, shared `ui::tray_hover_handle`) |

## Non-negotiables for `crates/`

1. **Reuse `aero-common` first:** Never duplicate DWM colorization math, accent parsing, context-menu styling, radial glow rendering, Peek signaling, animation easing, preview glass frames, preview card layout/styling, or screencopy thumbnail capture in an individual applet. Follow `reference/PERFORMANCE_GUIDE.md`.
2. **Inherit DPI, density, and context-menu colors from COSMIC:** Never hardcode fixed pixel assumptions that break HiDPI scaling, and never override COSMIC's context-menu surface/text tokens with static mismatched colors.
3. **Never fork `libcosmic`:** Work within upstream `libcosmic` / `CosmicTheme/v2` APIs. Note missing theme tokens (e.g., 2-stop gradients, hover borders) as upstream contribution candidates in the PR body.
4. **Live accent & dark-mode parity:** Prefer `aero_common::dwm::glass_overlay_stops(accent)` and live COSMIC theme tokens over hardcoded static blue-teal flyout gradients.
5. **Respect asset sign-off gates:** Prefer vector/shader/CSS icons and borders; never commit an AI-upscaled bitmap asset without explicit owner side-by-side (**Original vs. New**) approval.

## Verify

- **Never run `cargo build` or `cargo test` on `belpointe-lenovo`.**
- On `nix-pc` only:
  ```bash
  cargo test --workspace
  nix build .#aero-applets
  ```
- For visible panel/menu/taskbar changes, capture an isolated nested-session screenshot via `scripts/stage2-visual-loop/` verifying DPI scaling and context-menu color inheritance.
