# Fluent with Aero Glass

Design standard for COSMIC Aerospace: **"Fluent with Aero Glass elements" — Aero where possible, Fluent where not.**

Modern toolkits (GTK 4, Qt 6, WinUI-style apps) already speak Fluent. Fluent's neutral tones sit close to Aero's, so they clash far less than flat Metro. Keep authentic Aero glass on every surface we control, and let surfaces we only lightly restyle stay Fluent, nudged toward Aero.

## Surface and material hierarchy

| Surface | Treatment |
| --- | --- |
| Shell chrome, SSD frames, taskbar, popups and flyouts | **Aero Glass.** `cosmic-comp` live blur + live COSMIC accent tint + the 62% `framecornereffect.png` top-left corner glow. `cosmic-comp` renders one unified full-pane Aero glass backdrop (bevels, corner glow, hollow drop shadow) behind every floating Top/Overlay layer surface (`aero-alttab`, launcher, OSD) and depth-1 layer xdg popup (toasts, previews, clock, clipboard, tray menus) so the 8 px glass border pokes out behind content and fills card gaps seamlessly; applets submit content only, and the Start menu shares the same compositor glass-pane shader on its inset blur rect. **Flat vertical linear-gradient glass frames are forbidden.** |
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
- Patched clients (greeter, panel, workspaces) use the same rule: bevel alphas, popup radius, destructive/warning text, and accent shades come from `crates/aero-common` or the live COSMIC theme, never a private copy or RGB literal.
- Aero tilt for Fluent/GTK/Qt surfaces: a crisp 1 px specular inner highlight on the top edge plus a subtle 1 px dark outer stroke, with cool-neutral layer fills.

## Typography and motion

- Font: **Segoe UI Variable** — weights 300 Light, 350 Semilight, 400 Regular, 600 Semibold, 700 Bold; optical sizing 8–36 pt.
- Durations: 83 ms opacity fade; 167 ms fast entrance/exit; 250 ms normal control; 333 ms larger transitions. See [Timing and easing](https://learn.microsoft.com/en-us/windows/apps/design/motion/timing-and-easing) and [Motion](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/motion).
- Curves: `cubic-bezier(0, 0, 0, 1)` entrances/exits; `cubic-bezier(0.55, 0.55, 0, 1)` point-to-point moves and resizes; `cubic-bezier(1, 0, 1, 1)` soft exits. These sit beside the existing 140–150 ms Aero hover/popup timings.

## Fluent 2 → Aero homogenous color translation

Grounded in the OpenXplorer GTK 4 pass (unforked: `cosmic-comp` CSD browser glass allowlist + scoped user CSS). "Aero homogenous" means a Fluent surface keeps its Fluent role and depth but takes the hue of the live Aero glass tint, at low saturation, so app chrome and shell glass read as one material.

### Accent source and glass derivation

- **Accent `A`** is the live COSMIC theme accent. COSMIC writes it into `gtk-4.0/gtk.css` as `@define-color accent_color …` (light `#3c7fb1`, dark `#3aa0ff` on the reference theme). Scoped app CSS refers to `@accent_color`, so changing the accent re-tints every interior surface. Never write a literal blue.
- **Glass tint** comes from `aero_common::dwm::glass_hsv_from_accent`: `H = hue(A)`; `S = clamp(S(A), 22, 58)` (or `≤ 12` when `S(A) < 8`); `V = clamp(V(A), 62, 90)`. With `follow_cosmic_accent: false` the tint is the fixed sky preset (`hue 210`, `sat 54`, `bright 98.8`, `#74b8fc`).
- **Superbar stops** (`glass_overlay_stops`, shared by the taskbar): top `HSV(H, clamp(0.45S, 0, 32), 96)` at α 0.24; mid `HSV(H, clamp(1.15S, 10, 68), clamp(0.68V, 32, 68))` at α 0.30; bottom `HSV(H, clamp(1.25S, 10, 74), clamp(0.56V, 24, 58))` at α 0.36. The taskbar edge is a 1 px outer line `rgba(0,0,0,.62)` plus a 1 px inner specular `rgba(255,255,255,.55)`.
- **Interior formula:** `mix(N, A, k)` for opaque surfaces, where `N` is a near-white (light) or near-black (dark) neutral, and `alpha(A, a)` over the surface for hover/selection glass. GTK 4 `mix()`/`alpha()` evaluate these live from `@accent_color`.

### Surface-by-surface mapping

| Fluent 2 token / role | Aero homogenous analogue | Formula (light / dark) | Alpha, border, specular | Measured light / dark |
| --- | --- | --- | --- | --- |
| `ox_title` tab strip (Mica Alt) | Live Aero glass, same as the Firefox/Brave tab strip | transparent; `cosmic-comp` draws blur + tint + halo | no CSS fill; compositor rim | `#6687a7` / `#698daf` |
| active tab `ox_chrome` | Frosted tab flowing into the bridge | `alpha(mix(#ffffff, A, .05), .74)` / `alpha(mix(#2b2b2b, A, .10), .72)` | inset top 1 px `alpha(#fff, .85)` / `.22` | `#d2dfea` / `#40515f` |
| inactive tab text `ox_tab_text_inactive` | Dark label with readability halo on glass | `#0b1620` / `#f1f1f1` | text-shadow `0 0 3px alpha(#fff, .85)` / `alpha(#000, .70)` | — |
| navigation row `ox_chrome` | Accent-shifted mist bridge | `mix(#fbfcfd, A, .07)` / `mix(#202020, A, .10)` | inset top 1 px specular `alpha(#fff, .90)` / `.16`; bottom hairline `alpha(mix(A, #fff, .55), .55)` | `#eef3f8` / `#232a2e` |
| command bar `ox_chrome` | Slightly lighter bridge | `mix(#fbfcfd, A, .05)` / `mix(#242424, A, .08)` | bottom hairline as above, α .50 / .65 | `#f1f6f9` / `#262b2f` |
| sidebar `ox_sidebar` | Vista/7 nav-pane wash | `mix(#f8fafb, A, .09)` / `mix(#191919, A, .10)` | right hairline `alpha(mix(A, #fff, .55), .45)` | `#e7eff4` / `#1c2328` |
| `ox_item_hover` / `ox_item_selected` (sidebar) | Glassy accent pill | `alpha(A, .14)` hover, `alpha(A, .24)` selected / `.16`, `.28` | 1 px `alpha(A, .28–.42)` + inset top gloss `alpha(#fff, .70)` | selected `#bed4e4` |
| content `ox_bg` | Clean canvas, barely cooled | `mix(#ffffff, A, .015)` / `mix(#191919, A, .04)` | — | `#ffffff` / `#191919` |
| list hover / selected | Win7 Explorer selection glass | `alpha(A, .12)` / `.22`; dark `.14` / `.26` | 1 px `alpha(A, .26–.45)` + inset top gloss | selected `#d4e3ee` / `#233441` |
| column header text, dividers `ox_border` | Cool accent-neutral lines | text `mix(ox_muted, A, .35)`; lines `alpha(mix(A, #fff, .50), .55)` | 1 px | — |
| status bar `ox_bg` | Bottom band pairing with the bottom rim | `mix(#f8fafb, A, .07)` / `mix(#191919, A, .08)` | top hairline + inset 1 px `alpha(#fff, .80)` | `#ebf1f6` / `#1c2125` |
| dialog `ox_bg` (`window.ox.ox-dialog`) | Unchanged opaque Fluent dialog | `@ox_bg` | opaque | — |

Measured values are nested-session pixels with `A = #3c7fb1` and `follow_cosmic_accent: true`; every opaque formula reproduced its pixel exactly. Re-running with `@accent_color` overridden to `#2e8b3a` moved the sidebar to `#e6f0ea` and the selection to `#d1e6d4`, matching the same formulas.

### Pairing CSD glass apps with the Aero taskbar

- Firefox, Brave and OpenXplorer share one compositor path: `is_aero_csd_browser_app_id` keeps the app CSD, and `cosmic-comp` draws live 4-strip Aero glass behind the tab strip and the rim outside the window geometry (radii 7/7/6/6, corner glow on the top strip, tab-label halo).
- **Titlebar tint:** leave the tab strip transparent. Any CSS fill lightens the glass: the spike's `rgba(200, 228, 250, .18)` lifted the OpenXplorer strip to `#4f80aa`, while transparent measured `#356a99`, beside the right rim `#336798` and the taskbar `#28689d`–`#2b6da6`.
- **Border stroke:** the rim is compositor glass with the same outer dark line and light specular as the taskbar's top bevel; do not paint a CSS border over it.
- **Caption buttons:** scope `gtk-decoration-layout=:minimize,maximize,close` to the app's own config, because the global GTK 4 layout is empty so SSD captions own the buttons.
- **Dialogs:** exclude `window.ox.ox-dialog` from every transparency rule.

### Do's and don'ts (verified on OpenXplorer)

- Do derive every homogenous colour from `@accent_color` with `mix()`/`alpha()`; do keep the content canvas near-neutral for text contrast.
- Do give inactive tab labels a soft white (light) or dark (dark) text halo instead of lightening the glass.
- Don't make dialogs transparent, and don't paint fills on the glass tab strip or rim.
- Don't hardcode blue, and don't use flat vertical linear-gradient glass frames on Aero glass popups or flyouts.
- Don't raise accent alpha on selection past ~.30 in light mode; text contrast drops and the pill stops looking like glass.

### Global GTK 4 / libadwaita palette and Windows 7 Aero icons

The same formulas ship for every GTK 4 app in `assets/config/gtk4-aero-ssd.css`, inside the existing `AERO-WIN7-GTK4-SSD` block that the config writer appends to `gtk-4.0/gtk.css` and `gtk-4.0/cosmic/{light,dark}.css`, after COSMIC's `@define-color accent_color` definitions.

| GTK 4 / libadwaita role | Formula (light / dark) | Detail |
| --- | --- | --- |
| `headerbar`, `--headerbar-bg-color`, `@headerbar_bg_color`, toolbars | `mix(#fbfcfd, A, .07)` / `mix(#202020, A, .10)` | inset top 1 px `alpha(#fff, .90)` / `.16`; bottom hairline `alpha(mix(A, #fff, .55), .55)` |
| sidebar, `navigation-sidebar`, `--sidebar-bg-color`, `@sidebar_bg_color` | `mix(#f8fafb, A, .09)` / `mix(#191919, A, .10)` | Vista/7 nav-pane wash |
| view / list / column / grid canvas, `--view-bg-color` | `mix(#ffffff, A, .015)` / `mix(#191919, A, .04)` | near-neutral for text contrast |
| row hover / selected | `alpha(A, .13)` / `.23`; dark `.15` / `.27` | 1 px `alpha(A, .27–.44)` + inset top gloss |
| `separator`, `--border-color`, status / action bars | lines `alpha(mix(A, #fff, .50), .55)`; bars `mix(#f8fafb, A, .07)` / `mix(#191919, A, .08)` | 1 px |

- Dark rules sit in `@media (prefers-color-scheme: dark)`; COSMIC writes the dark accent into the dark file, so `A` follows the mode.
- Text colours are untouched. Dialogs, popovers and menus keep opaque `@window_bg_color` surfaces.
- OpenXplorer's scoped `window.ox:not(.ox-dialog)` rules ride in the same block, so it needs no separate CSS. Its caption buttons (`.ox-titlebar button.caption.minimize|maximize|close`) draw the Win7 Aero `@AERO_CAPTIONS_DIR@` sprites (normal, hover, pressed, inactive, restore), with the flat glyphs hidden.
- Icons: the `Windows 7 Aero` theme maps OpenXplorer's non-symbolic `ox-*` folder, places and mimetype names to Aero art (`ox-file-folder-flat` → `folder`, `ox-home-20-color` → `user-home`, `ox-downloads-20-color` → `folder-downloads`, `ox-*-color` mimetypes → the matching Aero mimetype, and so on). GTK looks in the active theme before an app's resource path, so the theme wins. `ox-*-symbolic` command-bar and menu glyphs, including the symbolic drive/server glyphs, stay OpenXplorer's monochrome originals. OpenXplorer's Settings > Appearance > Icons (`fileIcons`) can still replace individual kinds, including with a user's own picture.
