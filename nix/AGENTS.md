# AGENTS.md — NixOS, Home Manager & Theme Modules (`nix/`)

Read root `AGENTS.md` and `.agents/skills/aero-design-reference/SKILL.md` before editing Nix modules or theme configs.

## Module map

| Path | Responsibility |
| --- | --- |
| `nix/modules/nixos.nix` | Host-agnostic `programs.aerospace` NixOS module (`cosmic-greeter`, system packages, compositor/panel options) |
| `nix/modules/home-manager.nix` | Per-user `home.activation` for writable COSMIC `/v2/` configs, GTK3/GTK4 `adw-gtk3` bridge, Qt5/Qt6 `qt6ct` (Fusion + Win7 palette), Firefox, and native freedesktop Win7 sound theme |
| `nix/lib/common.nix` | Shared module option tables, session env, GTK settings, `mkUserSystemd` unit generator, glass config fields, and asset sources |
| `nix/lib/cosmic-config-writer.nix` | Helper for writing COSMIC RON/v2 config files idempotently |
| `nix/lib/glass-presets.nix` | Stock Windows 7 `themecpl.dll` glass colorization presets (Sky default `#74B8FC` and all 16 presets) |
| `nix/lib/icon-aliases.nix` | Target-grouped cross-framework icon alias table for Windows 7 Aero icons |
| `nix/lib/patches.nix` | Single reader for `packaging/patches.toml` direct and vendored patch lists |
| `nix/overlays.nix` | Applies `patches/` overlays to COSMIC components and exposes `aero-applets`, `aerospace-src`, and asset packages |
| `nix/pkgs/{aero-applets,aerospace-src,aero-glass-assets,atp-assets}.nix` | Package derivations for Rust applets, the patched release source tree, and theme/glass assets |
| `nix/checks/multi-host-eval.nix` | Multi-host (`laptop` + `desktop-pc`) evaluation check ensuring modules stay host-agnostic |

## Non-negotiables for `nix/`

1. **Host-agnostic modules:** Zero hardcoded hostnames, display connector names, GPU PCI IDs, or private IPs anywhere in `nix/`. Every option must pass `nix/checks/multi-host-eval.nix`.
2. **Writable COSMIC `/v2/` configs:** Deploy `CosmicTheme/v2` via `home.activation` + `apply_theme_global` so COSMIC Settings can still read/write user preferences cleanly.
3. **Strict Chromium GTK3 CSD scoping:** Keep Chromium/Brave headerbar CSS rules scoped strictly to Chromium's `.header-bar` selector in `gtk-3.0` and excluded from `gtk-4.0`. Validate that native GTK3/GTK4 CSD apps do not get double captions or broken padding.
4. **Cross-toolkit token parity:** Keep `CosmicTheme/v2`, `assets/config/`, GTK3/4, Qt (qt6ct), and `nix/lib/glass-presets.nix` aligned with the color, surface, and guardrail sections of `.agents/skills/aero-design-reference/SKILL.md`. Note upstream COSMIC gaps as contribution candidates in the PR body.
5. **No forks:** Stay inside Nix overlays and native theme/activation hooks; never fork COSMIC, `libcosmic`, `cosmic-files`, or browsers.

## Verify

- On any host: `bash scripts/proofread.sh`
- On `nix-pc` only:
  ```bash
  nix flake check
  ./scripts/stage1-validate.sh
  ```
