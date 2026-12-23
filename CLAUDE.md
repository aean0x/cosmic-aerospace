@AGENTS.md

# COSMIC Aerospace — agent entry

`AGENTS.md` (imported above) is the single source of truth: shared modules, architecture map, hard invariants, and verification.

## Where to look

- `README.md` — product overview, flake install, credits.
- `crates/AGENTS.md`, `nix/AGENTS.md`, `patches/AGENTS.md` — scoped guides for each code area.
- `.agents/skills/aero-design-reference/SKILL.md` — load before any visual, shader, theme, CSS, asset, or applet change.
- `bash scripts/proofread.sh` — run before every commit; it must end with `proofread: ok`.

## Stop rules

- Never fork COSMIC, `libcosmic`, `cosmic-files`, or Chromium/Brave; style only through `CosmicTheme/v2`, `apply_theme_global`, `home.activation`, native sound themes, and narrow overlays in `patches/`.
- Compile and test only on `nix-pc`; take every screenshot inside an isolated nested Wayland session.
- Never touch the live desktop, reboot `nix-pc`, or kill `display-manager.service`.
- Never commit an AI-upscaled or regenerated bitmap asset without explicit owner side-by-side (Original vs. New) sign-off.
- Never create `docs/`, `plans/`, or any `.md` file outside the allowlist enforced by `scripts/proofread.sh`.
- Attribute every commit to `Achaean Engineering LLC <3682177+aean0x@users.noreply.github.com>`.
- `"Blocked: <reason>, tried <x>"` is a valid finish; never weaken a visual, host-safety, or no-fork guardrail to force a pass.
