---
name: nix-cosmic-comp-patch-series-regen
description: "Edit one or more patches in a sequential cosmic-comp patch series and regenerate only affected patches with clean git apply verification."
---

# cosmic-comp patch series regeneration

Use when editing `patches/cosmic-comp/000N-*.patch` in this repo for a Nix-packaged cosmic-comp build without corrupting later patches.

## Procedure

1. Locate the base source used by the package (for example, the `-source` path from the cosmic-comp derivation). Copy it to a temp dir, `chmod -R u+w`, `git init`, and commit the base.
2. Apply each existing patch in order, committing one commit per patch (`p1`, `p2`, ...). Verify the whole series applies before editing. If any fails, stop.
3. To edit patch `N`, rewind the temp series to the parent commit of `N` (`git reset --hard pN`), apply the intended source edits, `git commit --amend`, then `git cherry-pick` commits `p(N+1)..pLast`. Resolve conflicts in the temp repo only.
4. Regenerate each changed patch:
   - preserve the original email header up to the `---` line,
   - replace the diffstat with `git diff --stat <from> <to>`,
   - append `git diff <from> <to>`.
   Never copy a patch file edited only by hand if hunk offsets would break later patches.
5. Verify in a fresh copy of the base source: `git apply --check` and `git apply` all patches in numeric order. Stage new patch files so Nix sees them in a dirty tree; only then copy regenerated patches into the repo.
6. Build `nix build .#cosmic-comp`. For GLSL changes, also run an isolated nested-session capture because shader compilation happens at runtime, not at cargo or Nix build time.

## Gotchas

- `cargo test` does not compile the external patched cosmic-comp; the Nix build does. GLSL shader syntax is checked at runtime by cosmic-comp.
- Patch files carry a short `From/Subject` header plus diffstat; keep headers valid and diffstats accurate.
- Use the generated `git diff` body; do not manually edit line counts in large patches.
