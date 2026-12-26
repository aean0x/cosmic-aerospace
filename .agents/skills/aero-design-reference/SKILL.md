---
name: aero-design-reference
description: Design & styling reference for COSMIC Aerospace. Load before any visual, shader, theme, CSS, asset, or COSMIC applet change.
---

# Aero Design & Styling Reference

Use this skill before editing any shader, frame geometry, `CosmicTheme/v2` token, GTK/Qt CSS, icon/bitmap asset, or `crates/aero-*` UI code. Constants come from Windows 7 DWM reverse-engineering ([OpenGlass](https://github.com/ALTaleX531/OpenGlass) `@e1072deb`, [DWMBlurGlass](https://github.com/Maplespe/DWMBlurGlass) `@e3a160c8`, [dwm_colorization_calculator](https://github.com/ALTaleX531/dwm_colorization_calculator) `@3ae8e971`), [7.css](https://github.com/khang-nd/7.css), and the Microsoft Learn UX guidelines.

## Product direction

- **North Star:** "Alternate-Universe Windows 8 — Evolved Aero": modern HiDPI sensibilities with unmistakable Windows 7 Aero DNA (glass depth, specular double-bevels, luminous feedback, airy inactive states, smooth physical motion).
- **80/20 brake:** ~80% authentic Win7 Aero grammar (three-term additive glass, screen-space shimmer, `45%` split-gloss controls, cool-neutral `#F0F0F0`/`#FFFFFF` chrome, navy `#003399` headings) and ~20% modern restraint (crisp HiDPI vectors/shaders, dark-wallpaper legibility, `~150 ms` motion, `0%` idle CPU, native COSMIC scaling). Never flatten Aero into generic Material/Fluent.

## Glass & materials

Win7 Aero glass is a three-term additive composite, not a single alpha tint:

```glsl
float L = dot(B.rgb, vec3(0.2126, 0.7152, 0.0722));   // Rec.709 luminance of blurred backdrop B
vec3 result = blurBalance      * B.rgb
            + L                * (afterglow.rgb * afterglowBalance)
            + coverage         * (color.rgb     * colorBalance)
            + (1.0 - coverage) * fallback.rgb;
```

| Sky default | Value | Role |
| --- | --- | --- |
| `ColorizationColor` / `Afterglow` | `0x6B74B8FC` (`#74B8FC`, alpha `42%`) | Base RGB; alpha drives the `themecpl.dll` balance curves |
| `colorBalance` | `0.08` | Direct additive tint; the only light over pure black |
| `afterglowBalance` | `0.43` | Replaces lost backdrop chroma with monochrome Aero-tinted luminance |
| `blurBalance` | `0.49` | Pass-through backdrop weight (`color + afterglow + blur == 1.0`) |
| `GlassReflectionIntensity` | `0.50` | Scales the reflection overlay |
| `OpaqueBlend` fallback | `false` (`0xFFDFDFDF` when `true`) | Forces `blurBalance = 0` over a light-gray base |

Intensity slider (`alpha` in `[10%, 85%]`): `balance = clamp((240 * alpha - 1530) / 459, opaque ? 10 : 5, opaque ? 100 : 125)`, then split into the three balances per the `themecpl.dll` curve.

**Active vs. inactive:** `effectiveColorBalance = colorBalance * colorizationOpacity`; `effectiveBlurBalance = 1.0 - (1.0 - blurBalance * (1.0 - baseColor.a)) * colorizationOpacity`. Active `colorizationOpacity = 1.00` (Sky `0.080` / `0.490`); inactive `0.40` (Sky `0.032` / `0.796`). Inactive frames look lighter because `blurBalance` rises, not because of a gray overlay. Keep the transparent maximized base `0x00000000`.

**Tint source:** Client-side glass overlays (Start menu, taskbar previews, flyouts, workspace overview) take their hue from the live COSMIC theme accent (`theme.cosmic().accent_color()`), converted with `aero_common::dwm::glass_overlay_stops(Some(accent))`. The Sky row above is the stock Win7 preset reference, not a color to hardcode into new surfaces.

**Blur:** Gaussian `σ = 3.0 px`, radius `ceil(σ × 2.3) = 7 px`, separable H + V passes, `CLAMP`/`MIRROR` edges, expand damage rects by `+7 px`.

**Reflection:** Stretch one reflection texture to virtual-screen size and clip it to the whole glass frame (titlebar + `8 px` side/bottom borders). Never paint per-widget shimmer. Horizontal parallax `13%`; reflection opacity `90%` active, `75%` inactive.

| Frame element (96 DPI) | Metric |
| --- | --- |
| Outer corner radius | `6 px` |
| Side/bottom border | `8 px` |
| Perimeter double-bevel | `1 px` dark outer `#000000B3` + `1 px` white inner `#FFFFFFAA` |
| Caption cluster (Min / Max / Close) | `29 / 27 / 49 × 20 px`, joined flush-top, `5 px` bottom radii |
| Title text glow | `15–16 px` soft white `TEXTGLOW` pill behind dark caption text (SSD and native GTK `.title` only) |
| Chromium/Brave CSD legibility | No full-bar white haze; raise the `colorBalance` floor to `0.12–0.15` |

## Color & surfaces

Stock Win7 glass presets (ARGB): Sky `0x6B74B8FC`, Twilight `0xA80046AD`, Sea `0x8032CDCD`, Leaf `0x6614A600`, Lime `0x6697D937`, Sun `0x54FADC0E`, Pumpkin `0x80FF9C00`, Ruby `0xA8CE0F0F`, Fuchsia `0x66FF0099`, Blush `0x70FCC7F8`, Violet `0x856E3BA1`, Lavender `0x528D5A94`, Taupe `0x6698844C`, Chocolate `0xA84F1B1B`, Slate `0x80555555`, Frost `0x54FCFCFC`. The machine-readable copy lives in `nix/lib/glass-presets.nix`.

| Surface | Fill | Border / divider |
| --- | --- | --- |
| Document canvas | `#FFFFFF` | `#C0C1CD` |
| Dialog / chrome | `#F0F0F0` | `#000000B3` outer + `#FFFFFF99` inner |
| Menubar / command strip | `linear-gradient(#FFFFFF 20%, #F1F4FA 25% 43%, #D4DBEE 48%, #E6EAF6)` | cool-blue split gloss |
| GroupBox card | inherits surface | `1 px solid #CDD7DB` + `inset 0 0 0 1px #FFFFFF` |
| Context menu | `#F0F0F0`, `28 px` icon gutter | `1 px solid #00000066`, shadow `4px 4px 3px -2px #00000080` |
| Tooltip / balloon | `linear-gradient(#FFFFFF, #EBEBEB)` | `1 px solid #00000066`, `3 px` radius |

Typography (Segoe UI): main instruction / section heading `12 pt` / `11 pt` `#003399`; body `9 pt` `#000000` (controls `#222222`); disabled `#838383`; links `#0066CC`, hover `#3399FF` underlined; keep the `>= 9 pt` floor.

Semantic accents: hover border `#3C7FB1`; pressed border `#6D91AB`; focus border `#5586A3`; progress green `#0BD82C`, paused `#E6DF1B`, error `#EF0000`; attention Pumpkin `#FF9C00`; Close crimson `#D54F36` (hover `#D42809`).

| `CosmicTheme/v2` slot | Aero value |
| --- | --- |
| `is_dark` | `false` |
| `background.base` / `primary.base` / `secondary.base` | `#F0F0F0` / `#FFFFFF` / `#F1F4FA` |
| `background.divider` / `primary.divider` | `#CDD7DB` / `#CFCFCF` |
| `accent.base` | `#3C7FB1` (`#0066CC` for links) |
| `accent.hover` / `accent.pressed` | `#BEE6FD` / `#68B3DB` |
| `success.base` / `warning.base` / `destructive.base` | `#0BD82C` / `#FF9C00` / `#D54F36` |
| `button.base` / `button.hover` | `#EBEBEB` / `#EAF6FD` |
| `corner_radii` | `radius_xs: 2`, `radius_s: 3`, `radius_m: 6` |
| `active_hint` | `0` (glass + double-bevel marks focus) |

Surface invariants: mirror Light/Dark values in both `CosmicTheme.{Light,Dark}/v2` and `CosmicTheme.{Light,Dark}.Builder/v2`; keep the Superbar full-width and edge-anchored (`anchor_gap = false`, `margin = 0`, `keep_style_on_maximize = true`) using `padding_override` / `border_radius_override`; seed notification anchor and snap threshold only when unset and never overwrite user `CosmicFiles/v1` preferences; keep `enable_corner_glow = true` with shader multiplier `0.62`.

## Controls

- **Shared signatures:** `45%` split-gloss gradient (bright upper `0–45%`, shaded lower body), double-bevel perimeter (`1 px` outer border + `1 px` inner specular `inset 0 0 0 1px #FFFFFFCC`; pressed inverts to `inset 1px 1px 0 #00000033`), small radii (`2 px` inputs, `3 px` buttons/menus/progress/list pills, `5 px` caption bottoms, `6 px` frames).
- **Push buttons:** `min 75 × 23 px`, `padding 0 12px`, text `#222222`. Rest `linear-gradient(#F2F2F2 45%, #EBEBEB 45%, #CFCFCF)`, border `#8E8F8F`. Hover `linear-gradient(#EAF6FD 45%, #BEE6FD 45%, #A7D9F5)`, border `#3C7FB1`. Pressed `linear-gradient(#E5F4FC, #C4E5F6 30% 50%, #98D1EF 50%, #68B3DB)`, border `#6D91AB`. Default border `#5586A3` with a steady subtle cyan inner glow (no infinite pulse). Disabled flat `#F4F4F4`, border `#ADB2B5`, text `#838383`.
- **Captions:** Min/Max rest `linear-gradient(#FFFFFF80, #FFFFFF4D 45%, #0000001A 50% 75%, #FFFFFF80)`; hover `radial-gradient(circle at bottom, #2ACEDA, transparent 65%), linear-gradient(#B6D9EE 50%, #1A6CA1 50%)` + `0 0 7px 3px #5DC4F0`; Close rest `linear-gradient(#E0A197E5, #CF796A 25% 50%, #D54F36 50%)`, hover `linear-gradient(#FB9D8B, #EE6D56 25% 50%, #D42809 50%)` + `0 0 7px 3px #E68E75`.
- **Menus / lists:** hover pill `3 px` radius, border `#AADDFA`, fill `linear-gradient(#FFFFFF99, #E6ECF5CC 90%, #FFFFFFCC)`; menu icon gutter seam `#00000026` / `#FFFFFF`; list canvas `#FFFFFF` with `#C0C1CD` frame; column header `22 px`. Native `aero-*` menus inherit sizing and colors from COSMIC.
- **Text inputs:** `23 px` tall, `2 px` radius; recessed edges top/right/bottom/left rest `#ABADB3` / `#DBDFE6` / `#E3E9EF` / `#E2E3EA`, hover `#5794BF` / `#B7D5EA` / `#C7E2F1` / `#C5DAED`, focus `#3D7BAD` / `#A4C9E3` / `#B7D9ED` / `#B5CFE7`.
- **Tabs:** unselected uses button split-gloss; selected merges into the panel (`border-bottom: 0`).
- **Progress:** `15 px` track, `3 px` radius, glass trough, top `6 px` gloss; shimmer only while running.
- **Scrollbars:** `16 px` track; thumb `3 px` radius, `1 px #8E8F8F` + inner `#FFFFFFCC`, split-gloss states.
- **Taskbar items:** uncollapsed same-app groups share one glass frame with `1 px` dividers; `CombineWhenFull` shrinks buttons, then collapses the largest group into an MRU button with thumbnails; active window gets a stronger inner bevel; urgent flashes `#FF9C00`.
- **Motion:** hover-in/press `120–150 ms` ease-out; hover-out fade `200–300 ms`; `0%` idle CPU (no idle timers or pulse loops).

## COSMIC implementation guardrails

1. **No forks:** Use `CosmicTheme/v2` + `apply_theme_global`, `home.activation`, the native sound theme, and narrow numbered overlays in `patches/`. Never fork COSMIC, `libcosmic`, `cosmic-files`, or Chromium/Brave; accept upstream limits (e.g., opaque `cosmic-files` desktop icon cards).
2. **Inheritance:** `aero-*` applets inherit DPI, scale, density, and context-menu sizing/colors from COSMIC.
3. **Unified glass framing:** Blur, colorization, and shimmer render in `cosmic-comp` across the whole frame so SSD and CSD frames match in luminance and bevels.
4. **Chromium GTK scoping:** Scope Chromium-specific GTK rules to `.header-bar` in `gtk-3.0`, exclude `gtk-4.0`, and verify a native GTK CSD app.
5. **Assets:** Vector/shader/CSS first; AI-upscaled or regenerated bitmaps need explicit owner side-by-side (Original vs. New) sign-off.
6. **Cross-toolkit cohesion:** Prefer `aero_common::dwm::glass_overlay_stops(accent)` and live COSMIC tokens over hardcoded flyout stops.

## Upstream COSMIC gaps (contribution candidates, never forks)

`CosmicTheme/v2` / `libcosmic` cannot yet express: multi-stop `45%` split-gloss gradients; state-specific hover/pressed/focus borders; a `1 px` inner bevel stroke; per-edge recessed input borders; typography roles (`#003399` headings, `#222222` labels, `#3399FF` hot links); menu/list hover-pill chrome and the etched icon gutter; framed GroupBox and gradient balloon tooltips; state-differentiated scrollbars and paused progress; the joined Win7 caption cluster; widget transition timing tokens; frosted hairline bevels; GTK `button-layout` sync that respects server-side decorations; and a separate `glass_tint` token distinct from `accent.base`. Record new gaps in PR bodies as upstream candidates.

## Pre-edit checklist

1. Classify the surface: glass (compositor frame, Superbar, Start/flyout shell) follows **Glass & materials**; opaque app chrome follows **Color & surfaces** and **Controls**.
2. Keep reflections anchored in compositor screen-space across the full frame mask.
3. Inherit DPI and context-menu colors from COSMIC.
4. Keep Chromium GTK3 CSS scoped.
5. Respect the no-fork and asset sign-off gates.
