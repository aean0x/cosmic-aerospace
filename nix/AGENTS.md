# AGENTS.md — NixOS, Home Manager & Theme Modules (`nix/`)

Read root `AGENTS.md` and `.agents/skills/aero-design-reference/SKILL.md` before editing Nix modules or theme configs.

## Module map

| Path | Responsibility |
| --- | --- |
| `nix/modules/nixos.nix` | Host-agnostic `programs.aerospace` NixOS module (`cosmic-greeter`, system packages, compositor/panel options) |
| `nix/modules/home-manager.nix` | Per-user `home.activation` for writable COSMIC `/v2/` configs, GTK3/GTK4 `adw-gtk3` bridge, Qt5/Qt6 `qt6ct`, Firefox, and Win7 sound theme |
| `nix/lib/common.nix` | Shared module option tables, session env, GTK settings, `mkUserSystemd` unit generator, glass config fields, and asset sources |
| `nix/lib/cosmic-config-writer.nix` | Idempotent COSMIC RON/v2 config writer |
| `nix/lib/glass-presets.nix` | Stock Windows 7 `themecpl.dll` glass colorization presets (Sky default + all 16 presets) |
| `nix/lib/icon-aliases.nix` | Cross-framework icon alias table for Windows 7 Aero icons |
| `nix/lib/patches.nix` | Single reader for `packaging/patches.toml` direct and vendored patch lists |
| `nix/lib/iced-patch.nix` | Applies vendored `iced` patches into per-crate vendor directories and resets `.cargo-checksum.json` |
| `nix/overlays.nix` | Applies `patches/` overlays to COSMIC components and exposes `aero-applets`, `aerospace-src`, and asset packages |
| `nix/pkgs/{aero-applets,aerospace-src,aero-glass-assets,atp-assets}.nix` | Package derivations: Rust applets, patched release source tree, glass assets + `assets/shaders/*.frag`, and ATP icons/sounds/cursors |
| `nix/checks/multi-host-eval.nix` | Multi-host (`laptop` + `desktop-pc`) eval check proving modules stay host-agnostic |

## Nix invariants

1. **Host-agnostic modules:** Zero hardcoded hostnames, display connectors, GPU PCI IDs, or private IPs in `nix/`. Every option must pass `nix/checks/multi-host-eval.nix`.
2. **Writable COSMIC `/v2/` configs:** Deploy `CosmicTheme/v2` via `home.activation` + `apply_theme_global` so COSMIC Settings can still read/write user preferences.
3. **Strict Chromium GTK3 CSD scoping:** Scope Chromium/Brave headerbar CSS to `.header-bar` in `gtk-3.0` only, excluded from `gtk-4.0`, without breaking native GTK3/GTK4 CSD apps.
4. **Track new files before eval:** Stage (`git add`) new files under `assets/`, `patches/`, or `nix/` before running `nix flake check --no-build`.
5. **Single default table & distro parity:** Put shared config/app default tables in `nix/lib/common.nix`, guard destructive COSMIC seeding in `writeCosmicConfigScript` behind `aerospace-seeded-v*`, guard additive non-destructive app/mimeapps seeders with their own stamp (never re-triggering destructive COSMIC seeding or running tools unconditionally on every login), and mirror every user-config or mimeapps change in `packaging/rootfs/usr/lib/aerospace/libexec/aerospace-config.sh`.

## Verify

- Any host: `bash scripts/proofread.sh` and `nix flake check --no-build`
- On `nix-pc` only: `nix flake check` and `./scripts/stage1-validate.sh`
