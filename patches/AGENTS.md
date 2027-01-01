# AGENTS.md — Upstream Patch Upkeep (`patches/`)

Read root `AGENTS.md` first. For the per-patch list and upstream PR framing see [`upstream.md`](../upstream.md); for exact line/hunk counts and fragility metrics see [`reference/patch-surface.md`](../reference/patch-surface.md).

## Standing patch-series architecture

Every upstream patch series (`cosmic-comp`, `cosmic-panel`, `cosmic-workspaces`, `cosmic-applets`, `cosmic-notifications`, `cosmic-apps`, `smithay`) follows four rules:

1. **Pure upstream fixes first (`0001..`):** Bug fixes and protocol completions sit at the front of each series with **zero Aero code or forward references** to later Aero patches. Each upstream patch must compile standalone against stock upstream and be directly submittable as a general-purpose PR.
2. **Cohesive, non-overlapping Aero feature patches after:** Group Aero features into a small number of acyclic modules (currently 4 in `cosmic-comp`: glass/blur/shaders, window/layer frames, animations/minimize, Peek; 1 in `cosmic-panel`: `0002`; 1 in `cosmic-workspaces`: `0002`). Never stack patch-on-patch rewrites of earlier Aero patches.
3. **Isolate Aero logic in new modules:** Keep upstream files to thin one-line call-site hooks. Put new structs, math, helpers, UI overlays/stacks, and unit tests in dedicated new files (`aero_config.rs`, `aero_shaders.rs`, `aero_popup_fade.rs`, `aero_layer_glass.rs`, `aero_decorations.rs`, `aero_frame.rs`, `aero_minimize.rs`, `floating/aero_anim.rs`, `grabs/aero_snap.rs`, `aero_peek.rs`, `space/aero_tray.rs`, `src/aero.rs`) so upstream rebases rarely conflict. Isolated modules hold feature logic only: shared Aero constants, bevel alphas, popup radii, palette, and accent shading come from `crates/aero-common` (patches cannot edit `Cargo.toml`, so the build copies those modules in), never local copies or literal colors. Never re-indent large upstream blocks, inline helper widgets back into upstream files, or leak namespace/policy checks into upstream call sites, and preserve per-output targeting on multi-monitor Wayland requests.
4. **Externalize GLSL shaders:** Never embed Aero GLSL via `include_str!` inside `patches/`. All Aero fragment shaders live in `assets/shaders/*.frag`, are installed into `share/aerospace/shaders/` by `nix/pkgs/aero-glass-assets.nix` (and copied into distro packages by `packaging/build.py`), and are loaded from disk at runtime by `aero_config::load_shader`. `scripts/stage1-validate.sh` Gate 1 validates every `assets/shaders/aero_*.frag` with `glslangValidator` and checks all uniform bindings against patched `cosmic-comp` Rust sources.

## Add, edit, or rebase a patch

Single source of truth: `packaging/patches.toml` (`nix/lib/patches.nix`, `nix/overlays.nix`, `nix/pkgs/aerospace-src.nix`, and `packaging/build_inside.py` all read it). Never hardcode patch lists in Nix.

1. **Replay in a clean temp checkout:** Clone the pinned upstream `epoch-*` tag from `packaging/patches.toml` (or copy the Nix `-source` store path) into `/tmp`, commit the clean base, and apply existing patches one commit per patch. See `.omp/skills/nix-cosmic-comp-patch-series-regen/SKILL.md` for sequential series regeneration.
2. **Edit and re-diff cleanly:** Always start from current `origin/dev`'s patch files (never overwrite a patch from a stale branch copy) and check `git diff origin/dev -- patches/` before pushing. Edit the Rust source at the target commit, amend, cherry-pick subsequent commits if needed, and regenerate patches with `git diff` (using `git add -N` for new isolated files). Never hand-edit hunk headers or touch `Cargo.toml`/`Cargo.lock`.
3. **Prove zero-fuzz replay on a fresh base:** Run both checks on every patch in order against a fresh upstream checkout:
   ```bash
   git apply --check --whitespace=error patches/<repo>/00*.patch
   patch -p1 --fuzz=0 --batch --forward < patches/<repo>/<file>.patch
   ```
4. **Check upstream purity:** Verify no `000*-upstream-*.patch` references any Aero-only symbol (`aero_`, `SsdMargins`, `SSD_HEIGHT_MAXIMIZED`, `HollowPixelShaderElement`, `outer_frame_extents`, etc.).
5. **Keep metadata in 1:1 parity:**
   - Update `packaging/patches.toml` so listed paths match on-disk `patches/*/*.patch` 1:1.
   - Update [`upstream.md`](../upstream.md) (one ledger row per patch and matching header/section patch counts).
   - Update [`reference/patch-surface.md`](../reference/patch-surface.md) so the before/after summary row, Total row, and per-patch rows all agree on exact line, hunk, and inline upstream counts.
   - Stage new patch/shader files (`git add`) before running `nix flake check --no-build` so Nix sees them in the flake tree.
6. **Vendored crates:** `cosmic-comp` vendored `smithay` uses `patchVendoredCrate`; `cosmic-applets`/`aero-applets` vendored `iced` patches go through `nix/lib/iced-patch.nix` (copies patched subcrates into per-crate vendor dirs and resets `.cargo-checksum.json`).

## Patch-specific invariants

- **Universal compositor popup frames:** `cosmic-comp` draws the standardized Aero frame around floating Top/Overlay layer surfaces and depth-1 layer popups; self-glassed popups (Start menu) opt out with a nonzero protocol corner radius, never a hardcoded namespace list. The compositor must not infer an Aero radius, glow, or frame from blur-rect shape or inset; clients declare radius through `cosmic_corner_radius_v1`, so third-party `ext-background-effect` clients keep their own corners.
- **No app special-casing:** Derive CSD glass/caption geometry structurally from Wayland surface state (`opaque_region`, decoration mode) and config lists, not per-app hacks.
- **Preserve DWM glass and CSD geometry invariants:** See `.agents/skills/aero-design-reference/SKILL.md` and `reference/PERFORMANCE_GUIDE.md`.

## Verify

- Any host: strict replay above + `bash scripts/proofread.sh` + `nix flake check --no-build` (+ `scripts/stage1-validate.sh` Gate 1 uniform check when shaders or uniforms change).
- On `nix-pc` only: `nix build .#aero-glass-assets .#cosmic-comp .#cosmic-panel .#cosmic-workspaces-epoch .#aerospace-src` and `./scripts/stage2-visual-loop/visual-loop.sh` for visual changes.
