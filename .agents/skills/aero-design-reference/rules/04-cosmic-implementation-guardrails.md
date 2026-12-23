# 04 — COSMIC Implementation Guardrails

*Standing architectural and engineering boundaries for `aerospace` — Achaean Engineering LLC (`achaean.dev`). Every PR and coding-agent pass must satisfy these rules.*

## 1. No-Fork Architectural Boundaries

- **Stay inside supported extension points:**
  - Theme tokens via `CosmicTheme/v2` + `apply_theme_global`
  - User-session deployment via Home Manager `home.activation`
  - Audio via native freedesktop / COSMIC sound theme
- **Never fork:**
  - COSMIC desktop core
  - `libcosmic` (even where it hardcodes `show_close = true` CSD button; track Aero gradient/hover-border engine styling as a **future upstream contribution** in `docs/UPSTREAM_COSMIC_TOKENS.md`, never a fork)
  - `cosmic-files` (desktop mode hardcodes opaque icon cards with no text drop-shadow — accept the upstream limit rather than forking)
  - Chromium / Brave
- **Compositor/panel patch exception:** Keep only narrow, numbered Nix patch overlays in `patches/` (`cosmic-comp`, `cosmic-panel`, `cosmic-applets`) until upstream COSMIC Epoch 3 region shaders land.

## 2. Inheritance Rule (DPI, Density & Context Menus)

- All `aero-*` applets and `aero-common` components **must inherit DPI, display scale, and interface density** directly from COSMIC. Never dictate or overwrite COSMIC's global UI sizing settings.
- Context menus in `aero-common` / `aero-*` applets **must inherit both sizing/DPI and colors directly from COSMIC's theme** rather than overriding them with hardcoded menu colors or pixel sizes.

## 3. SSD vs. GTK CSD Scoping Rule

- **Unified glass framing:** Render blur, 3-term additive colorization, and `13%` screen-space shimmer reflections in `cosmic-comp` across the entire glass frame (titlebar + `8 px` side/bottom borders) so SSD and CSD frames share identical luminance and 1 px outer/inner bevels.
- **Strict Chromium GTK CSS scoping:** Chromium's `NavButtonProviderGtk` needs synthetic margin/spacing adjustments that break native GTK3/GTK4 `HeaderBar` apps if placed in global `gtk.css`. Scope every Chromium-specific GTK rule strictly to Chromium's `.header-bar` selector in `gtk-3.0`, exclude it from `gtk-4.0`, and verify against a native GTK CSD app.
- **No full-bar white haze on Chromium CSD:** Use `TEXTGLOW` strictly on SSD titlebars and native GTK `.title` labels; rely on `cosmic-comp`'s subtle frosted `colorBalance` / shimmer floor for dark-wallpaper tab legibility in Chromium/Brave without turning bright-wallpaper glass opaque.

## 4. 80/20 Evolved Aero Asset & Shader Rule

- **Vector / shader / CSS first:** Recreate Win7 Aero bevels, split-gloss gradients, glass shaders, and icons cleanly in vector/shader/CSS so HiDPI scaling stays razor-sharp under the "Alternate-Universe Windows 8 — Evolved Aero" direction.
- **Bitmap upscale gate:** Whenever a legacy 2009 bitmap must be AI-upscaled or regenerated (e.g., Start orb or button sprites), **never commit without explicit owner side-by-side (Original vs. New) visual sign-off**.

## 5. Build, Verification & Host Discipline

| Host | Role | Hard Limits |
| --- | --- | --- |
| `belpointe-lenovo` (edit host) | Planning, code edits, `scripts/proofread.sh`, `git push` | **Zero** `cargo` or `nix` builds (fat-LTO `cosmic-comp` `rustc` uses `~11.4 GiB` RSS and can OOM) |
| `nix-pc` (build & test host) | All Rust/Nix compilation, isolated nested-session visual verification, `nixos-rebuild switch` | **Never** reboot `nix-pc`, kill `display-manager.service`, or touch live desktop windows |

## 6. Native COSMIC `epoch-1.12.0` Surface Invariants

- **`CosmicTheme/v2` & Builder parity:** Keep Light `transparent_primary` / `transparent_secondary` tiered to refractive frost (`D8 -> E6 -> EB`), Dark `palette.accent_blue` at Evolved Aero sky (`#3AA0FFFF`), and Dark `control_tint` at `Some("#2D567EFF")`, mirrored in both `CosmicTheme.{Light,Dark}/v2` and `CosmicTheme.{Light,Dark}.Builder/v2`.
- **Edge-anchored Superbar:** Keep `cosmic-panel` full-width and edge-anchored (`anchor_gap = false`, `margin = 0`) with `keep_style_on_maximize = true`; use `padding_override` / `border_radius_override` (never deprecated `padding` / `border_radius`).
- **Non-intrusive seeding:** Seed `CosmicNotifications/v1/anchor = BottomRight` and `CosmicComp/v1/edge_snap_threshold = 8` only when unset, write `CosmicComp/v1/cursor_size = Some(cfg.cursorSize)`, and never overwrite user `CosmicFiles/v1` preferences.
- **Corner glow default:** Keep `enable_corner_glow = true` across defaults paired with the `0.62` shader multiplier (`AERO_CORNER_GLOW_INTENSITY = 0.62`), while keeping `programs.aerospace.glass.enableCornerGlow` configurable.
- **Cross-toolkit applet cohesion:** Prefer `aero_common::dwm::glass_overlay_stops(accent)` and live COSMIC theme tokens over hardcoded static flyout stops so Light and Dark modes stay cohesive.
