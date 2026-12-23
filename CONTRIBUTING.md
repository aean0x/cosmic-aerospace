# Contributing

`aerospace` is a host-agnostic NixOS + Home Manager flake with Rust COSMIC applets (`crates/`), narrow compositor/panel/file-manager patch overlays (`patches/`), and theme/asset modules (`nix/`, `assets/`). Code and primary-source specs are the source of truth. `AGENTS.md` carries the shared-modules index, architecture, non-negotiables, and doc rules; this file carries the feature-integration path, host workflow, and evidence bar.

## Feature-integration path

Follow these steps in order before writing code:

1. **Scout first:** Read `AGENTS.md` (**Shared modules** and **Feature sets**), the relevant nested `AGENTS.md` (`crates/AGENTS.md`, `patches/AGENTS.md`, or `nix/AGENTS.md`), and `rg` for existing helpers, shader constants, or tokens.
2. **Design check:** For any visual, shader, theme, CSS, or applet work, load `.agents/skills/aero-design-reference/SKILL.md` and read the matching rule doc under `.agents/skills/aero-design-reference/rules/`.
3. **Fit check (pick the highest row that fits):**
   - *Token or CSS dial-in* — adjust `CosmicTheme/v2`, `nix/lib/glass-presets.nix`, or scoped GTK/Qt CSS.
   - *Applet or shared helper* — extend `crates/aero-common/` or an existing `crates/aero-*` applet.
   - *Compositor/panel patch* — update the relevant narrow patch in `patches/` only when COSMIC lacks the needed hook; never fork COSMIC, `libcosmic`, `cosmic-files`, or Chromium/Brave.
4. **Reuse & precedent:** Reuse `crates/aero-common/` for DWM math, config, context menus, radial glow, and Peek hooks. State checked precedents and reference docs in the PR body.
5. **One plan = one PR into `main`.**

## Host split & local verification

| Host | Permitted actions | Hard prohibitions |
| --- | --- | --- |
| `belpointe-lenovo` (edit / inference host) | Planning, file edits, `bash scripts/proofread.sh`, `git push` | **Never** run `cargo build`, `cargo test`, or `nix build` (fat-LTO `cosmic-comp` uses ~11.4 GiB RSS) |
| `nix-pc` (build & visual test host) | `cargo` / `nix build`, `./scripts/stage1-validate.sh`, isolated nested-session `visual-loop.sh` / captures | **Never** reboot `nix-pc`, kill `display-manager.service`, or touch the owner's live desktop windows |

Always run `bash scripts/proofread.sh` before pushing; it runs safely on any host without compiling.

## Branches, commits, and PRs

- Branch from `origin/main` with a descriptive prefix (`feat/`, `fix/`, `docs/`, `chore/`).
- Stage files by name — never `git add .`, `git add -A`, or `git commit -a`.
- Attribute commits and file headers to `Achaean Engineering LLC (achaean.dev)` or `Ian Benson on behalf of Achaean Engineering LLC`, never an individual name alone.
- Keep PRs self-contained: list reused shared modules, reference specs consulted, and verification evidence (including nested screenshots for visual changes).

## Evidence bar

Match each change kind to its cheapest sufficient proof:

| Change kind | Required proof before merge |
| --- | --- |
| Docs / skills / entry files | `bash scripts/proofread.sh` prints `proofread: ok` |
| Nix modules / `CosmicTheme/v2` / GTK / Qt CSS | `bash scripts/proofread.sh` + `nix flake check` / `./scripts/stage1-validate.sh` on `nix-pc` + nested screenshot when visible |
| Rust applets (`crates/`) | `cargo test` & `nix build` on `nix-pc` + isolated nested-session screenshot verifying DPI & context-menu inheritance |
| Compositor / panel patches (`patches/`) | `nix build` & shader/unit tests on `nix-pc` + isolated nested-session before/after screenshot & `probe-metrics.py` |
| AI-upscaled or regenerated bitmap assets | Explicit owner side-by-side (**Original vs. New**) visual sign-off before committing |

## Safety & architectural habits

- **Host-agnostic Nix modules:** Never hardcode hostnames, display names, GPU PCI IDs, or private IPs in `nix/` or repo docs.
- **Scoped Chromium GTK3 CSD:** Keep Chromium/Brave headerbar rules scoped to `.header-bar` in GTK3 only, excluded from `gtk-4.0`, and verify native GTK3/GTK4 CSD apps are unaffected.
- **Inherit from COSMIC:** Never override COSMIC's global DPI/scale or hardcode static context-menu colors in `aero-common` / `aero-*` applets.
- **Track upstream wishlist cleanly:** Log missing `CosmicTheme/v2` tokens in `.agents/skills/aero-design-reference/rules/UPSTREAM_COSMIC_TOKENS.md` instead of forking `libcosmic`.
