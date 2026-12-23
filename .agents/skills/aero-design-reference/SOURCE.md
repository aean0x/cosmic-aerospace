# Aero Design Reference — Sources & Provenance

This reference skill consolidates primary-source Windows 7 DWM reverse-engineering measurements with the **"Alternate-Universe Windows 8 — Evolved Aero"** North Star design system for `aerospace`.

## Primary Technical Sources

| Topic | Primary Sources | Reference File |
| --- | --- | --- |
| DWM 3-term additive glass equation, HLSL blur/colorization, `themecpl.dll` balance curves, HDR/alpha pitfalls | `OpenGlass`, `DWMBlurGlass`, `dwm_colorization_calculator`, Microsoft Learn DWM API docs | [`rules/AERO_PLUS_DWM_LIBRARY.md`](./rules/AERO_PLUS_DWM_LIBRARY.md), [`rules/01-glass-and-materials.md`](./rules/01-glass-and-materials.md) |
| 16 stock Windows 7 glass presets, `Aero.msstyles` surface/text tokens, Segoe UI typography | `themecpl.dll` registry presets, `Aero.msstyles`, Evolved Aero North Star | [`rules/02-color-and-surface-system.md`](./rules/02-color-and-surface-system.md) |
| Win7 control geometry, `45%` split-gloss pushbuttons, `29/27/49 x 20 px` caption cluster, Superbar states | `Aero.msstyles` part/state measurements, Windows UX Interaction Guidelines | [`rules/03-controls-and-component-grammar.md`](./rules/03-controls-and-component-grammar.md) |
| COSMIC `epoch-1.12.0` surface mapping, no-fork boundaries, DPI/context-menu inheritance, CSD scoping | `libcosmic/cosmic-theme` v2, `cosmic-comp`, `cosmic-panel`, standing `aerospace` decisions | [`rules/04-cosmic-implementation-guardrails.md`](./rules/04-cosmic-implementation-guardrails.md) |
| Upstream `CosmicTheme/v2` & `cosmic-settings-daemon` token gaps | Upstream COSMIC schema audit (logged instead of forking `libcosmic`) | [`rules/UPSTREAM_COSMIC_TOKENS.md`](./rules/UPSTREAM_COSMIC_TOKENS.md) |

## Maintenance Rule

- Keep every design constant in one home under `rules/`.
- Update `rules/UPSTREAM_COSMIC_TOKENS.md` when an upstream COSMIC theme token lands or a new gap is found; never fork `libcosmic` to add a token.
