# COSMIC Aerospace (`aerospace`)

Standalone, host-agnostic NixOS + Home Manager flake delivering **"Alternate-Universe Windows 8 — Evolved Aero"** on System76 COSMIC DE (`epoch-1.12.0`): authentic Windows 7 Aero visual DNA (glass physics, specular bevels, luminous feedback, physical motion) evolved cleanly onto COSMIC's modern HiDPI canvas.

## Shared modules: search here first

Before adding a helper, color/DWM math routine, panel widget, Nix config helper, or shader constant, find its row or `rg` for precedent. Reuse or extend it; state what you reused in the PR. When you add or retire a shared module, update this table in the same PR (`scripts/proofread.sh` fails on any listed path that does not exist).

|When you need to...|Use|
|---|---|
|compute Win7 DWM 3-term colorization, active/inactive glass tint, or accent conversions|`crates/aero-common/src/{dwm,color}.rs`; `nix/lib/glass-presets.nix`|
|read/write applet config, taskbar settings, pinned apps, or shared panel layout|`crates/aero-common/src/{config,tasks_config,pins,panel}.rs`|
|render shared Aero context menus, radial hover glow, or Aero Peek IPC hooks|`crates/aero-common/src/{context_menu,radial_glow,peek}.rs`|
|change Start orb/menu, Superbar task grouping, drag-to-reorder, or live thumbnails|`crates/aero-start/src/{app,avatar,catalog,config,hover_aim,launch,launcher,nav,orb,places,power,recent_files,theme}.rs`; `crates/aero-start/src/view/{mod,sidebar,categories,results,search_bar,settings}.rs`; `crates/aero-tasks/src/{app,task_button,reorder,thumbnail,wayland}.rs`|
|change tray applets (clock/calendar, show-desktop)|`crates/aero-clock/src/app.rs`; `crates/aero-show-desktop/src/{app,wayland}.rs`|
|change compositor glass blur, shimmer parallax, SSD glass frames, captions, Snap/Peek animations, Peek hook, or popup drop shadows|`patches/cosmic-comp/{0001-aero-glass-blur-and-reflection,0002-win7-ssd-glass-frame-and-captions,0003-win7-enforce-ssd-and-no-active-hint,0004-win7-aero-window-animations,0005-win7-layer-scale-and-minimize-order,0006-win7-aero-peek-hook,0007-win7-x11-workarea-and-toast-clamp,0008-win7-popup-drop-shadows}.patch`|
|change Superbar panel gloss or COSMIC applet patch overlays|`patches/cosmic-panel/0001-win7-superbar-gloss-background.patch`; `patches/cosmic-applets/{0001-status-area-white-symbolic-and-spacing,0002-libcosmic-aero-glass-applet-hover-and-width}.patch`|
|wire `CosmicTheme/v2` tokens, Home Manager activation, GTK3/4/Qt/sound themes, or NixOS module options|`nix/modules/{nixos,home-manager}.nix`; `nix/lib/cosmic-config-writer.nix`; `nix/overlays.nix`; `nix/pkgs/{aero-applets,aero-glass-assets,atp-assets}.nix`|
|check DWM math, 16 stock presets, control grammar, COSMIC guardrails, or upstream token wishlist|`.agents/skills/aero-design-reference/{SKILL,SOURCE}.md`; `.agents/skills/aero-design-reference/rules/{AERO_PLUS_DWM_LIBRARY,01-glass-and-materials,02-color-and-surface-system,03-controls-and-component-grammar,04-cosmic-implementation-guardrails,UPSTREAM_COSMIC_TOKENS}.md`|
|run nested visual captures, deterministic metrics, or rubric checks|`scripts/stage1-validate.sh`; `scripts/stage2-visual-loop/{visual-loop.sh,capture-suite.sh,capture-1to1.sh,probe-metrics.py,RUBRIC.json}`|

## Architecture

```mermaid
flowchart LR
  N["nix/ (NixOS + Home Manager)"] --> T["CosmicTheme/v2 + GTK3/4 + Qt + Sound"]
  N --> O["nix/overlays.nix"]
  O --> P["patches/ (cosmic-comp, cosmic-panel, cosmic-applets)"]
  O --> C["crates/ (aero-common + 4 COSMIC applets)"]
  P --> W["COSMIC Wayland Session (Aero Glass + SSD/CSD + Snap/Peek)"]
  C --> W
```

## Feature sets and extension points

|Feature set|Owner folders & nested guides|
|---|---|
|Compositor glass, frames & animations|`patches/cosmic-comp/`, `patches/cosmic-panel/`, `patches/cosmic-applets/` — read `patches/AGENTS.md`|
|COSMIC panel applets & shared Rust core|`crates/aero-common/`, `crates/aero-{start,tasks,clock,show-desktop}/` — read `crates/AGENTS.md`|
|NixOS/HM modules, tokens & cross-toolkit CSS|`nix/`, `assets/config/`, `assets/themes/` — read `nix/AGENTS.md`|
|Aero design & DWM reference specs|`.agents/skills/aero-design-reference/` — load `.agents/skills/aero-design-reference/SKILL.md`|
|Stage 1 & Stage 2 visual verification|`scripts/stage1-validate.sh`, `scripts/stage2-visual-loop/`, `STAGE2_VISUAL_RUNBOOK.md`, `reference/`|

## Non-negotiables

1. **No-fork boundaries:** Style via `CosmicTheme/v2`, `apply_theme_global`, `home.activation`, GTK3/4 & Qt CSS, native freedesktop/COSMIC sound themes, and narrow overlays in `patches/`. Never fork COSMIC, `libcosmic`, `cosmic-files`, or Chromium/Brave.
2. **Design precedent first:** Before any visual, shader, theme, CSS, or applet edit, load `.agents/skills/aero-design-reference/SKILL.md`. Keep "Alternate-Universe Windows 8 — Evolved Aero" (80% authentic Win7 Aero DNA, 20% modern HiDPI/legibility restraint).
3. **Inherit DPI & context-menu colors from COSMIC:** Never hardcode pixel-scale assumptions or override COSMIC's context-menu surface/text colors with mismatched static values.
4. **Strict Chromium GTK3 CSD scoping:** Scope Chromium/Brave headerbar rules strictly to Chromium's `.header-bar` selector and exclude them from `gtk-4.0`; verify against a native GTK CSD app.
5. **AI bitmap upscaling gate:** Prefer vector/shader/CSS. Never commit an AI-upscaled or regenerated bitmap asset without explicit owner side-by-side (Original vs. New) sign-off.
6. **Host & safety discipline:** Never run `cargo` or `nix build` on `belpointe-lenovo`. Compile and visually test only on `nix-pc` inside an isolated nested session. Never reboot `nix-pc` or kill `display-manager.service`.
7. **Git & attribution discipline:** Stage files by name (never `git add .`, `git add -A`, or `git commit -a`). Attribute commits and headers to `Achaean Engineering LLC (achaean.dev)` or `Ian Benson on behalf of Achaean Engineering LLC`, never an individual name alone.
8. **Blockers are valid:** `"Blocked: <reason>, tried <x>"` is a finished report; never weaken a visual, host-safety, or no-fork guardrail to force a pass.

## Verify

```bash
bash scripts/proofread.sh                    # doc allowlist, no-docs guard, line caps, links, shared modules (safe on any host)
./scripts/stage1-validate.sh                 # nix-pc ONLY: multi-host flake eval + Stage 1 build/bench
./scripts/stage2-visual-loop/visual-loop.sh  # nix-pc ONLY: isolated nested compositor capture + probe-metrics
```

## Documentation rules

- **No `docs/` folder** and **no committed plan/decision/memo markdown files** in the repo. Design reference specs live under `.agents/skills/aero-design-reference/`.
- Do not add a `.md` file outside the allowlist without explicit owner approval. The tracked set is `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, `README.md`, `STAGE2_VISUAL_RUNBOOK.md`, `crates/AGENTS.md`, `patches/AGENTS.md`, `nix/AGENTS.md`, `.agents/skills/*/SKILL.md`, `.agents/skills/*/SOURCE.md`, and `.agents/skills/*/rules/*.md`.
- Zero private coordination IDs, turn IDs, or private Tailscale IPs in tracked markdown, commits, or PR bodies.
- Write only what the code cannot say: a prohibition, a measured number, a primary-source DWM/Win7 constant, or an operational order. One home per fact.
- Caps enforced by `scripts/proofread.sh`: `CLAUDE.md` <= 40 lines; `README.md` <= 60; `AGENTS.md`, `CONTRIBUTING.md`, and component `*/AGENTS.md` <= 130; `.agents/skills/*/{SKILL,SOURCE}.md` <= 330; `.agents/skills/*/rules/*.md` and `STAGE2_VISUAL_RUNBOOK.md` <= 360.
