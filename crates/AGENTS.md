# AGENTS.md — Rust COSMIC Applets (`crates/`)

Read root `AGENTS.md`, `reference/PERFORMANCE_GUIDE.md`, and `.agents/skills/aero-design-reference/SKILL.md` before editing any crate.

## Crate map

| Crate | Responsibility |
| --- | --- |
| `crates/aero-common/` | Shared core (`lib.rs`: tracing via `init_tracing!()`, Wayland subscription/layer-shell macros, atomic config IO), DWM colorization & accent shading (`dwm.rs`: `accent_shade`, `color.rs`), live theme & popup colors (`theme.rs`: `PopupColors`, `btn_style`, `action_btn_class`, `sync_live_theme_task`), config & pins (`config.rs`, `tasks_config.rs`, `pins.rs`, `panel.rs`), UI & glass (`ui.rs`, `glass_tile.rs`, `context_menu.rs`, `task_menu.rs`, `radial_glow.rs`, `preview_layout.rs`, `workspace_preview.rs`, `animation.rs`, `icons.rs`), IPC & capture (`peek.rs`, `minimize.rs`, `screencopy.rs`, `process.rs`) |
| `crates/aero-start/` | Distro Start orb, 3-column Evolved Aero Start Menu, `pop-launcher` IPC search, XDG catalog/places/recent files, `--toggle` socket, power rail |
| `crates/aero-tasks/` | Superbar task pills, `CombineWhenFull` grouping, drag-to-reorder, live thumbnail strip, Wayland toplevel management |
| `crates/aero-clock/` | Tray clock, calendar popup, and notifications center/puck |
| `crates/aero-show-desktop/` | Right-edge Show Desktop / Aero Peek sliver with bottom-right `wlr-layer-shell` Fitts corner hitbox |
| `crates/aero-workspaces/` | Superbar recessed Aero glass workspace tiles (auto-follow + overflow, hover preview, ext-workspace activate/scroll) |
| `crates/aero-alttab/` | Resident Aero Alt-Tab switcher daemon & centered overlay (live screencopy thumbnails, MRU order, compositor-framed glass pane) |
| `crates/aero-clipboard/` | Aero glass clipboard history tray applet (`wl-paste` watcher, pin/delete/clear) |

## Crate invariants

1. **Reuse `aero-common` first:** Never duplicate DWM colorization, accent parsing, tracing setup (`aero_common::init_tracing!()` is enforced by `scripts/proofread.sh` Gate 7), tray hover slots, pointer subscriptions, context menus, glow, Peek/minimize IPC, easing, preview cards/hover-delay constants, or screencopy in an individual applet; when two applets share a timing or geometry value, import the constant from `aero-common`.
2. **Submit popup content only:** `cosmic-comp` draws one unified Aero glass pane (blurred backdrop, corner glow, bevels, hollow drop shadow) behind every floating Top/Overlay layer surface (`aero-alttab`, launcher, OSD) and depth-1 layer popup (toasts, clock, clipboard, previews, tray menus). Self-glazed popups (Start menu) opt out of external padding with a nonzero protocol corner radius and share the same compositor glass-pane shader on their inset blur rect.
3. **Inherit COSMIC tokens & follow `PERFORMANCE_GUIDE.md`:** Never hardcode DPI/scale, context-menu surface/text colors, or fixed blue tint; use `wgpu` for animated/resized surfaces (except `aero-tasks` static-opacity partial-damage path).

## Verify

- Never run `cargo` or `nix build` on an edit-only host.
- On `nix-pc` only: `cargo test --workspace` and `nix build .#aero-applets`, plus an isolated nested screenshot via `scripts/stage2-visual-loop/` for visible UI changes.
