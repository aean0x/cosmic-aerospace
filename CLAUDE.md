@AGENTS.md

Read `CONTRIBUTING.md` before making any change. Follow its integration path in order: scout -> fit check -> reuse & precedent -> design & guardrails -> one PR into `main`.

Repo skills live in `.agents/skills/` (symlinked into `.claude/skills/`):
- `aero-design-reference` — load before any visual, shader, theme, CSS, or applet change (holds the full Aero/DWM reference library under `rules/`).
- `aero-pr-loop` — branch from `origin/main`, edit on `belpointe-lenovo`, compile & nested-verify only on `nix-pc`, and open one ready PR into `main`.
- `aero-proofread` — run `bash scripts/proofread.sh` and fix doc allowlist, no-`docs/`, line-cap, broken-link, private-ID, or shared-module findings.

Stop rules:
- Never fork COSMIC, `libcosmic`, `cosmic-files`, or Chromium/Brave; stay on `CosmicTheme/v2`, `apply_theme_global`, `home.activation`, native sound themes, and narrow overlays in `patches/`.
- Never run `cargo` or `nix build` on `belpointe-lenovo`; compile and visually verify only on `nix-pc` inside an isolated nested session.
- Never reboot `nix-pc` or kill `display-manager.service`.
- Never commit an AI-upscaled or regenerated bitmap asset without explicit owner side-by-side (Original vs. New) sign-off.
- Never create a `docs/` folder, unallowlisted `.md` files, or committed plan/memo files.
- `"Blocked: <reason>, tried <x>"` is a valid finish; never weaken visual, host-safety, or no-fork guardrails.
