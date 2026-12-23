# COSMIC Aerospace — Evolved Aero for COSMIC DE

Standalone, host-agnostic NixOS + Home Manager flake bringing **"Alternate-Universe Windows 8 — Evolved Aero"** to System76 COSMIC DE (`epoch-1.12.0`).

- **Repository:** `https://github.com/aean0x/cosmic-aerospace.git`
- **Flake input:** `github:aean0x/cosmic-aerospace`
- **Agent & contributor guides:** `AGENTS.md`, `CONTRIBUTING.md`, `.agents/skills/aero-design-reference/SKILL.md`

## Outputs

- `overlays.default` — patched `cosmic-comp` (Aero Glass blur, DWM 3-term colorization, parallax reflection, Win7 SSD frames/captions, Snap/Peek animations) and `cosmic-panel` (40 px glossy Superbar), plus `aero-applets`, `atp-assets`, and `aero-glass-assets`.
- `nixosModules.default` — host-agnostic `programs.aerospace` NixOS module.
- `homeManagerModules.default` — writable COSMIC `/v2/` activation, GTK3/GTK4 `adw-gtk3` bridge, Qt6/Qt5 `qt6ct` bridge (Fusion + Win7 palette/scrollbar QSS), Firefox, and native freedesktop Win7 sound theme.
- `devShells.default` — `rustc`, `cargo`, `clippy`, `glslang`, `xvfb-run`, `mesa`, Python 3 + Pillow, Wayland/COSMIC libs.
- `packages.<system>.*` & `checks.<system>.*` — packages and multi-host NixOS evaluation checks.

## Flake Wiring

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    aerospace.url = "github:aean0x/cosmic-aerospace";
  };
  outputs = { self, nixpkgs, aerospace, ... }: {
    nixosConfigurations.nix-pc = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        { nixpkgs.overlays = [ aerospace.overlays.default ]; }
        aerospace.nixosModules.default
        ./hosts/nix-pc/configuration.nix
        { programs.aerospace = { enable = true; scaleFactor = 1.0; panel.height = 40; greeter.enable = true; }; }
      ];
    };
  };
}
```

## Validation

```bash
bash scripts/proofread.sh                    # doc & shared-module guard (any host)
./scripts/stage1-validate.sh                 # Stage 1 eval & build (nix-pc only)
./scripts/stage2-visual-loop/visual-loop.sh  # Stage 2 nested visual loop (nix-pc only; see STAGE2_VISUAL_RUNBOOK.md)
```

## Credits & Attribution

- **AeroThemePlasma & AeroShell** ([aerothemeplasma](https://gitgud.io/aeroshell/atp/aerothemeplasma), [aerothemeplasma-sounds](https://gitgud.io/aeroshell/atp/aerothemeplasma-sounds), [aeroshell-kwin-components](https://gitgud.io/aeroshell/aeroshell-kwin-components)) by **wackyideas** / AeroShell contributors, licensed under **GNU AGPL-3.0**. Provides retained glass shader textures, `showdesktop.svg`, Windows 7 sounds, tray icon sources, and ported `HSVtoRGB` / `getMaximizedColorization` helpers in `patches/cosmic-comp/`.
- **Icons:** [Windows 7 SVG with extras](https://gitlab.com/blackcrack/windows-7-svg-with-extras) by **blackcrack** ([blackysgate.de](https://www.blackysgate.de)), licensed under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/) (weather icons adapted from [jackseller](https://www.deviantart.com/jackseller/art/Weather-Icons-611424540)). Curated in `nix/pkgs/atp-assets.nix` while delegating function/menu buttons to COSMIC/Adwaita via `Inherits=`.
- **Cursors:** [Win7OS-cursors](https://github.com/yeyushengfan258/Win7OS-cursors) by **yeyushengfan258**, licensed under **GNU GPL-3.0**; prebuilt multi-size XCursor theme (from its SVG sources) installed as `Win7OS-cursors`.
- **Fonts:** `Segoe UI` (`SegoeUI*.ttf`) sourced directly from Microsoft's MIT-licensed [MixedReality-AzureCommunicationServices-Sample](https://github.com/microsoft/MixedReality-AzureCommunicationServices-Sample) repository (Segoe UI is a trademark of Microsoft Corporation).
- Full provenance, pinned revisions, and license details: [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt).
