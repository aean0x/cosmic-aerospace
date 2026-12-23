# Aero+ DWM Design & Styling Reference Library

*Compiled for `aerospace` ("Windows 7, improved" / Aero+) — Achaean Engineering LLC (achaean.dev)*

This library synthesizes primary-source reverse-engineering of Windows 7's Desktop Window Manager (`uDWM.dll`, `dwmcore.dll`, `themecpl.dll`, `uxtheme.dll`) from:

- **[ALTaleX531/OpenGlass](https://github.com/ALTaleX531/OpenGlass)** (pinned at `e1072deb`) — HLSL shaders, D3D11/D2D realizers, `GlassKernel.cpp`, `CustomThemeAtlasLoader.cpp`, `CaptionMetrics.cpp`, and [Wiki](https://github.com/ALTaleX531/OpenGlass/wiki)
- **[Maplespe/DWMBlurGlass](https://github.com/Maplespe/DWMBlurGlass)** (pinned at `e3a160c8`) — `AeroBackdrop.hpp`, `GlassReflectionBackdrop.hpp`, `TitleTextTweaker.cpp`, and Discussions [#195](https://github.com/Maplespe/DWMBlurGlass/discussions/195), [#282](https://github.com/Maplespe/DWMBlurGlass/discussions/282), [#309](https://github.com/Maplespe/DWMBlurGlass/discussions/309)
- **[ALTaleX531/dwm_colorization_calculator](https://github.com/ALTaleX531/dwm_colorization_calculator)** (pinned at `3ae8e971`) — disassembled `themecpl.dll` balance curves and stock Windows 7 Sky defaults
- **Microsoft Learn Win32 DWM & UxTheme Docs** — [Custom Window Frame Using DWM](https://learn.microsoft.com/en-us/windows/win32/dwm/customframe), [DrawThemeTextEx](https://learn.microsoft.com/en-us/windows/win32/api/uxtheme/nf-uxtheme-drawthemetextex), [Window Frames UX Guidelines](https://learn.microsoft.com/en-us/windows/win32/uxguide/win-window-frames)

---

## 1. Colorization & Blending Math

Windows 7 Aero glass is **not** a single alpha-blended tint over a blurred backdrop (that was Windows Vista's simpler `Blur` model). As cracked in [DWMBlurGlass Discussion #195](https://github.com/Maplespe/DWMBlurGlass/discussions/195) and implemented verbatim from `dwmcore.dll` in OpenGlass's [`AeroColorizationEffect.hlsl`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/AeroColorizationEffect.hlsl) and [`Blur.PS_BlurV.hlsl`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/Blur.PS_BlurV.hlsl), Windows 7 composites **three additive terms**:

```glsl
L          = dot(B.rgb, vec3(0.2126, 0.7152, 0.0722));    // Rec.709 luminance of blurred backdrop B
result.rgb = blurBalance * B.rgb                          // 1. Original blurred backdrop
           + L * (afterglow.rgb * afterglowBalance)       // 2. Desaturated luminance-modulated afterglow
           + coverage * (color.rgb * colorBalance)        // 3. Direct colorization tint (luminance floor)
           + (1.0 - coverage) * fallback.rgb;             // 4. Fallback where backdrop alpha < 1
```

Compare this against Windows Vista's simpler source-over formula in [`Blur.PS_BlurV_Vista.hlsl`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/Blur.PS_BlurV_Vista.hlsl):

```glsl
result.rgb = color.rgb + (1.0 - color.a) * B.rgb;         // Vista: simple premultiplied source-over
```

### Default Windows 7 "Sky" Parameters

From disassembled `themecpl.dll` in [`dwm_colorization_calculator/main.py`](https://github.com/ALTaleX531/dwm_colorization_calculator/blob/3ae8e97108e76adb8ba498a7b2377beeb17581c8/main.py):

| Parameter | Default Win7 Sky Value | Notes |
| --- | --- | --- |
| `ColorizationColor` | `0x6b74b8fc` (`#74B8FC`, α `0x6B` ≈ 42%) | Alpha channel is ignored by the pixel shader; used only by `themecpl.dll` to derive balances |
| `ColorizationAfterglow` | `0x6b74b8fc` (`#74B8FC`) | Same RGB as main color by default |
| `ColorizationColorBalance` | `8` (0–100) | Direct additive tint weight (`0.08`) |
| `ColorizationAfterglowBalance` | `43` (0–100) | Luminance-modulated desaturated tint weight (`0.43`) |
| `ColorizationBlurBalance` | `49` (0–100) | Pass-through weight of the blurred backdrop (`0.49`) |
| `ColorizationGlassReflectionIntensity` | `50` (0–100) | Scales reflection texture opacity (`baseOpacity * intensity / 0.5`) |
| `ColorizationOpaqueBlend` | `false` (`0`) | When `true`, forces `blurBalance = 0` over opaque base `0xFFDFDFDF` |

*(Additional regional and historical Windows 7 / 8 / 8.1 preset tables are archived in [DWMBlurGlass Discussion #309](https://github.com/Maplespe/DWMBlurGlass/discussions/309).)*

### `themecpl.dll` Intensity Slider → Balance Curves

In Windows 7's Personalization control panel, the Color Intensity slider spans `[10%, 85%]` (`alpha / 255`). From [`dwm_colorization_calculator/main.py`](https://github.com/ALTaleX531/dwm_colorization_calculator/blob/3ae8e97108e76adb8ba498a7b2377beeb17581c8/main.py) and OpenGlass's exact rational form in [`Common/Colorization.hpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/Common/Colorization.hpp):

```
balance = clamp((240 * alpha - 1530) / 459, opaque ? 10 : 5, opaque ? 100 : 125)
```

| Mode / Range | `colorBalance` | `afterglowBalance` | `blurBalance` |
| --- | --- | --- | --- |
| Opaque (`opaque == true`) | `balance - 10` | `10` | `100 - balance` |
| Transparent, `balance < 50` | `5` | `95 - blurBalance` (`= balance - 5`) | `100 - balance` |
| Transparent, `50 <= balance < 95` | `100 - afterglowBalance - blurBalance` | `95 - balance` | `50 - floor((balance - 50) / 2)` |
| Transparent, `balance >= 95` | `balance - 25` | `0` | `100 - colorBalance` |

Notice that `colorBalance + afterglowBalance + blurBalance == 100` holds across the entire transparent curve.

### Active vs. Inactive & Maximized Window Realization

From `uDWM!CGlassColorizationParameters::AdjustWindowColorization` in [`OpenGlass/GlassKernel.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/GlassKernel.cpp) and defaults in [`OpenGlass/CustomThemeAtlasLoader.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/CustomThemeAtlasLoader.cpp) and [`OpenGlass/Shared.hpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/Shared.hpp):

| Window State | Win7 `colorizationOpacity` | Vista `colorizationOpacity` | Win7 `baseColor` | Vista `baseColor` |
| --- | --- | --- | --- | --- |
| Active, floating | `1.00` (100%) | `1.00` (100%) | `0x00000000` (transparent) | `0x00000000` |
| Inactive, floating | `0.40` (40%) | `0.55` (55%) | `0x00000000` (transparent) | `0x00000000` |
| Active, maximized | `1.00` (100%) | `0.75` (75%) | `0x00000000` (transparent) | `0xFF000000` (black!) |
| Inactive, maximized | `0.40` (40%) | `0.75` (75%) | `0x00000000` (transparent) | `0xFF000000` (black!) |
| Opaque / Energy Saver | `1.00` / `0.40` | `1.00` / `0.55` | `0xFFDFDFDF` (light gray) | `0xFFDFDFDF` |

When realizing a window's state in Windows 7 mode:

```
effectiveColorBalance = g_colorBalance * colorizationOpacity
// Blend srcColor over baseColor using effectiveColorBalance, then:
if (opaque)            effectiveBlurBalance = 0.0
else if (!livePreview) effectiveBlurBalance = 1.0 - (1.0 - g_blurBalance * (1.0 - baseColor.a)) * colorizationOpacity
```

For an **inactive** Win7 floating window (`colorizationOpacity = 0.40`, Sky `blurBalance = 0.49`, `colorBalance = 0.08`):
- `effectiveColorBalance` drops from `0.08` → `0.032` (40% of active tint).
- `effectiveBlurBalance` **rises** from `0.49` → `1.0 - (1.0 - 0.49) * 0.40 = 0.796`!
- That jump in `blurBalance` (from 49% to ~80%) is what creates Windows 7's signature airy, "glassier / brighter" inactive frame look — not a separate exposure filter ([DWMBlurGlass Discussion #195](https://github.com/Maplespe/DWMBlurGlass/discussions/195)).

> **Aero+ Takeaway for `aerospace`:** Implement the exact three-term Win7 additive shader (`blurBalance * B + dot(B, Rec709) * afterglow + colorBalance * color`) in `cosmic-comp`'s glass blur shader, driving inactive windows via `colorizationOpacity = 0.40` (boosting `blurBalance` to `0.796` and scaling `colorBalance` to `0.032`) instead of lowering window opacity or faking a gray overlay. Keep Win7's transparent maximized base (`0x00000000`), not Vista's opaque black maximized frame.

---

## 2. Blur Kernel, Desaturation & Afterglow

### Exact Windows 7 D3D11 Gaussian Blur Kernel

From [`OpenGlass/D3DGlassRealizer.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/D3DGlassRealizer.cpp) (`CalculateDwmHwSamples` and `Render`), [`Common/BlurSettings.hpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/Common/BlurSettings.hpp), and [`OpenGlass/Blur.PS_BlurH.hlsl`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/Blur.PS_BlurH.hlsl):

| Property | Exact Win7 D3D11 Value | Implementation Detail |
| --- | --- | --- |
| Gaussian σ | `3.0 px` (`Direct3DStandardDeviation = 3.f`) | Fixed in D3D11 renderer; D2D path uses `BlurDeviation = 30 → BlurAmount = 9.0` |
| Filter radius | `ceil(σ × 2.3) = 7 px` | Produces `2 * 7 + 1 = 15` discrete Gaussian taps |
| Hardware tap pairing | `8` bilinear samples per pass | Pairs `(0,1), (2,3), ..., (12,13), (14)` with `hwOffset = (i0 - radius) + w1 / (w0 + w1)` |
| Intermediate downsampling | **Quarter-width horizontal** (`W >> 2 × H`) | Horizontal pass writes to 1/4-width RT; vertical pass samples it and composes colorization in one pass |
| Edge handling | `CLAMP` (D3D11) / `D2D1_BORDER_EDGE_MODE_MIRROR` (D2D) | Prevents dark vignette bleed from outside the capture rect |
| Capture / dirty expansion | `+7 px` (`filterRadius`) around glass bounds | Prevents blur seams at dirty-rect boundaries ([How OpenGlass renders glass](https://github.com/ALTaleX531/OpenGlass/wiki/How-OpenGlass-renders-glass)) |

### Why Desaturated Afterglow Exists & the Dark-Wallpaper Luminance Floor

In [`AeroColorizationEffect.hlsl`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/AeroColorizationEffect.hlsl), the second term computes `luminance = dot(B.rgb, vec3(0.2126, 0.7152, 0.0722))` and multiplies it by `afterglow.rgb * afterglowBalance`:

1. **Taming busy colorful backdrops:** Because `blurBalance` is only `0.49` on an active Sky window, raw background chroma is halved, while the `0.43` `afterglowBalance` replaces that lost brightness with **monochrome luminance tinted by the Aero hue**. Bright white or neon windows behind the frame read as unified sky-blue glass rather than muddy rainbow noise.
2. **Dark-wallpaper luminance floor:** Over pure black (`B.rgb = 0`), both `blurBalance * B.rgb` and `luminance * afterglow` evaluate to **zero**. The **only** light left on pure black is the third additive term: `colorBalance * color.rgb` (for default Sky: `0.08 * #74B8FC ≈ rgb(9, 15, 20)` — very dark!). Even in `dwmcore!GetEffectivescRGBBlendColor` ([OpenGlass `GlassKernel.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/GlassKernel.cpp)), the fallback blend color clamps alpha to `max(1 - blurBalance, 0.1)`.
3. **Aero+ improvement opportunity:** Raising `colorBalance` slightly (e.g., from `0.08` to `0.12–0.15`) or adding a subtle frosted luminance floor in `cosmic-comp` keeps glass edges and dark text legible over dark wallpapers while keeping titlebar and side-border surfaces 100% cohesive.

> **Aero+ Takeaway for `aerospace`:** Use a separable 2-pass Gaussian with `σ = 3.0 px` (7 px radius, 8 bilinear taps per pass, horizontal downsampling, mirror/clamp edge mode) and expand damage/capture rects by at least `ceil(σ * 2.3)` pixels so moving windows behind a glass frame never leave trailing seams. Keep `afterglow` luminance-driven (Rec.709) so colorful windows behind glass harmonize cleanly.

---

## 3. Glass Reflection / Shimmer Stripes

### Screen-Space Anchoring with Subtle Horizontal Parallax

The single biggest reason custom glass themes show a **visible seam between the titlebar and the 8 px side borders** is painting a reflection gradient in *widget-local* coordinates (e.g. a CSS gradient inside a headerbar that stops at the side border). Real Windows 7 never does that.

From `GlassKernel::CalculateReflectionViewport` in [`OpenGlass/GlassKernel.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/GlassKernel.cpp) and [`DWMBlurGlassExt/Backdrops/GlassReflectionBackdrop.hpp`](https://github.com/Maplespe/DWMBlurGlass/blob/e3a160c849c35415a4b959462815eebc6870270b/DWMBlurGlassExt/Backdrops/GlassReflectionBackdrop.hpp):

```cpp
// OpenGlass GlassKernel.cpp — exact Win7 virtual-screen reflection mapping
viewport.left   = (screenLeft - windowLeft)
                + ((windowLeft + windowWidth / 2.f) - (screenLeft + screenWidth / 2.f)) * parallaxIntensity;
viewport.top    = static_cast<float>(screenTop - windowTop);
viewport.right  = viewport.left + static_cast<float>(screenWidth);
viewport.bottom = viewport.top  + static_cast<float>(screenHeight);
```

Key mechanics:
- **Continuous across the entire frame:** A single reflection texture (`reflection.png` / `SQUEEGEREFLECTIONMAP`) is stretched to the **monitor / virtual-screen dimensions** and clipped to the entire glass frame geometry (titlebar + left, right, and bottom borders as one unified mask). Because the texture coordinates are continuous in screen space, there is **zero seam** where the titlebar meets the side borders.
- **Parallax default = `13%`:** `ColorizationGlassReflectionParallaxIntensity` defaults to `13` (13%) in [OpenGlass Wiki](https://github.com/ALTaleX531/OpenGlass/wiki/Configuration-and-registry-reference) (`10%` in DWMBlurGlass). At `0%` the stripes stay locked to the screen; at `13%` they glide gently as you drag a window horizontally.
- **Per-state reflection opacity** from [`OpenGlass/CustomThemeAtlasLoader.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/CustomThemeAtlasLoader.cpp) (`TMT_OPACITY` on `SQUEEGEREFLECTIONMAP`):

| Window State | Win7 Reflection Opacity | Vista Reflection Opacity | Final Effective Opacity (at default `intensity = 50%`) |
| --- | --- | --- | --- |
| Active, floating | `90%` | `90%` | `clamp(0.90 * 0.50 / 0.50, 0, 1) = 90%` of texture alpha |
| Inactive, floating | `75%` | `40%` | `75%` of texture alpha |
| Active, maximized | `90%` | `50%` | `90%` of texture alpha |
| Inactive, maximized | `75%` | `20%` | `75%` of texture alpha |

> **Aero+ Takeaway for `aerospace`:** Render the Aero diagonal shimmer/reflection in **compositor screen-space coordinates** (with `~13%` horizontal parallax) across the **entire glass region** (both SSD frames and GTK3/Chromium CSD translucent frame regions), never as a per-widget CSS background on the titlebar alone. That eliminates the titlebar-to-side-border brightness discontinuity at the root.

---

## 4. Text Legibility & Titlebar Glow

### How Windows 7 Solves Black Text on Glass

Because default Win7 Sky glass over a pure black wallpaper produces `rgb(9, 15, 20)`, black titlebar text (`#000000`) would be completely unreadable without a halo. Windows 7 solves this in two layers:

1. **Public Win32 API (`DrawThemeTextEx`)** — documented in Microsoft Learn's [Custom Window Frame Using DWM](https://learn.microsoft.com/en-us/windows/win32/dwm/customframe) and [`DrawThemeTextEx`](https://learn.microsoft.com/en-us/windows/win32/api/uxtheme/nf-uxtheme-drawthemetextex):
   - Open theme `CompositedWindow::Window`, fetch `TMT_CAPTIONFONT`, render into a 32-bit top-down DIB (`biHeight < 0`) with `DTTOPTS.dwFlags = DTT_COMPOSITED | DTT_GLOWSIZE` and `iGlowSize = 15` (or `16` in [`DWMBlurGlass/TitleTextTweaker.cpp`](https://github.com/Maplespe/DWMBlurGlass/blob/e3a160c849c35415a4b959462815eebc6870270b/DWMBlurGlassExt/Section/TitleTextTweaker.cpp), which also calls undocumented `uxtheme.dll` ordinal 126 `DrawTextWithGlow`).
   - DWMBlurGlass computes YIQ text luminance `(299R + 587G + 114B)/1000` and uses a **white glow `RGB(255,255,255)`** for dark text (`luminance <= 128`) and a **mid-gray glow `RGB(128,128,128)`** for light text.
2. **Theme Atlas 9-Slice Glow (`TextGlowMode = 1 / 2`)** — in [`OpenGlass/CaptionText.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/CaptionText.cpp) and [OpenGlass Wiki](https://github.com/ALTaleX531/OpenGlass/wiki/Configuration-and-registry-reference):
   - Real Win7 `uDWM` actually renders the titlebar text halo using the `DWM_WINDOW_THEME_PART::TEXTGLOW` 9-slice bitmap from `aero.msstyle` (expanded by `TMT_CONTENTMARGINS` around the text bounding box), which is faster and softer than per-glyph Gaussian blur and avoids harsh clipping.

### SSD vs. CSD / Chromium on Wayland

| Surface Type | Can Paint Per-Text Halo? | Recommended Aero+ Strategy |
| --- | --- | --- |
| **Native COSMIC SSD titlebars** | **Yes** (compositor owns text layout) | Render a soft white pill/halo (`~15–16 px` spread, low-opacity radial/9-slice white) strictly behind the title text bounds, matching Win7 `TEXTGLOW` |
| **Native GTK3/GTK4 CSD apps** | **Yes** (via GTK CSS `text-shadow`) | Apply subtle `text-shadow: 0 0 8px rgba(255,255,255,0.85)` scoped to `.titlebar label.title` (not whole headerbar backgrounds!) |
| **Chromium / Brave CSD** | **No** (Skia paints tabs onto one flat Wayland buffer; GTK CSS never sees tab bounds or text) | **Do not** add a full-headerbar white gradient haze (breaks glass cohesion with side borders). Instead rely on a modest frosted glass luminance floor in `cosmic-comp` (Section 2) or offer a light-text dark-wallpaper Aero preset |

> **Aero+ Takeaway for `aerospace`:** Keep the `~15 px` soft white text glow on SSD titlebars and native GTK `.title` labels, strip any full-bar white haze from Chromium CSD, and use a gentle frosted luminance floor in `cosmic-comp`'s glass shader so Chromium's unfocused tab text stays legible over dark wallpapers without creating a titlebar/border seam.

---

## 5. Frame Geometry, Bevels, Caption Cluster & Drop Shadows

### Exact Windows 7 Frame & Caption Metrics

From [`OpenGlass/CaptionMetrics.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/CaptionMetrics.cpp), [OpenGlass Wiki](https://github.com/ALTaleX531/OpenGlass/wiki/Configuration-and-registry-reference), and [DWMBlurGlass Discussion #282](https://github.com/Maplespe/DWMBlurGlass/discussions/282):

| Element | Windows 7 Exact Metric (at 96 DPI, `SM_CYSIZE = 21 px`) | Formula / Source |
| --- | --- | --- |
| Outer corner radius | **`6 px`** (`RoundRectRadius = 6`) | [OpenGlass Wiki](https://github.com/ALTaleX531/OpenGlass/wiki/Configuration-and-registry-reference) |
| Side & bottom frame border | **`8 px`** (classic Win7 `SM_CXFRAME + SM_CXPADDEDBORDER`) | 1 px outer dark hairline + 1 px inner white specular bevel + 6 px glass body + 1 px inner client recess |
| Caption button height | **`20 px`** (`0.95238 × cySize`) | [`OpenGlass/CaptionMetrics.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/CaptionMetrics.cpp) |
| Close button width (`×`) | **`49 px`** (`2.33333 × cySize`) | Widest button; also used for lone close button on tool/dialog windows |
| Maximize/Restore width (`□`) | **`27 px`** (`1.28571 × cySize`) | Flush against Minimize and Close inside one joined glass capsule |
| Minimize button width (`_`) | **`29 px`** (`1.38095 × cySize`) | Flush-top hanging from the inner top bevel |
| Caption cluster right offset | Flush to inner right border edge | Configurable via `titlebtnOffsetX` in [DWMBlurGlass #282](https://github.com/Maplespe/DWMBlurGlass/discussions/282) |
| Button hover/press glow | Atlas parts `93` (min/max), `92` (close), `94` (tool close) | [`OpenGlass/Architecture/MILComp/ButtonGlowHandler.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/Architecture/MILComp/ButtonGlowHandler.cpp) — soft bloom extending beyond button bounds (blue for min/max, warm red-orange for close) |

### Bevel & Specular Rim Anatomy (Why Real Win7 Feels Like Cut Glass)

1. **Outer 1 px dark hairline** (`rgba(0, 0, 0, 0.55–0.70)` active, `~0.35` inactive): Defines the crisp silhouette against both light and dark wallpapers.
2. **Inner 1 px white specular highlight** (`rgba(255, 255, 255, 0.55–0.70)` top/left/right/bottom): Catches light around the perimeter; must wrap **continuously** around all four corners without resetting between titlebar and side borders.
3. **Inner client-area recess** (1 px dark inner rim + 1 px light outer lip around the client content box): Visually seats the opaque application content *inside* the glass slab.
4. **Caption button capsule:** Hangs flush from the top inner border bevel (0 px top gap), with **0 px gaps** between `_`, `□`, and `×` separated only by 1 px vertical internal dividers, and a subtle ambient glow behind the capsule on hover/active states.
5. **Drop shadow elevation:** Active windows cast a wide, soft ambient drop shadow (`~20–24 px` blur, subtle downward Y offset) while inactive windows drop to a tighter, lighter shadow (`~10–12 px`, ~50% opacity) to establish clear Z-order depth alongside the `0.40` inactive `colorizationOpacity` shift.

> **Aero+ Takeaway for `aerospace`:** Keep the `6 px` outer corner radius, `8 px` frame borders, `29 / 27 / 49 × 20 px` joined flush-top caption cluster, continuous 1 px dark outer + 1 px white inner perimeter bevel, and distinct active vs. inactive shadow elevation. Ensure GTK3 CSD frames (Brave/Chromium) use the exact same 1 px outer/inner bevel values as SSD windows so the corner join is invisible.

---

## 6. Known Pitfalls & Engineering Notes from Issues & Discussions

Real-world bugs and hard-won fixes documented across `OpenGlass` and `DWMBlurGlass`:

1. **sRGB vs. Linear / scRGB & HDR SDR-Boost Trap** ([DWMBlurGlass #195](https://github.com/Maplespe/DWMBlurGlass/discussions/195), [`OpenGlass/GlassKernel.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/GlassKernel.cpp), [`OpenGlass/Util.hpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/Util.hpp)):
   - Applying Win7's additive `blurBalance` / `afterglowBalance` / `colorBalance` weights in raw sRGB vs. linear/scRGB produces noticeably different perceived brightness (especially for Sky `#74B8FC`). OpenGlass converts tint/afterglow via `Color::sRGBToscRGB` and scales by `sdrBoost` when compositing on HDR swap chains. On Wayland/cosmic-comp, ensure the blur shader and tint math operate consistently in one color space (and apply SDR white-level scaling on HDR outputs).
2. **Premultiplied Alpha Corruption on Text & Bitmaps** ([`DWMBlurGlass/TitleTextTweaker.cpp`](https://github.com/Maplespe/DWMBlurGlass/blob/e3a160c849c35415a4b959462815eebc6870270b/DWMBlurGlassExt/Section/TitleTextTweaker.cpp)):
   - GDI/bitmap text rendering without `WICBitmapUsePremultipliedAlpha` produces dark fringes around glowing white halos. Always render and composite text glows in premultiplied alpha.
3. **Double-Compositing & Corner Seams** ([OpenGlass Discussion #347](https://github.com/ALTaleX531/OpenGlass/discussions/347)):
   - Overlapping semi-transparent border geometry or mismatched alpha between titlebar and side strips causes visibly brighter/darker "hot corners" or a horizontal seam where the titlebar meets the side border. Paint the glass backdrop once over a **unified non-overlapping frame geometry** (outer rounded rect minus inner client rect), never four overlapping rectangles.
4. **Occlusion Culling & Blur Safety Zone** ([OpenGlass Wiki — How OpenGlass renders glass](https://github.com/ALTaleX531/OpenGlass/wiki/How-OpenGlass-renders-glass), `GlassSafetyZoneMode`):
   - Compositors normally cull content occluded by opaque windows in front. Glass windows **must not** be marked as opaque occluders, and dirty/damage rectangles behind glass must be expanded by `ceil(σ * 2.3)` (7 px at `σ = 3`) so sliding a window behind a stationary glass border never leaves stale blurred strips.
5. **Energy Saver / Opaque Fallback** ([OpenGlass Wiki](https://github.com/ALTaleX531/OpenGlass/wiki/Configuration-and-registry-reference)):
   - Real Win7 and OpenGlass switch to `opaque = true` (`blurBalance = 0`, `baseColor = 0xFFDFDFDF`) on battery/energy-saver or low-power mode. Supporting an opaque fallback in `aerospace` is a clean Aero+ power-saving feature.
6. **HiDPI / Fractional Scaling & Caption Metrics** ([OpenGlass Wiki](https://github.com/ALTaleX531/OpenGlass/wiki/Configuration-and-registry-reference), [`CaptionMetrics.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/CaptionMetrics.cpp)):
   - Scale caption button dimensions from logical `cySize` ratios (`0.952`, `1.381`, `1.286`, `2.333`) rather than raw physical pixels, and round blur capture bounds outward to integer physical pixels to avoid 1 px subpixel shimmer on fractional-scaled Wayland outputs.
7. **GTK CSD Global CSS Leakage (Wayland/Linux Specific):**
   - Chromium's `NavButtonProviderGtk` requires synthetic margin/spacing workarounds that break native GTK3/GTK4 `HeaderBar` apps if applied globally in `~/.config/gtk-3.0/gtk.css`. Scope Chromium-specific button geometry hacks strictly to Chromium selectors (or a Chromium-only GTK theme) and validate against a native GTK CSD app.

---

*Sources verified at commits `ALTaleX531/OpenGlass@e1072deb`, `Maplespe/DWMBlurGlass@e3a160c8`, and `ALTaleX531/dwm_colorization_calculator@3ae8e971`.*
