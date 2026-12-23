# 03 — Controls & Component Grammar

*Exact geometry, gradient stops, borders, and interaction rules for Aero+ widgets. Raw Win7 CSS values verified from [`khang-nd/7.css`](https://github.com/khang-nd/7.css/tree/main/gui); compositor metrics from [`OpenGlass/CaptionMetrics.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/CaptionMetrics.cpp).*

## 1. The Aero Double-Bevel & Split-Gloss Rule

Almost every interactive Windows 7 control shares three structural signatures:

1. **`45%` Split-Gloss Gradient:** Upper `0–45%` is a bright specular highlight; lower `45–100%` steps slightly darker into a cool shaded body. This crisp horizontal horizon line is what separates Aero from flat Material/Fluent fills and soft macOS Aqua pills.
2. **Double-Bevel Perimeter:** `1 px` cool outer border + `1 px` inner specular stroke (`inset 0 0 0 1px #FFFFFFCC` on controls; `#FFFFFFAA` on glass frames). On press, the inner highlight inverts to a subtle top-left recessed shadow (`inset 1px 1px 0 #00000033`).
3. **Crisp Small Radii:** `2 px` on text inputs, `3 px` on buttons/menus/progress bars/list pills, `5 px` on caption button bottom corners, `6 px` on floating window frames.

## 2. Component Specifications

### Push Buttons (`7.css/_button.scss`, `_variables.scss`)
- **Size & radius:** `min-width: 75px`, `min-height: 23px`, `padding: 0 12px`, `border-radius: 3px`, text `#222222`.
- **Rest:** `linear-gradient(#F2F2F2 45%, #EBEBEB 45%, #CFCFCF)`, border `1px solid #8E8F8F`, inner bevel `inset 0 0 0 1px #FFFFFFCC`.
- **Hover:** `linear-gradient(#EAF6FD 45%, #BEE6FD 45%, #A7D9F5)`, border `#3C7FB1`.
- **Pressed / Active:** `linear-gradient(#E5F4FC, #C4E5F6 30% 50%, #98D1EF 50%, #68B3DB)`, border `#6D91AB`, inner shadow `inset 1px 1px 0 #00000033, inset -1px 1px 0 #0000001A`.
- **Default / Focused:** Border `#5586A3`, hover fill, inner ring `inset 0 0 0 2px #98D1EF` (classic Win7 pulses `#34DEFFDD`; *(Aero+ adaptation: use steady subtle cyan inner glow at rest to preserve 0% idle CPU)*).
- **Disabled:** Flat `#F4F4F4`, border `#ADB2B5`, text `#838383`.

### Window Caption Cluster (`_`, `□`, `×`) (`OpenGlass/CaptionMetrics.cpp`, `7.css/_window.scss`)
- **Metrics (96 DPI, `cySize = 21 px`):** Joined flush-top strip, height `20 px`, widths **`29 px`** (Min), **`27 px`** (Max/Restore), **`49 px`** (Close); bottom-left / bottom-right cluster radius `5 px`; `1 px` separator `#0000004D` + `inset 0 0 0 1px #FFFFFFAA`. Scale proportionally from logical `cySize` ratios (`0.952`, `1.381`, `1.286`, `2.333`).
- **Min/Max Rest:** `linear-gradient(#FFFFFF80, #FFFFFF4D 45%, #0000001A 50% 75%, #FFFFFF80)`.
- **Min/Max Hover:** `radial-gradient(circle at bottom, #2ACEDA, transparent 65%), linear-gradient(#B6D9EE 50%, #1A6CA1 50%)` + outer glow `0 0 7px 3px #5DC4F0`.
- **Min/Max Active:** `radial-gradient(circle at bottom, #0BFDFA, transparent 65%), linear-gradient(#86A7BC 50%, #092747 50%)`.
- **Close Rest:** `linear-gradient(#E0A197E5, #CF796A 25% 50%, #D54F36 50%)` under glass sheen.
- **Close Hover:** `linear-gradient(#FB9D8B, #EE6D56 25% 50%, #D42809 50%)` + bottom warm bloom `#F4E676` + outer glow `0 0 7px 3px #E68E75`.

### Tabs (`7.css/_tabs.scss`)
- **Unselected tab:** Uses button rest/hover split-gloss, `border-radius: 0`, `padding: 2px 6px`.
- **Selected tab:** Merges seamlessly into `[role="tabpanel"]` (`border-bottom: 0`, raised `2 px`), flat panel fill, `1 px solid #8E8F8F` frame.

### Menus & Context Menus (`7.css/_menu.scss`)
- **Surface:** `#F0F0F0`, `1 px solid #00000066`, drop shadow `4px 4px 3px -2px #00000080`, `min-width: 150px`, `padding: 2px`.
- **Icon gutter:** `28 px` from left with a `2 px` etched vertical seam (`#00000026` left, `#FFFFFF` right).
- **Hover / Focus item:** Rounded `3 px` pill, border `#AADDFA`, fill `linear-gradient(#FFFFFF99, #E6ECF5CC 90%, #FFFFFFCC)`.
- **Guardrail:** In `aerospace` native COSMIC applets (`aero-common` / `aero-*`), **inherit** menu sizing and colors from COSMIC rather than hardcoding menu overrides (see `04`).

### ListView / File Items (`7.css/_listview.scss`)
- **Canvas & frame:** `#FFFFFF` fill, `1 px solid #C0C1CD` outer border, `#EEEEEE` subtle column hairlines.
- **Column header:** `22 px` height, `linear-gradient(#FFFFFF 45%, #FAFAFA 45%, #F0F0F0)`, border `#D7D7D7`. Hover/sorted header: `linear-gradient(#F3F9FC 45%, #E4F0F8 45%, #D9EAF5)`, border `#A7D8F5`.
- **Row hover / selection pill:** `3 px` radius, `1 px solid #AADDFA`, fill `linear-gradient(#FFFFFF99, #E6ECF5CC 90%, #FFFFFFCC)`.

### Text Inputs (`7.css/_textbox.scss`)
- **Geometry:** `height: 23px`, `border-radius: 2px`, `padding: 3px 4px 5px`, background `#FFFFFF`.
- **4-sided recessed border (Top / Right / Bottom / Left):**
  - Rest: `#ABADB3` / `#DBDFE6` / `#E3E9EF` / `#E2E3EA`
  - Hover: `#5794BF` / `#B7D5EA` / `#C7E2F1` / `#C5DAED`
  - Focus: `#3D7BAD` / `#A4C9E3` / `#B7D9ED` / `#B5CFE7`
  - Disabled: `#AFAFAF` border, `#F0F0F0` fill, `inset 0 0 0 1px #FFFFFF`.

### Toolbars & Menubars (`7.css/_menu.scss`)
- **Strip fill:** `linear-gradient(#FFFFFF 20%, #F1F4FA 25% 43%, #D4DBEE 48%, #E6EAF6)`.
- **Active menubar item:** Solid `#3399FF` fill with `#FFFFFF` label.

### Progress Bars (`7.css/_progressbar.scss`)
- **Track:** `height: 15px`, `border-radius: 3px`, `1 px solid #8E8F8F`, vertical glass trough `#F3F3F3AF → #FCFCFCAF (3px) → #DBDBDBAF (6px) → #CACACAAF (6px) → #D5D5D5AF` over `#DDDDDD`.
- **Fill states:** Normal `#0BD82C`, Paused `#E6DF1B`, Error `#EF0000`, overlaid with top `6 px` white gloss band and bottom `#FFFFFF55` bounce highlight.
- **Active sweep:** Optional left-to-right `#FFFFFF80` shimmer pass only while progress is actively running.

### Scrollbars (`7.css/_scrollbar.scss`)
- **Track:** `16 px` vertical / `17 px` horizontal; `linear-gradient(#E5E5E5, #F0F0F0 20%)`.
- **Thumb:** `3 px` radius, `1 px solid #8E8F8F`, `inset 0 0 0 1px #FFFFFFCC`, split-gloss rest fill; Hover `#EAF6FD → #BEE6FD`; Active `#C4E5F6 → #98D1EF`.

### Taskbar Items *(Aero+ adaptation for `aerospace`)*
- **Uncollapsed same-app group:** Share one continuous rounded glass frame with a `1 px` internal vertical divider seam between windows.
- **Overflow (`CombineWhenFull`):** Shrink buttons progressively as the bar fills; collapse only the largest app group first into a labeled MRU button with a live thumbnail preview strip.
- **Hover / Active / Urgent:** Soft glass luminance lift + radial icon-hue / cyan hover glow; active window gets elevated inner white bevel + stronger glass fill; urgent/attention flashes Win7 `Pumpkin #FF9C00` glow.

## 3. Motion & Micro-Interactions *(Aero+ adaptation)*

| Interaction | Target Timing | Rule |
| --- | --- | --- |
| Hover-in / Press | `120–150 ms` ease-out | Snappier than `7.css`'s `300 ms` while preserving Win7's liquid feel |
| Hover-out glow fade | `200–300 ms` ease-out | Gentle glass cool-down without sluggish `1000 ms` lag |
| Idle CPU budget | **`0%` idle CPU** | Zero idle timers or continuous pulse loops (disable infinite default-button pulse when static) |
