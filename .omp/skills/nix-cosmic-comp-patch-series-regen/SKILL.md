---
name: nix-cosmic-comp-patch-series-regen
description: "Edit one or more patches in a sequential cosmic-comp patch series and regenerate only affected patches with clean git apply verification."
---

# Upstream patch series regeneration

Use when editing `patches/<repo>/000N-*.patch` (especially `patches/cosmic-comp/`) without breaking later patches or introducing fuzz. See `patches/AGENTS.md` for series architecture and metadata parity rules.

## Procedure

1. Clone the pinned upstream `epoch-*` tag from `packaging/patches.toml` (or copy the Nix `-source` store path) to `/tmp`, `chmod -R u+w`, `git init`, and commit the clean base.
2. Apply each existing patch in numeric order, committing one commit per patch (`p1`, `p2`, ...). Stop if any patch fails to apply cleanly.
3. To edit patch `N`, reset or branch at `pN`, apply your Rust edits (keeping Aero logic in isolated new modules such as `aero_*.rs`, `space/aero_tray.rs`, or `src/aero.rs`), `git add -N` any new file, `git commit --amend`, and cherry-pick `p(N+1)..pLast`.
4. Regenerate each changed patch with plain `git diff <from> <to>`. Never splice unified diff hunks by hand or touch `Cargo.toml`/`Cargo.lock`.
5. Verify on a fresh copy of the clean base:
   ```bash
   git apply --check --whitespace=error patches/<repo>/00*.patch
   patch -p1 --fuzz=0 --batch --forward < patches/<repo>/<file>.patch
   ```
6. Keep pure `000*-upstream-*` patches free of Aero-only symbols (`aero_`, `SsdMargins`, `SSD_HEIGHT_MAXIMIZED`, etc.), and keep `packaging/patches.toml`, `upstream.md`, and `reference/patch-surface.md` in 1:1 sync.
7. Stage new patch/shader files (`git add`), run `bash scripts/proofread.sh` and `nix flake check --no-build`, then build on `nix-pc` (`nix build .#aero-glass-assets .#cosmic-comp .#cosmic-panel .#cosmic-workspaces-epoch`).

## Shaders & gotchas

- All 5 Aero GLSL fragment shaders live in `assets/shaders/*.frag` (installed to `share/aerospace/shaders/` by `nix/pkgs/aero-glass-assets.nix`), never inline inside `patches/`.
- `scripts/stage1-validate.sh` Gate 1 validates `assets/shaders/aero_*.frag` with `glslangValidator` and checks all uniform bindings against patched `cosmic-comp` Rust sources. Still run an isolated nested-session capture on `nix-pc` after visual/shader edits.
- `cargo test` in the repo root does not compile patched upstream COSMIC components; `nix build` on `nix-pc` does.
