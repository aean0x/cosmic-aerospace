---
name: cosmic-aerospace-capture-1to1
description: "Run and tune COSMIC Aerospace 1:1 Windows 7 captures on the build host: package outputs, isolated cosmic config, Xvfb/grim, Start Menu, Brave/GTK CSD, and acceptance checks."
---

# COSMIC Aerospace 1:1 capture

Use when iterating on visual parity, regenerating `stage2-captures/*/cmp/` outputs, or validating Brave/GTK CSD glass.

## Build and run

- Build only changed packages: `nix build .#atp-assets -o result-atp-assets`, `.#aero-glass-assets -o result-aero-glass-assets`, `.#aero-applets -o result-applets`, `.#cosmic-panel -o result-panel`, `.#cosmic-comp -o result-comp`. Stage new patch files before building so Nix sees them in a dirty tree; regenerate a Nix patch after temp-tree edits and verify `git apply --check`.
- `bash scripts/stage2-visual-loop/capture-1to1.sh <out-dir>` runs an isolated nested session with foot windows and cosmic-term geometry, then `compare-1to1.py` into `<out-dir>/cmp`.
- `bash scripts/stage2-visual-loop/capture-start-menu.sh <out-dir>` opens the Start Menu at the orb, captures it, and runs `compare-start-menu.py`.
- Do not rebuild unrelated packages for a crate-only Start Menu or taskbar round.
- `_nested.sh` has fixed store tool fallbacks; if GC removed them, put `grim`, `xdotool`, `Xvfb`, and Pillow `python3` on `PATH`. Run capture scripts under the clean environment described in `.omp/skills/cosmic-nested-test-window/SKILL.md` so inherited display and config variables do not break nested compositor startup.

## Resolution and coordinates

- Nested cosmic-comp winit defaults to **1280x800** regardless of Xvfb screen size; `grim` captures 1280x800.
- The 40 px Superbar is `y=760..800`; Start Orb center is `(28, 780)`. Coordinates outside 1280x800 are ignored.
- Crop Start Menu comparisons from captured height (`y = sh - 542`, 258 at 800), not fixed y=1000 offsets.
- Seed config with `_nested.sh` helpers (`seed_standard_cosmic`, `seed_aero_glass`) instead of hand-copying live keys.

## Start Menu rendering checks

- The main popup `surface::action::app_popup` in `crates/aero-start/src/app.rs` needs an explicit view closure (`Some(Box::new(|app| ...))`); `None` leaves the popup blank while the orb still looks pressed.
- Pass `LiveSettings { blur: Some(false), .. }` (not `|_| Default::default()`) for the main menu popup; default blur covers an infinite rect and tints the transparent overhang strip. Verify pixel continuity across the overhang boundary.
- `on_escape()` must fold drawers and customizer, clear a non-empty search, then close the popup; orb click toggles. Send repeated Escapes in tests when search text is present.
- Start Menu geometry is driven by `StartConfig` (`popup_height`, `popup_width`, `sidebar_width`, `avatar_overhang`) and `crates/aero-start/src/config.rs` constants, not fixed old pixel sizes. Check current defaults and the acceptance crop.
- Keep context menus on their own controls; the orb keeps its Settings menu in `app.rs`. Do not wrap the whole glass body in one context menu or it swallows child right-clicks.
- Test with `nix develop -c cargo test -p aero-start`.

## Isolated capture config

- `cosmic-bg` reads `com.system76.CosmicBackground.{Light,Dark}/v1/all`; point both at Win7 wallpaper or a generated dark gradient for glass legibility.
- Keep `CosmicTheme.Light/v2/frosted_windows=true` for SSD frame blur; set `CosmicTheme.Dark/v2/frosted_windows=false` for cosmic-term and keep cosmic-comp `client_frosted=0` for SSD clients.
- `CosmicTheme.Dark/v1/icon_theme` must be `"Windows 7 Aero"` when panel background is Dark, or icons fall back to default COSMIC.
- Unset `DBUS_SESSION_BUS_ADDRESS` in capture or host tray items leak into StatusArea.
- `AERO_GLASS_ASSETS_DIR` points at the built `aero-glass-assets/share/aerospace`; add applet share directories to `XDG_DATA_DIRS`.

## Brave and GTK CSD validation

- Fresh Brave defaults to Classic and ignores GTK CSD. Write `{"extensions":{"theme":{"system_theme":1}}}` to `<profile>/Default/Preferences`, force `--ozone-platform=wayland --gtk-version=3`, and set `NIXOS_OZONE_WL=1` (the wrapper adds Wayland window decorations). Verify `/proc/<pid>/maps` includes `libgtk-3`.
- Mirror cosmic-config-writer for GTK3: take host `~/.config/gtk-3.0/gtk.css`, strip the old `AERO-WIN7-CSD-GLASS` block, and append the fresh `result-aero-glass-assets/share/aerospace/gtk-aero-csd-glass.css`; otherwise Chromium chrome falls back to opaque defaults.
- Missing minimize and maximize in nested Brave is a GSettings issue, not CSS. Seed `GSETTINGS_BACKEND=keyfile` and set `org.gnome.desktop.wm.preferences button-layout ':minimize,maximize,close'` in the isolated config.
- Chromium draws tab labels itself using headerbar foreground; `text-shadow` does not reach tab labels. A light translucent `background-color` on `headerbar.header-bar.titlebar` (alpha below 1 to keep translucency) is painted by Chromium and frosts the strip. Keep native GTK3 CSD rules scoped to `headerbar.titlebar:not(.header-bar)`.
- Launch Brave and Seahorse with `setsid` and clean up the whole process group; killing only the Nix wrapper leaves orphan browser processes. `WaylandWindowDecorations` feature flags may be absent in newer Brave builds; rely on `system_theme:1` plus GTK3.

## Verify

- Inspect `cmp/*.png`: terminal interior uniform `#1b1b1b`, red active Close in front windows, crisp 32 px task icons, 5-bar Wi-Fi stairs, tray order Status -> Network -> Audio -> Clock -> Show Desktop, centered terminal with all four SSD borders.
- Start Menu: high pixel stddev in the menu region, expected `cmp-sm-*.png` sheets, visible left white pane, right glass pane, search box, and Shut down, no ghost strip at the overhang, and no gap at the Superbar junction.
