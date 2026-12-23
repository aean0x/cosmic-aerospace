# 02 — Color Combinations & Surface Hierarchy

*Verified Windows 7 color combinations and concrete mappings onto COSMIC's `CosmicTheme/v2` and GTK.*

## 1. Stock Windows 7 Glass Colorization Presets (All 16)

Extracted directly from Windows 7 `themecpl.dll` swatch inventory via [`OpenGlass/OpenGlassGUI/ColorizationPresets.hpp@2117abf4`](https://github.com/ALTaleX531/OpenGlass/blob/2117abf4/OpenGlassGUI/ColorizationPresets.hpp). Alpha byte drives `themecpl.dll`'s balance curve (see `../AERO_PLUS_DWM_LIBRARY.md` §1).

| Preset | Exact ARGB | RGB Hex | Alpha (Intensity) | Best Use in Aero+ |
| --- | --- | --- | --- | --- |
| **Sky (Default)** | `0x6B74B8FC` | `#74B8FC` | `0x6B` (`42%`) | Default Aero+ glass tint (`8 / 43 / 49` balances) |
| **Twilight** | `0xA80046AD` | `#0046AD` | `0xA8` (`66%`) | High-contrast cobalt glass |
| **Sea** | `0x8032CDCD` | `#32CDCD` | `0x80` (`50%`) | Crisp cyan-teal glass |
| **Leaf** | `0x6614A600` | `#14A600` | `0x66` (`40%`) | Botanical green glass |
| **Lime** | `0x6697D937` | `#97D937` | `0x66` (`40%`) | Bright spring-green glass |
| **Sun** | `0x54FADC0E` | `#FADC0E` | `0x54` (`33%`) | Warm sunlit glass |
| **Pumpkin** | `0x80FF9C00` | `#FF9C00` | `0x80` (`50%`) | Warm amber glass; also pairs with attention/warning cues |
| **Ruby** | `0xA8CE0F0F` | `#CE0F0F` | `0xA8` (`66%`) | Deep crimson glass |
| **Fuchsia** | `0x66FF0099` | `#FF0099` | `0x66` (`40%`) | Vivid magenta glass |
| **Blush** | `0x70FCC7F8` | `#FCC7F8` | `0x70` (`44%`) | Pastel rose glass |
| **Violet** | `0x856E3BA1` | `#6E3BA1` | `0x85` (`52%`) | Royal violet glass |
| **Lavender** | `0x528D5A94` | `#8D5A94` | `0x52` (`32%`) | Muted lilac glass |
| **Taupe** | `0x6698844C` | `#98844C` | `0x66` (`40%`) | Warm stone glass |
| **Chocolate** | `0xA84F1B1B` | `#4F1B1B` | `0xA8` (`66%`) | Dark espresso glass |
| **Slate** | `0x80555555` | `#555555` | `0x80` (`50%`) | Neutral graphite glass |
| **Frost** | `0x54FCFCFC` | `#FCFCFC` | `0x54` (`33%`) | Clear ice / minimal-tint glass |

## 2. Non-Glass Shell & Application Surface Hierarchy

Windows 7 balances cool blue glass frames against **clean, crisp light-neutral interiors** with subtle cool-blue/silver dividers. Verified from [`khang-nd/7.css`](https://github.com/khang-nd/7.css/tree/main/gui) (`_variables.scss`, `_window.scss`, `_menu.scss`, `_groupbox.scss`, `_balloon.scss`, `_listview.scss`):

| Surface Role | Background / Gradient | Border / Divider | Source |
| --- | --- | --- | --- |
| **Document / Bright Canvas** | `#FFFFFF` | `#C0C1CD` (ListView/table frame) | `7.css/_window.scss`, `_listview.scss` |
| **Standard Dialog / Chrome Surface** | `#F0F0F0` (`--w7-surface`) | `#000000B3` outer + `#FFFFFF99` inner halo | `7.css/_variables.scss`, `_window.scss` |
| **Menubar / Command Strip** | `linear-gradient(#FFFFFF 20%, #F1F4FA 25% 43%, #D4DBEE 48%, #E6EAF6)` | Subtle cool-blue split gloss | `7.css/_menu.scss` |
| **Raised Card / GroupBox** | Inherits surface (`#F0F0F0` or `#FFFFFF`) | `1 px solid #CDD7DB` + `inset 0 0 0 1px #FFFFFF` | `7.css/_groupbox.scss` |
| **Context Menu Surface** | `#F0F0F0` + `28 px` icon gutter (`#00000026` / `#FFFFFF` seam) | `1 px solid #00000066`, drop shadow `4px 4px 3px -2px #00000080` | `7.css/_menu.scss` |
| **Tooltip / Balloon** | `linear-gradient(to bottom, #FFFFFF, #EBEBEB)` | `1 px solid #00000066`, `3 px` radius | `7.css/_balloon.scss` |
| **Status Bar** | `#F0F0F0` | `1 px solid #CFCFCF` vertical field dividers | `7.css/_window.scss` |
| **Control Rest Fill** | `linear-gradient(#F2F2F2 45%, #EBEBEB 45%, #CFCFCF)` | `1 px solid #8E8F8F` + `inset 0 0 0 1px #FFFFFFCC` | `7.css/_variables.scss` |

## 3. Typography Color & Hierarchy Tokens

Verified directly from Microsoft Learn's [Windows User Experience Interaction Guidelines — Fonts (`vis-fonts`)](https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts) and cross-checked with [`7.css/_typography.scss`](https://github.com/khang-nd/7.css/blob/main/gui/_typography.scss):

| Role | Win7 Theme Symbol | Font & Size | Exact Color | Source |
| --- | --- | --- | --- | --- |
| **Main Instruction** | `MainInstruction` | `12 pt` Segoe UI | `#003399` *(Aero Navy)* | MS Learn `vis-fonts`, `7.css` |
| **Group / Section Heading** | Group header | `11 pt` Segoe UI | `#003399` *(Aero Navy)* | MS Learn `vis-fonts`, `7.css` |
| **Primary Body / Instruction** | `BodyText` / `Instruction` | `9 pt` Segoe UI (min `9 pt`) | `#000000` (`#222222` on controls) | MS Learn `vis-fonts`, `7.css` |
| **Window Caption** | `CaptionFont` | `9 pt` Segoe UI | `#000000` (with `TEXTGLOW`) | MS Learn `vis-fonts` |
| **Disabled Text** | `Disabled` | `9 pt` Segoe UI | `#323232` (UXGuide) / `#838383` (`7.css`) | MS Learn `vis-fonts`, `7.css` |
| **Hyperlink (Rest)** | `HyperLinkText` | `9 pt` Segoe UI | `#0066CC` | MS Learn `vis-fonts`, `7.css` |
| **Hyperlink (Hot / Hover)** | `Hot` | `9 pt` Segoe UI (underline) | `#3399FF` | MS Learn `vis-fonts`, `7.css` |
| **Document Heading** | Document heading | `17 pt` Calibri | `#000000` | MS Learn `vis-fonts`, `7.css` |

*(Aero+ adaptation: On Linux/COSMIC, map Segoe UI to the installed clean sans stack with `Noto Sans` / `Inter` fallback while keeping the exact `#003399` / `#0066CC` / `#3399FF` / `#000000` color hierarchy and `>= 9 pt` legibility floor.)*

## 4. Interactive & Semantic Accent Palette

| Semantic Role | Rest / Primary | Hover / Highlight | Active / Pressed / Glow | Source |
| --- | --- | --- | --- | --- |
| **Control Blue (Hover / Active)** | Border `#8E8F8F` | Fill `#EAF6FD → #BEE6FD → #A7D9F5`, border `#3C7FB1` | Fill `#E5F4FC → #C4E5F6 → #98D1EF → #68B3DB`, border `#6D91AB` | `7.css/_variables.scss` |
| **Default / Focused Pulse** | Border `#5586A3` | Inner ring `#98D1EF` | Glow `#34DEFFDD` | `7.css/_button.scss` |
| **List / Menu Hover Pill** | Transparent | Fill `#FFFFFF99 → #E6ECF5CC → #FFFFFFCC`, border `#AADDFA` | Menubar active fill `#3399FF` + `#FFFFFF` text | `7.css/_variables.scss`, `_menu.scss` |
| **Caption Glow (Min/Max)** | Translucent glass | `#B6D9EE → #1A6CA1` + `#2ACEDA` bottom bloom + `#5DC4F0` outer halo | `#86A7BC → #092747` + `#0BFDFA` bottom bloom | `7.css/_window.scss` |
| **Success / Progress Green** | `#0BD82C` | Top glass sheen `#F3F3F3AF → #FCFCFC` | White shimmer sweep `#FFFFFF80` | `7.css/_progressbar.scss` |
| **Paused / Attention Yellow-Amber** | `#E6DF1B` (progress paused) | `#FF9C00` (Win7 Pumpkin — taskbar attention / COSMIC warning *(Aero+ adaptation)*) | — | `7.css/_progressbar.scss`, `ColorizationPresets.hpp` |
| **Destructive / Close Red** | `#E0A197E5 → #CF796A → #D54F36` | `#FB9D8B → #EE6D56 → #D42809` + `#E68E75` halo | Error progress `#EF0000` | `7.css/_window.scss`, `_progressbar.scss` |

## 5. COSMIC `CosmicTheme/v2` & GTK Token Mapping

Stock `CosmicTheme/v2` RON files express flat/frosted tokens, radii, and hints (see `../cosmic-theme-and-libcosmic.md`). Map Win7's palette onto `Theme` slots without forking `libcosmic`:

| `CosmicTheme/v2` Slot | Aero+ Value | Win7 Source / Rationale |
| --- | --- | --- |
| `is_dark` | `false` | Stock Win7 Aero is a light-interior, cool-glass desktop |
| `background.base` | `#F0F0F0` | `--w7-surface` dialog/shell base (`7.css`) |
| `primary.base` | `#FFFFFF` | Bright document/content canvas (`7.css/_window.scss`) |
| `secondary.base` | `#F1F4FA` | Cool Aero upper-chrome tint from menubar/command strip (`7.css/_menu.scss`) *(Aero+ adaptation)* |
| `background.divider` / `primary.divider` | `#CDD7DB` / `#CFCFCF` | GroupBox & status-bar dividers (`7.css`) |
| `accent.base` | `#3C7FB1` (or `#0066CC` for links/text) | Win7 hover-border steel blue / `HyperLinkText` blue *(Aero+ adaptation)* |
| `accent.hover` / `accent.pressed` | `#BEE6FD` / `#68B3DB` | Win7 button hover & active mid-stops (`7.css/_variables.scss`) |
| `success.base` | `#0BD82C` | Win7 Aero progress-bar green (`7.css/_progressbar.scss`) |
| `warning.base` | `#FF9C00` | Win7 `Pumpkin` swatch (`ColorizationPresets.hpp`) *(Aero+ adaptation)* |
| `destructive.base` | `#D54F36` (hover `#D42809`) | Win7 Aero Close button crimson (`7.css/_window.scss`) |
| `button.base` / `button.hover` | `#EBEBEB` / `#EAF6FD` | Flat fallback of Win7 split-gloss rest/hover fills *(Aero+ adaptation)* |
| `corner_radii` | `radius_xs: 2`, `radius_s: 3`, `radius_m: 6` | Inputs `2 px`, controls `3 px`, windows `6 px` (`7.css`) |
| `active_hint` | `0` (compositor glass + double-bevel marks focus) | Avoids flat modern ring clashing with Win7 1 px outer/inner bevel *(Aero+ adaptation)* |

- **GTK3/GTK4 rule:** Export matching surface/accent tokens via `apply_theme_global` and apply Win7 double-bevel/split-gloss CSS only to scoped GTK selectors (see `04-cosmic-implementation-guardrails.md`).
