# Fluent with Aero Glass

Design standard for COSMIC Aerospace: **"Fluent with Aero Glass elements" — Aero where possible, Fluent where not.**

Modern toolkits (GTK 4, Qt 6, WinUI-style apps) already speak Fluent. Fluent's neutral tones sit close to Aero's, so they clash far less than flat Metro. Keep authentic Aero glass on every surface we control, and let surfaces we only lightly restyle stay Fluent, nudged toward Aero.

## Surface and material hierarchy

| Surface | Treatment |
| --- | --- |
| Shell chrome, SSD frames, taskbar, popups and flyouts | **Aero Glass.** `cosmic-comp` live blur + live COSMIC accent tint + the 62% `framecornereffect.png` top-left corner glow, drawn through `aero_common::preview_glass::preview_glass_frame` (pass `Some(height)` for fixed frames, `None` to shrink to fit). **Flat vertical linear-gradient glass frames are forbidden.** |
| Tabbed CSD titlebars (Firefox, OpenXplorer) | **Aero Glass tab strip.** Transparent CSD `headerbar` + `cosmic-comp` blur behind the CSD header and a feathered halo, so tabs sit directly on live glass. Role inspired by Fluent *Mica Alt*, which tints tabbed titlebars more strongly. |
| App body and navigation panes | **Fluent two-layer neutral surfaces.** Mica-inspired recessed base + elevated content/card layer (`LayerFillColorDefaultBrush`: `#80FFFFFF` light, `#4D3A3A3A` dark), nudged cooler and clearer so it harmonizes with Aero glass instead of clashing like Metro. |
| Modal backdrops | **Smoke** dim scrim (Fluent / standard COSMIC). |

Fluent material references: [Acrylic](https://learn.microsoft.com/en-us/windows/apps/design/style/acrylic) (blur + tint + luminosity + noise; our Aero Glass plays this role) and [Mica](https://learn.microsoft.com/en-us/windows/apps/design/style/mica).

## Geometry and corner radii

Source: [Geometry in Windows 11](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/geometry).

- **8 px** (`OverlayCornerRadius`): top-level windows, flyouts, menus, dialogs. Aligns with the 7–8 px Aero glass outer frame.
- **4 px** (`ControlCornerRadius`): in-page controls (buttons, inputs, checkboxes, list rows) and tooltips.
- **0 px**: straight edges flush against another straight edge (maximized windows, docked panes).

## Color and accent

Source: [Color in Windows](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/color).

- Depth, in both light and dark modes: darker = recessed background; lighter/brighter = elevated interactive surface.
- Derive the accent ramp (`Light1/2/3`, `Dark1/2/3`) from the live COSMIC theme accent. Never hardcode blue.
- Aero tilt for Fluent/GTK/Qt surfaces: a crisp 1 px specular inner highlight on the top edge plus a subtle 1 px dark outer stroke, with cool-neutral layer fills.

## Typography and motion

- Font: **Segoe UI Variable** — weights 300 Light, 350 Semilight, 400 Regular, 600 Semibold, 700 Bold; optical sizing 8–36 pt.
- Durations: 83 ms opacity fade; 167 ms fast entrance/exit; 250 ms normal control; 333 ms larger transitions. See [Timing and easing](https://learn.microsoft.com/en-us/windows/apps/design/motion/timing-and-easing) and [Motion](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/motion).
- Curves: `cubic-bezier(0, 0, 0, 1)` entrances/exits; `cubic-bezier(0.55, 0.55, 0, 1)` point-to-point moves and resizes; `cubic-bezier(1, 0, 1, 1)` soft exits. These sit beside the existing 140–150 ms Aero hover/popup timings.
