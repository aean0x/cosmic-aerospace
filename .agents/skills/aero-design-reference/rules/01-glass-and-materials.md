# 01 — Glass & Material Physics (Cheat Sheet)

*Distilled programming reference. For full HLSL listings, `themecpl.dll` slider curves, and HDR/premultiplied-alpha proofs, see [`./AERO_PLUS_DWM_LIBRARY.md`](./AERO_PLUS_DWM_LIBRARY.md).*

## 1. Windows 7 Three-Term Additive Colorization

Win7 Aero glass is **not** a single alpha-blended tint (that was Vista). From `dwmcore.dll` via [`OpenGlass/AeroColorizationEffect.hlsl@e1072deb`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/AeroColorizationEffect.hlsl) and [DWMBlurGlass #195](https://github.com/Maplespe/DWMBlurGlass/discussions/195):

```glsl
float L = dot(B.rgb, vec3(0.2126, 0.7152, 0.0722));   // Rec.709 luminance of blurred backdrop B
vec3 result = blurBalance      * B.rgb                 // 1. Raw blurred backdrop
            + L                * (afterglow.rgb * afterglowBalance)  // 2. Desaturated luminance-modulated afterglow
            + coverage         * (color.rgb     * colorBalance)      // 3. Direct colorization tint (luminance floor)
            + (1.0 - coverage) * fallback.rgb;         // 4. Fallback where backdrop alpha < 1
```

| Default Win7 **Sky** Parameter | Value | Role |
| --- | --- | --- |
| `ColorizationColor` / `Afterglow` | `0x6B74B8FC` (`#74B8FC`, α `42%`) | Base RGB; alpha only drives `themecpl.dll` balance curves |
| `colorBalance` | `0.08` (`8 / 100`) | Direct additive tint; the **only** light over pure black |
| `afterglowBalance` | `0.43` (`43 / 100`) | Tames busy colored windows into monochrome Aero-tinted glow |
| `blurBalance` | `0.49` (`49 / 100`) | Pass-through backdrop weight (`color + afterglow + blur == 1.0`) |
| `GlassReflectionIntensity` | `0.50` (`50 / 100`) | Scales reflection overlay (`baseOpacity * intensity / 0.5`) |
| `OpaqueBlend` / Battery fallback | `false` (`0xFFDFDFDF` when `true`) | Forces `blurBalance = 0` over light-gray opaque base |

## 2. Active vs. Inactive Airy Scaling

From `uDWM!CGlassColorizationParameters::AdjustWindowColorization` ([`OpenGlass/GlassKernel.cpp@e1072deb`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/GlassKernel.cpp)):

```
effectiveColorBalance = colorBalance * colorizationOpacity
effectiveBlurBalance  = 1.0 - (1.0 - blurBalance * (1.0 - baseColor.a)) * colorizationOpacity
```

| Window State | `colorizationOpacity` | `baseColor` | Sky `effectiveColorBalance` | Sky `effectiveBlurBalance` |
| --- | --- | --- | --- | --- |
| Active (floating or maximized) | `1.00` | `0x00000000` | `0.080` | `0.490` |
| Inactive (floating or maximized) | `0.40` | `0x00000000` | `0.032` | `0.796` *(airier / glassier!)* |

- **Critical:** Inactive Win7 frames look lighter because `blurBalance` jumps from `0.49 → 0.796`, **not** because of a gray overlay or reduced window opacity. Keep Win7's transparent maximized base (`0x00000000`), never Vista's opaque black (`0xFF000000`).

## 3. Gaussian Blur Kernel & Damage Expansion

From [`OpenGlass/D3DGlassRealizer.cpp@e1072deb`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/D3DGlassRealizer.cpp) & [`Common/BlurSettings.hpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/Common/BlurSettings.hpp):

| Property | Exact Win7 D3D11 Value | Implementation Rule |
| --- | --- | --- |
| Gaussian `σ` | `3.0 px` | Fixed D3D11 standard deviation |
| Filter radius | `ceil(σ × 2.3) = 7 px` | 15 discrete taps → **8 bilinear samples/pass** |
| Pass structure | Separable H + V; H writes `W/4 × H` | Vertical pass samples quarter-width RT & composites colorization |
| Edge / capture | `CLAMP` / `MIRROR`; `+7 px` dirty rect | Prevents dark vignette bleed & trailing seams; round capture bounds outward to integer physical px on fractional scaling |

## 4. Screen-Space Reflection Parallax

From `GlassKernel::CalculateReflectionViewport` ([`OpenGlass/GlassKernel.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/GlassKernel.cpp)) & [`CustomThemeAtlasLoader.cpp`](https://github.com/ALTaleX531/OpenGlass/blob/e1072deb16a00a47003cd06b80c4c9d7577e93ff/OpenGlass/CustomThemeAtlasLoader.cpp):

- Stretch one reflection texture (`SQUEEGEREFLECTIONMAP`) to **virtual-screen dimensions** and clip it to the **entire unified glass frame** (titlebar + `8 px` side/bottom borders). Never paint per-widget CSS shimmer on a titlebar alone.
- Horizontal parallax: **`13%`** default (`ColorizationGlassReflectionParallaxIntensity = 13`).
- Reflection opacity: **`90%`** active (floating or maximized), **`75%`** inactive.

## 5. Frame Geometry, Bevels & Dark-Wallpaper Legibility

| Element | Verified Win7 Metric (96 DPI) | Source |
| --- | --- | --- |
| Outer corner radius | `6 px` | `khang-nd/7.css/_window.scss`, `AERO_PLUS_DWM_LIBRARY.md` |
| Frame side/bottom border | `8 px` | `AERO_PLUS_DWM_LIBRARY.md` §5 |
| Perimeter double-bevel | `1 px` dark outer (`#000000B3`) + `1 px` white inner specular (`#FFFFFFAA`) | `khang-nd/7.css/_window.scss` |
| Caption cluster (`_` / `□` / `×`) | `29 / 27 / 49 × 20 px` (joined flush-top, `5 px` bottom radii) | `OpenGlass/CaptionMetrics.cpp` (`cySize = 21 px`), `7.css` |
| SSD / GTK `.title` halo | `15–16 px` soft white `TEXTGLOW` pill behind dark title text (premultiplied alpha) | MS Learn `DrawThemeTextEx`, `OpenGlass/CaptionText.cpp`, `DWMBlurGlass/TitleTextTweaker.cpp` |
| Chromium / Brave CSD legibility | **No** full-bar white CSS haze; raise `colorBalance` floor to `0.12–0.15` *(Aero+ adaptation)* | `AERO_PLUS_DWM_LIBRARY.md` §2, §4 |
