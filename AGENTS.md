# COSMIC Aerospace (`aerospace`)

Standalone, host-agnostic NixOS + Home Manager flake delivering **"Alternate-Universe Windows 8 — Evolved Aero"** on System76 COSMIC Desktop: authentic Windows 7 Aero visual DNA (glass physics, specular bevels, luminous feedback, physical motion) evolved onto COSMIC's modern HiDPI canvas.

## Shared modules

Before adding a helper, color/DWM math routine, panel widget, Nix config helper, or shader constant, find its row or search the tree with rg for precedent. Reuse or extend it, and update this table in the same change when you add or retire a module (`scripts/proofread.sh` fails on any listed path that does not exist).

| When you need to... | Use |
| --- | --- |
| compute Win7 DWM colorization, glass tint, or accent conversions | `crates/aero-common/src/{dwm,color}.rs`; `nix/lib/glass-presets.nix` |
| read/write applet config, taskbar settings, pins, or panel layout | `crates/aero-common/src/{config,tasks_config,pins,panel}.rs` |
| render context menus, radial hover glow, or Aero Peek IPC | `crates/aero-common/src/{context_menu,radial_glow,peek}.rs` |
| draw shared Aero UI widgets, recessed Aero glass tiles, Wayland subscriptions, or reuse the applet prelude | `crates/aero-common/src/{lib,ui,glass_tile,workspace_preview}.rs` |
| ease or frame-pace an animation | `crates/aero-common/src/animation.rs` |
| draw the fullscreen Alt-Tab overlay glass frame, preview card layout, card colors, close button, or downscale thumbnails | `crates/aero-common/src/{preview_glass,preview_layout}.rs` |
| capture foreign-toplevel thumbnails via cosmic-screencopy | `crates/aero-common/src/screencopy.rs` |
| share process helpers across applets | `crates/aero-common/src/process.rs` |
| change the Start orb or Start menu | `crates/aero-start/src/`; `crates/aero-start/src/view/` |
| change Superbar task grouping, reorder, or thumbnails | `crates/aero-tasks/src/` |
| change the tray clock/calendar, Show Desktop sliver, Workspaces strip, or Clipboard tray applet | `crates/aero-clock/src/`; `crates/aero-show-desktop/src/`; `crates/aero-workspaces/src/`; `crates/aero-clipboard/src/` |
| change the Windows 7 Aero Alt-Tab switcher daemon and overlay | `crates/aero-alttab/src/` |
| change compositor glass, SSD frames, captions, animations, Peek, or shadows | `patches/cosmic-comp/` |
| change the Superbar background or unified tray hover framing | `patches/cosmic-panel/` |
| change COSMIC app header-bar behavior (SSD close-button hide) | `patches/cosmic-apps/` |
| share Nix option tables, session vars, GTK settings, systemd user units, glass config fields, asset sources, patch lists, or iced vendored patches | `nix/lib/common.nix`; `nix/lib/icon-aliases.nix`; `nix/lib/patches.nix`; `nix/lib/iced-patch.nix`; `nix/pkgs/aerospace-src.nix` |
| wire theme tokens, activation, GTK/Qt/sound themes, or module options | `nix/modules/{nixos,home-manager}.nix`; `nix/lib/cosmic-config-writer.nix`; `nix/overlays.nix`; `nix/pkgs/{aero-applets,aero-glass-assets,atp-assets}.nix` |
| generate/change GTK/Qt/Firefox CSS, GLSL shaders, theme RON, caption, orb, or icon assets | `assets/config/render-assets.py`; `assets/config/`; `assets/shaders/`; `assets/captions/`; `assets/orbs/`; `assets/icons/` |
| look up Aero/DWM design constants and guardrails | `.agents/skills/aero-design-reference/SKILL.md` |
| run nested visual captures and metrics | `scripts/stage1-validate.sh`; `scripts/stage2-visual-loop/` |
| verify glass borders, GTK/browser titlebar seams, taskbar parity, or caption hover glows, or whether a frame has an Aero glass border at all (mathematical pixel checks, corner-anchored) | `scripts/stage2-visual-loop/glass_seam_verify.py` (`--check seam,taskbar-parity,caption-glow,glass-border,freshness`; tests: `scripts/stage2-visual-loop/test_glass_seam_verify.py`) |
| re-film the product demo | `scripts/demo-video/` |
| test distro VM installs or rebase COSMIC Epoch | `.omp/skills/distro-vm-testing/SKILL.md`; `.omp/skills/cosmic-rebase/SKILL.md` |
| build portable release binaries/packages, run release checks, or push the Nix cache | `packaging/build-binaries.sh`; `packaging/build.py`; `packaging/check-release.sh`; `scripts/check-release-tag.sh`; `scripts/push-cache.sh`; `.github/workflows/release.yml` |

## Reuse & Lean Codebase Rules

1. Check `## Shared modules` before writing new code. Every layer (`crates/aero-common/`, `nix/lib/common.nix`, `assets/config/render-assets.py`, `scripts/stage2-visual-loop/_nested.sh` + `_img.py`) has one canonical shared library; extend it instead of copying patterns across siblings.
2. **Rule of One for substrate, Rule of Three for domain logic:** put UI/theme primitives, I/O/config watchers, Wayland subscriptions, build helpers, and test/capture harnesses in the shared library on first write. Keep feature-specific logic local until 2-3 callers prove the seam.
3. **Data over boilerplate:** 3+ entries with the same shape (options, assets, configs, CSS selectors, cases) must be a data table + one generic loop, never repeated imperative blocks.
4. **Lowest-level-first & delete on arrival:** solve visual/behavioral features once at the lowest shared layer (compositor rules, global themes, `aero-common`) rather than per-app patches, and remove dead flags, superseded paths, and unused helpers in the same commit.
5. **Mathematical visual verification:** never rely on eyeballing screenshots alone for glass borders, titlebar seams, taskbar parity, or caption glows; run `scripts/stage2-visual-loop/glass_seam_verify.py` (with fresh file mtime checks) before reporting a visual fix verified.

## Design standard (high precedence)

- **Aero where possible, Fluent where not.** Read `reference/FLUENT_AERO_DESIGN.md` before styling any glass, popup, flyout, titlebar, or app surface.
- **Universal compositor Aero frames:** `cosmic-comp` draws the Aero glass frame (blurred rim, dark outer and white inner bevels, 62% corner glow, content backdrop) for every floating Top/Overlay layer surface and depth-1 layer xdg popup. Applets submit popup content only. `aero_common::preview_glass::preview_glass_frame` is only for the fullscreen `aero-alttab` overlay. Self-glassed surfaces (the Start menu popup) are marked with an explicit `cosmic_corner_radius_v1` corner-radius request. Never render flat vertical linear-gradient glass frames.

## Performance rules (high precedence)

Read `reference/PERFORMANCE_GUIDE.md` before changing rendering, redraw, animation, popup, blur, or shadow code in any applet or patch. Short form:

1. Render animated or resized applet surfaces with `wgpu` (discrete Vulkan), not `tiny_skia` + `softbuffer`, except `aero-tasks`: its static hover radiance plus opacity fade on tiny-skia partial damage measured 1.9-4.9% CPU vs 16-22% for full-surface wgpu redraws. Keep panel dmabuf v4 default feedback so panel applets pick the right GPU.
2. Never redraw on every `CursorMoved`; coalesce pointer motion onto frame-paced ticks (`window::frames()` or a bounded 60 Hz timer when panel frame callbacks are not vblank-throttled). Run stationary fade-only ticks at 30 Hz while pointer tracking stays at 60 Hz; wake immediately on new motion. Never velocity-gate drags. Do not keep idle text inputs `always_active()`. Skip no-op presents and send partial damage.
3. Drive every transition of one property through one clock-evaluated, frame-paced animation. Queue blur rects before `request_redraw`.
4. Keep popup dirtiness separate from the Superbar, render popups before the bar, never commit an empty frame-0 popup, and keep the panel `blur_hook` forwarding changed regions.
5. In `cosmic-comp`, keep blur FBOs grow-only with active-subrect viewports, cap software-GL blur, restore the outer EGL surface and GL framebuffer/viewport/scissor/blend after offscreen blur passes, and never flash full-surface shadows before inset blur rects arrive.
6. Benchmark on GPU and `llvmpipe`, and inspect rapid frame strips. Record results in `reference/BENCHMARKS.md`.
7. Reuse `crates/aero-common` (`animation`, `preview_glass`, `preview_layout`, `screencopy`) before writing new animation, preview, glass, or thumbnail-capture code.

## Architecture map

| Path | Contents |
| --- | --- |
| `crates/` | Rust COSMIC applets: `aero-common` (shared core), `aero-start`, `aero-tasks`, `aero-alttab`, `aero-clipboard`, `aero-clock`, `aero-show-desktop`, `aero-workspaces`. Guide: `crates/AGENTS.md`. |
| `nix/` | Flake modules (`modules/`), config helpers (`lib/`), overlay (`overlays.nix`), package derivations (`pkgs/`), multi-host eval check (`checks/`). Guide: `nix/AGENTS.md`. |
| `patches/` | Narrow numbered overlays for `cosmic-comp`, `cosmic-panel`, `cosmic-workspaces`, and `cosmic-apps`, applied by `nix/overlays.nix` (`cosmic-applets` runs stock from nixpkgs). Guide: `patches/AGENTS.md`. |
| `assets/` | Theme RON, GTK/Qt/Firefox CSS, caption bitmaps, Start orbs, icons. |
| `scripts/` | `proofread.sh` (doc gates), `stage1-validate.sh` (eval/build), `stage2-visual-loop/` (nested captures), `demo-video/` (demo filming). |
| `reference/` | Windows 7 and AeroThemePlasma reference screenshots, `BENCHMARKS.md`, `PERFORMANCE_GUIDE.md`, `FLUENT_AERO_DESIGN.md`, and `patch-surface.md`. |
| `.omp/` | Project-local omp workflow skills for nested captures, perf instrumentation, popup focus, patch series, and taskbar icons. |

## Hard invariants

1. **No-fork boundaries:** Style only through `CosmicTheme/v2`, `apply_theme_global`, Home Manager `home.activation`, GTK/Qt CSS, and the native freedesktop/COSMIC sound theme, plus minimal numbered patch overlays in `patches/`. Never fork COSMIC, `libcosmic`, `cosmic-files`, or Chromium/Brave.
2. **Design precedent:** Load `.agents/skills/aero-design-reference/SKILL.md` before any visual, shader, theme, CSS, or applet edit. Keep ~80% authentic Win7 Aero grammar and ~20% modern HiDPI restraint.
3. **Inherit from COSMIC:** Never hardcode DPI/scale or override COSMIC's context-menu surface/text colors in `aero-common` or `aero-*` applets.
4. **Chromium GTK3 CSD scoping:** Keep Chromium/Brave header-bar rules scoped to `.header-bar` in GTK3 only, excluded from `gtk-4.0`, and verify native GTK CSD apps are unaffected.
5. **Assets:** Prefer vector/shader/CSS. Never commit an AI-upscaled or regenerated bitmap without explicit owner side-by-side (Original vs. New) sign-off.
6. **Hosts:** Compile and test only on `nix-pc`; never run `cargo` or `nix build` on an edit-only host. Take every screenshot in an isolated nested Wayland session. Never touch the live desktop, reboot `nix-pc`, or kill `display-manager.service`.
7. **Host-agnostic Nix:** Never hardcode hostnames, display names, GPU PCI IDs, or private IPs in `nix/` or repo docs.
8. **Git:** Branch from `origin/dev`; stage files by name (never `git add .`, `git add -A`, or `git commit -a`). Attribute every commit to `aean <3682177+aean0x@users.noreply.github.com>`. One change lands as one PR into `dev`; PRs must be up to date with `dev` before merging (auto-merge rebases them onto `dev`, and the building lane re-tests after a rebase). Only the owner promotes `dev` to `main`, fast-forward only: `git push origin <dev-sha>:main`; releases/tags are cut from `main` only. The release workflow publishes only `v*` tags that point at `main` commits. Include verification evidence (nested screenshots for visual changes).
9. **Blockers are valid:** `"Blocked: <reason>, tried <x>"` is a finished report.

## Verify

```bash
bash scripts/proofread.sh                    # doc gates; safe on any host, no compilation
nix flake check --no-build                   # nix-pc: evaluate all flake outputs and checks
./scripts/stage1-validate.sh                 # nix-pc: flake eval + Stage 1 build/bench
./scripts/stage2-visual-loop/visual-loop.sh  # nix-pc: isolated nested compositor capture + metrics
```

| Change kind | Required proof |
| --- | --- |
| Docs / skills / entry files | `proofread: ok` |
| Nix modules, theme tokens, GTK/Qt CSS | proofread + `nix flake check` / `stage1-validate.sh` on `nix-pc` + nested screenshot when visible |
| Rust applets (`crates/`) | `cargo test --workspace` and `nix build .#aero-applets` on `nix-pc` + nested screenshot |
| Patches (`patches/`) | `nix build` on `nix-pc` + nested before/after screenshot |

Demo video (`nix-pc`, isolated nested session): copy `scripts/demo-video/film_demo.py` to `/tmp/film_demo.py`, run `bash scripts/demo-video/run_film.sh`, then `node scripts/demo-video/render_gfx.mjs` and `bash scripts/demo-video/master_edit.sh`.

## Documentation rules

- No `docs/` or `plans/` directories, and no committed RFCs, decision logs, design memos, changelogs, or runbooks.
- Allowed `.md` files: `README.md`, `AGENTS.md`, `*/AGENTS.md`, `upstream.md`, `reference/BENCHMARKS.md`, `reference/PERFORMANCE_GUIDE.md`, `reference/FLUENT_AERO_DESIGN.md`, `reference/patch-surface.md`, `.agents/skills/*/SKILL.md`, and `.omp/skills/*/SKILL.md`. Anything else fails `scripts/proofread.sh`.
- Line caps: `README.md` and `upstream.md` <= 130; `AGENTS.md` and `*/AGENTS.md` <= 130; `.agents/skills/*/SKILL.md` and `.omp/skills/*/SKILL.md` <= 330.
- No private coordination IDs, internal machine paths, or private network addresses in docs, commits, or PR bodies.
- Write only what the code cannot say: a prohibition, a measured number, a primary-source constant, or an operational order. One home per fact.
