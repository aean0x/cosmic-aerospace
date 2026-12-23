---
name: aero-proofread
description: Run scripts/proofread.sh and resolve documentation allowlist, no-docs, line-cap, broken-link, private-ID, symlink, or shared-module path findings.
---

# Aero Proofread

Run the repository verdict script before every commit and PR:

```bash
bash scripts/proofread.sh
```

The last line is always `proofread: ok` (exit `0`) or `proofread: fail` (exit `1`).

## What `scripts/proofread.sh` checks

- `docs-dir <path>`: Any `docs/` directory or file under `docs/`. This repo follows the no-`docs/` rule; curated design references live under `.agents/skills/aero-design-reference/`.
- `doc-path <file>`: A `.md` file outside the allowlisted set in `AGENTS.md`. Remove stray plans/memos or get owner approval before adding a new doc path to both `AGENTS.md` and `scripts/proofread.sh`.
- `doc-lines <file> <count>`: A markdown file exceeded its line cap (`CLAUDE.md` <= 40; `README.md` <= 60; `AGENTS.md`, `CONTRIBUTING.md`, `*/AGENTS.md` <= 130; `.agents/skills/*/{SKILL,SOURCE}.md` <= 330; `.agents/skills/*/rules/*.md` & `STAGE2_VISUAL_RUNBOOK.md` <= 360). Tighten prose and delete duplicated facts ("one home per fact").
- `doc-link <file> <ref>`: A markdown file references a `.md` path that does not exist. Fix the relative or repo-root path.
- `private-id <file> <line>`: A tracked markdown file contains a private coordination ID, turn ID, coordination path, or Tailscale IP. Replace with plain words.
- `shared-module <path>`: A path listed under `## Shared modules` in `AGENTS.md` does not exist on disk. Update `AGENTS.md` in the same PR that adds, moves, or retires a module.
- `skill-link <path>`: A symlink in `.claude/skills/` is missing, broken, or orphaned. Symlink every `.agents/skills/<name>` directory to `.claude/skills/<name>`.
