---
name: aero-pr-loop
description: Branch, verify across the belpointe-lenovo / nix-pc host split, and open one ready PR into main for aerospace.
---

# Aero PR Loop

Follow this workflow for every change in `aerospace`.

## Steps

1. **Branch from `origin/main`:**
   - Fetch `origin/main` and create a clean feature/fix/docs branch (or isolated worktree).
   - Never commit directly to `main`.
2. **Scout & design check:**
   - Check `AGENTS.md` (**Shared modules**), the relevant nested `AGENTS.md` (`crates/`, `patches/`, or `nix/`), and `.agents/skills/aero-design-reference/SKILL.md` for visual changes.
3. **Edit on `belpointe-lenovo` (or appropriate edit host):**
   - **Never** run `cargo` or `nix build` on `belpointe-lenovo`.
   - Run `bash scripts/proofread.sh` and confirm it ends with `proofread: ok`.
4. **Compile & verify on `nix-pc` only (when code, patches, or Nix modules changed):**
   - Run `cargo test` / `nix build` / `./scripts/stage1-validate.sh` on `nix-pc`.
   - For visual/shader/UI changes, capture an isolated nested-session screenshot via `scripts/stage2-visual-loop/`.
   - **Never** reboot `nix-pc`, kill `display-manager.service`, or touch live desktop windows.
5. **Stage & commit cleanly:**
   - Stage files explicitly by name (never `git add .`, `git add -A`, or `git commit -a`).
   - Attribute commits to `Achaean Engineering LLC (achaean.dev)` or `Ian Benson on behalf of Achaean Engineering LLC`.
6. **Open one ready PR into `main`:**
   - Include: summary, shared modules reused, Aero reference docs checked, and verification evidence (proofread verdict, build/test output, nested screenshots or side-by-side bitmap comparison).
