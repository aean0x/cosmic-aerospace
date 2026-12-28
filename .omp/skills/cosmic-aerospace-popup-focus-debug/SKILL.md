---
name: cosmic-aerospace-popup-focus-debug
description: "Debug and fix keyboard focus or sticky modifiers in COSMIC Aerospace panel applet popups, especially the AeroStart menu."
---

# Cosmic Aerospace Start Menu popup focus

Use for keyboard focus, typing, or sticky-modifier bugs in `crates/aero-start` or cosmic-panel proxied applet popups.

## Root causes and fixes

1. **Panel inner focus is cleared when host popup gets keyboard enter.**
   - cosmic-panel outer `KeyboardHandler::enter` misses `c_popup` in `proxied_layer_surfaces`, calls `space.keyboard_enter()` which returns `None`, and loses inner popup focus.
   - Fix in `patches/cosmic-panel`: add `SpaceContainer::inner_popup_surface_for_c_popup` mapping `popup.popup.c_popup.wl_surface()` to `popup.s_surface.wl_surface()` and use it from `client/handlers/keyboard.rs::enter`.

2. **Pointer release steals focus back to the panel applet surface.**
   - `client/handlers/pointer.rs` Release calls `kbd.set_focus` after `space.handle_button(...)` has returned the main applet surface.
   - Fix: add `SpaceContainer::has_active_popup()` and skip both release `kbd.set_focus` calls while a popup is open.

3. **Super/IPC open has no client-side grab serial.**
   - iced only sends `xdg_popup.grab` when it has `latest_button_serial`, a touch serial, or `last_kbd_press`; a global Launcher shortcut gives none.
   - AeroStart must request grab (`open_fresh(true)` or `open_popup(true)`).
   - Panel patch adds `grab_forwarded` to `PanelPopup` and `SpaceContainer::force_keyboard_popup_grab`; for AeroStart popups, forward the host grab during first inner popup commit before `dirty_popup()` maps the outer popup. Reuse `PanelSpace::client_name_by_id` rather than duplicating client lookup.

4. **Sticky Ctrl after Ctrl+A while popup is open.**
   - The libcosmic and iced version used here skips `WindowEvent::ModifiersChanged` with empty state when `has_popup(window_id)` is true, which affects the main panel window.
   - Keep keyboard focus on the popup surface; its modifier path works. Do not patch libcosmic; no-fork boundary.

## Build and test traps

- Patch generation must use the nixpkgs cosmic-panel source after existing patches, not the cargo checkout revision. Copy the store source, `chmod -R u+w`, apply existing patches in order, then edit and `git diff`.
- New patch files must be staged (`git add`) for Nix flake builds to see them in a dirty tree.
- Debugging `iced_winit` from its cargo checkout requires `cargo clean -p iced_winit` and verifying the marker exists in `target/debug/aero-start`; `cargo clean -p libcosmic` is not enough.
- Nested tests use `result-panel/bin/cosmic-panel` when present. Put a debug `aero-start` build on the isolated PATH (for example, a symlink to `target/debug/aero-start`).
- One Escape on a non-empty Start search clears the query only; Escape also folds open drawers and customizer. Send repeated Escapes before testing menu close.
- Verify click-open flow (fire, Ctrl+A, Backspace, cat), IPC toggle flow (term), Escape close, toggle close, and click-outside close with fresh screenshots.
