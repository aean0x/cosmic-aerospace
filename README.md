# COSMIC Aerospace — Evolved Aero for COSMIC Desktop

**COSMIC Aerospace** brings the "Alternate-Universe Windows 8 — Evolved Aero" look to [System76 COSMIC Desktop](https://system76.com/cosmic): Windows 7 Aero glass, frames, Superbar, and Start menu, evolved for COSMIC's modern HiDPI canvas. It ships as a standalone, host-agnostic NixOS + Home Manager flake and styles COSMIC through theme tokens, user-session activation, and a small set of narrow patch overlays — no fork of COSMIC.

## Install

```nix
{
  inputs.aerospace.url = "github:aean0x/cosmic-aerospace";

  outputs = { nixpkgs, aerospace, ... }: {
    nixosConfigurations.my-host = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        { nixpkgs.overlays = [ aerospace.overlays.default ]; }
        aerospace.nixosModules.default
        { programs.aerospace = { enable = true; scaleFactor = 1.0; panel.height = 40; greeter.enable = true; }; }
      ];
    };
  };
}
```

Add `aerospace.homeManagerModules.default` to your Home Manager configuration for per-user theme, GTK/Qt, Firefox, and sound setup.

## Features

- **Aero Glass compositor:** two-pass Gaussian blur, Windows 7 three-term colorization, screen-space parallax reflection, and airy inactive windows.
- **Windows 7 frames:** server-side glass frames and captions, Aero Snap/Peek/minimize animations, and drop shadows behind panel popups.
- **Glossy Superbar:** 40 px glass taskbar with grouped task pills, drag-to-reorder, live thumbnails, and a Show Desktop / Aero Peek sliver.
- **Start menu:** glass Start orb and menu with search, places, recent files, favorites, and a power rail.
- **Tray:** Windows 7 clock/calendar, white symbolic status icons, and glassy tray hover.
- **Cross-toolkit theming:** `CosmicTheme/v2` tokens plus GTK3/GTK4, Qt5/Qt6, and Firefox styling, Windows 7 cursors and sounds.

## Credits & attribution

- **Project:** Achaean Engineering LLC ([achaean.dev](https://achaean.dev)).
- **Windows 7 icon pack:** [Windows 7 SVG with extras](https://gitlab.com/blackcrack/windows-7-svg-with-extras) by blackcrack.
- Glass textures, sounds, cursors, fonts, and further provenance: [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt).

Contributors and coding agents: start with [`AGENTS.md`](AGENTS.md).
