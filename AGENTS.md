# COSMIC Aerospace (`aerospace`)

Standalone, host-agnostic NixOS + Home Manager flake delivering **Fluent with Aero Glass elements** on System76 COSMIC Desktop (Aero where the shell owns the surface, Fluent where modern toolkits already do).

## Doc ownership map

Each doc owns one job. Never duplicate content across files; link to the owner instead.

| File | Owns |
| --- | --- |
| `AGENTS.md` (this file) | Entry point, shared-module index, change placement, hard invariants, build/CI/branch model |
| `crates/AGENTS.md` | Rust applet crate map and `aero-common` reuse rules |
| `nix/AGENTS.md` | NixOS/HM module map, config activation, and GTK/Qt CSS scoping rules |
| `patches/AGENTS.md` | Patch series architecture, externalized shader contract, and patch add/edit/rebase procedure |
| `upstream.md` | Upstream patch ledger (31 patches) and upstream PR framing rules |
| `reference/patch-surface.md` | Patch-surface line/hunk/fragility audit and ranked upstream retirement impact |
| `reference/FLUENT_AERO_DESIGN.md` | Visual standard: material hierarchy, geometry, and Fluent 2 → Aero homogenous color math |
| `reference/PERFORMANCE_GUIDE.md` | Rendering, redraw, damage, popup-pipeline, blur/GL rules, and nested GPU/visual validation |
| `reference/BENCHMARKS.md` | Measured Start menu and taskbar benchmark ledger |
| `.agents/skills/aero-design-reference/SKILL.md` | Primary-source Win7 DWM equations, palettes, control specs, and `CosmicTheme/v2` slots |
| `README.md` | User-facing showcase, quick start, Cachix/install instructions, distro support matrix |

## Shared modules

Before adding a helper, color/DWM routine, panel widget, Nix helper, or shader constant, reuse or extend the canonical owner below (`scripts/proofread.sh` fails on any missing path).

| When you need to... | Use |
| --- | --- |
| compute Win7 DWM colorization, glass tint, shared accent shading, or accent conversions | `crates/aero-common/src/{dwm,color}.rs`; `nix/lib/glass-presets.nix` |
| read/write applet config, taskbar settings, pins, or panel layout | `crates/aero-common/src/{config,tasks_config,pins,panel}.rs` |
| render context menus, radial hover glow, or Aero Peek / minimize IPC | `crates/aero-common/src/{context_menu,radial_glow,peek,minimize}.rs` |
| build or style the stock-shaped taskbar right-click menu | `crates/aero-common/src/task_menu.rs` |
| draw shared Aero UI widgets, live COSMIC theme/popup palette, glass tiles, icons, animations, notification puck, or Wayland helpers | `crates/aero-common/src/{lib,theme,ui,glass_tile,icons,animation,workspace_preview,puck}.rs` |
| draw preview cards or screencopy thumbnails | `crates/aero-common/src/{preview_layout,screencopy}.rs` |
| share process helpers across applets | `crates/aero-common/src/process.rs` |
| change the Start menu, taskbar, clock, Show Desktop, workspaces, Alt-Tab, or clipboard applets | `crates/aero-start/src/`; `crates/aero-tasks/src/`; `crates/aero-clock/src/`; `crates/aero-show-desktop/src/`; `crates/aero-workspaces/src/`; `crates/aero-alttab/src/`; `crates/aero-clipboard/src/` |
| change compositor glass/frames/animations/Peek, Superbar/tray, overview, or app/iced patches | `patches/cosmic-comp/`; `patches/cosmic-panel/`; `patches/cosmic-workspaces/`; `patches/cosmic-applets/`; `patches/cosmic-notifications/`; `patches/cosmic-apps/`; `patches/smithay/` |
| share Nix option tables, session vars, icon aliases, patch readers, or iced patch helpers | `nix/lib/common.nix`; `nix/lib/icon-aliases.nix`; `nix/lib/patches.nix`; `nix/lib/iced-patch.nix`; `nix/pkgs/aerospace-src.nix` |
| wire NixOS/HM modules, config activation, overlays, or package derivations | `nix/modules/{nixos,home-manager}.nix`; `nix/lib/cosmic-config-writer.nix`; `nix/overlays.nix`; `nix/pkgs/{aero-applets,aero-glass-assets,atp-assets}.nix` |
| edit GLSL shaders, CSS/theme generators, captions, orbs, or icons | `assets/shaders/`; `assets/config/render-assets.py`; `assets/config/`; `assets/captions/`; `assets/orbs/`; `assets/icons/` |
| run validation, nested captures, or mathematical pixel seam checks | `scripts/stage1-validate.sh`; `scripts/stage2-visual-loop/`; `scripts/stage2-visual-loop/glass_seam_verify.py` |
| build portable release binaries/packages, verify releases, or push Cachix | `packaging/build-binaries.sh`; `packaging/build.py`; `packaging/check-release.sh`; `scripts/check-release-tag.sh`; `scripts/push-cache.sh`; `.github/workflows/release.yml` |
| test distro VM installs, rebase COSMIC Epoch, or regenerate patches | `.omp/skills/distro-vm-testing/SKILL.md`; `.omp/skills/cosmic-rebase/SKILL.md`; `.omp/skills/nix-cosmic-comp-patch-series-regen/SKILL.md` |

## Reuse & Lean Codebase Rules

1. **Where a change goes (lowest-level-first):** solve a visual, behavioral, or timing requirement once at the lowest shared layer in this order: (a) theme/CSS/config/asset (`assets/config/`, `assets/shaders/`, `nix/lib/cosmic-config-writer.nix`), (b) shared Rust substrate and constants (`crates/aero-common/`), (c) isolated Aero module behind a one-line hook in `patches/` (follow `patches/AGENTS.md`). Never add per-app special cases, duplicate constants, or forks.

   Session identity (GTK theme, icon theme, cursor theme, cursor size, UI font) is `assets/config/aero-identity.json`. The login seed writes those keys into the `user` and `cosmic` dconf databases on every login, and only when the stored value differs. System dconf defaults and schema overrides do not override keys already stored in those databases. `cosmic-settings-daemon` writes `gtk-theme` to `adw-gtk3` and mirrors compositor `cursor-size`; lock those two keys to the identity values in the system database so the daemon cannot replace them. Do not race the daemon with a later rewrite.
   A performance fix must keep the resting layout. Do not pin a popup to its maximum size when the previous layout sized itself to its content.

2. **Rule of One for substrate, Rule of Three for domain logic:** put UI/theme primitives, I/O watchers, Wayland subscriptions, and test harnesses in the shared library on first write; keep feature-specific logic local until 2–3 callers prove the seam.
3. **Data over boilerplate & delete on arrival:** express 3+ same-shape entries as one data table + loop, and delete dead flags, superseded paths, and unused helpers in the same change.
4. **Design & performance precedence:** load `.agents/skills/aero-design-reference/SKILL.md` and `reference/FLUENT_AERO_DESIGN.md` before any visual/shader/CSS/UI edit, and `reference/PERFORMANCE_GUIDE.md` before any rendering/redraw/animation/blur/shadow edit.
5. **Mathematical visual proof:** run `scripts/stage2-visual-loop/glass_seam_verify.py` (with fresh mtimes) instead of eyeballing borders, seams, taskbar parity, or caption glows.

## Hard invariants

1. **No-fork boundary:** Style through `CosmicTheme/v2`, `home.activation`, GTK/Qt/Firefox CSS, externalized `assets/shaders/*.frag`, the native sound theme, and narrow zero-fuzz overlays in `patches/`. Never fork COSMIC, `libcosmic`, `cosmic-files`, or browsers.
2. **Inherit from COSMIC & follow live accent:** Never hardcode DPI/scale, context-menu colors, or fixed blue glass RGB; derive glass from the live COSMIC theme accent.
3. **Assets:** Prefer vector/shader/CSS. Never commit an AI-upscaled or regenerated bitmap without explicit owner side-by-side (Original vs. New) sign-off.
4. **Host-agnostic Nix & clean privacy boundary:** Never hardcode hostnames, display names, GPU PCI IDs, private IPs, internal paths, or coordination IDs in `nix/`, docs, commits, or PR bodies.
5. **Blockers are valid:** `"Blocked: <reason>, tried <x>"` is a finished report.

## Build, CI, Cachix & Branch Model

- **Hosts:** Compile and run builds/tests/captures **only on `nix-pc`** (never run `cargo` or `nix build` on an edit-only host). Run all captures in an isolated nested Wayland session; never touch the live desktop, reboot `nix-pc`, or kill `display-manager.service`.
- **CI (`.github/workflows/ci.yml`):** Static gates only — `scripts/proofread.sh`, shell/Python/JS/JSON syntax, unified patch hunk + `Cargo.toml`/`Cargo.lock` cleanliness, and `nix flake check --no-build`. CI never compiles Rust or Nix packages.
- **Cachix:** Public cache `cosmic-aerospace` (`nixConfig` in `flake.nix`). Push outputs from `nix-pc` after builds with `scripts/push-cache.sh`.
- **Git & releases:** Branch from `origin/dev`; stage files by name (never `git add .`, `git add -A`, or `git commit -a`); commit as `aean <3682177+aean0x@users.noreply.github.com>`. Open one cohesive PR into `dev` (up to date with `dev` before merge). Only the owner fast-forwards `main` from `dev` (`git push origin <dev-sha>:main`); `v*` release tags are cut from `main` only.

## Verify

| Change kind | Required proof |
| --- | --- |
| Docs / skills / entry files | `bash scripts/proofread.sh` -> `proofread: ok` |
| Nix modules, theme tokens, GTK/Qt CSS | `proofread.sh` + `nix flake check --no-build` (any host) + `nix build` / `./scripts/stage1-validate.sh` on `nix-pc` + nested screenshot when visible |
| Rust applets (`crates/`) | `cargo test --workspace` + `nix build .#aero-applets` on `nix-pc` + nested screenshot |
| Patches (`patches/`) or shaders (`assets/shaders/`) | Strict replay (`patches/AGENTS.md`) + `proofread.sh` + `nix flake check --no-build` + `nix build` on `nix-pc` + nested before/after screenshot for visual changes |

## Documentation rules

- No `docs/` or `plans/` directories, and no committed RFCs, decision logs, design memos, changelogs, or runbooks.
- Allowed `.md` files and line caps (`scripts/proofread.sh`): `README.md`, `AGENTS.md`, `*/AGENTS.md`, `upstream.md` (`<= 130`); `reference/{BENCHMARKS,PERFORMANCE_GUIDE,FLUENT_AERO_DESIGN,patch-surface}.md` (`<= 200`); `.{agents,omp}/skills/*/SKILL.md` (`<= 330`).
- Write only what the code cannot say: a prohibition, a measured number, a primary-source constant, or an operational order. One home per fact.
