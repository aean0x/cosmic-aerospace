---
name: aero-design-reference
description: Design & styling reference library for aerospace. Load before any visual, shader, theme, CSS, asset, or COSMIC applet change.
---

# Aero Design & Styling Reference

Use this skill before editing any shader, frame geometry, `CosmicTheme/v2` token, GTK/Qt CSS, icon/bitmap asset, or `crates/aero-*` UI code.

## Product Direction

- **North Star:** **"Alternate-Universe Windows 8 — Evolved Aero"** — balance modern HiDPI UI sensibilities with unmistakable Windows 7 Aero visual DNA (glass depth, specular double-bevels, luminous feedback, airy inactive states, smooth physical motion) on COSMIC's canvas.
- **80/20 Brake:** Keep ~80% authentic Win7 Aero grammar (three-term additive glass, continuous screen-space shimmer, `45%` split-gloss controls, cool-neutral `#F0F0F0`/`#FFFFFF` chrome, navy `#003399` headings) with ~20% modern restraint (crisp HiDPI vectors/shaders, dark-wallpaper legibility, `~150 ms` motion at `0%` idle CPU, native COSMIC scaling). Never flatten Aero into generic flat Material/Fluent.

## Reference Library Map

| If you are touching... | Read first |
| --- | --- |
| Glass shader, blur, colorization, shimmer parallax, frame bevels, drop shadows | [`rules/01-glass-and-materials.md`](./rules/01-glass-and-materials.md) and [`rules/AERO_PLUS_DWM_LIBRARY.md`](./rules/AERO_PLUS_DWM_LIBRARY.md) |
| Glass color presets, app surfaces, typography, `CosmicTheme/v2` / GTK / Qt tokens | [`rules/02-color-and-surface-system.md`](./rules/02-color-and-surface-system.md) and [`rules/UPSTREAM_COSMIC_TOKENS.md`](./rules/UPSTREAM_COSMIC_TOKENS.md) |
| Buttons, caption clusters, tabs, menus, listviews, inputs, progress bars, scrollbars, taskbar items | [`rules/03-controls-and-component-grammar.md`](./rules/03-controls-and-component-grammar.md) |
| Architecture boundaries, COSMIC surface invariants, DPI/context-menu inheritance, Chromium CSD scoping, assets, host split | [`rules/04-cosmic-implementation-guardrails.md`](./rules/04-cosmic-implementation-guardrails.md) |
| Source provenance & primary DWM references | [`SOURCE.md`](./SOURCE.md) |

## Pre-Edit Checklist

1. **Classify the surface:** Glass (compositor frame, Superbar, Start/flyout shell) follows [`rules/01-glass-and-materials.md`](./rules/01-glass-and-materials.md); opaque app chrome follows `02` and `03`.
2. **Screen-space reflections only:** Never paint glass shimmer per-widget; keep reflections anchored in compositor screen-space across the full frame mask so titlebar and `8 px` side borders never seam.
3. **Inherit from COSMIC:** Never hardcode DPI/scale or override COSMIC's context-menu surface/text colors.
4. **Scope Chromium GTK3 CSS:** Target Chromium's `.header-bar` in GTK3 only, exclude `gtk-4.0`, and verify against a native GTK3/GTK4 CSD app.
5. **Respect no-fork & asset gates:** Never fork COSMIC, `libcosmic`, `cosmic-files`, or Chromium/Brave. Prefer vector/shader/CSS; any AI-upscaled bitmap requires explicit owner side-by-side (**Original vs. New**) sign-off before commit.
