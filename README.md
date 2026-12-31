<div align="center">
# COSMIC Aerospace

**Fluent with Aero Glass elements — for the COSMIC desktop on NixOS**

Aero where the shell owns the surface, Fluent where modern toolkits already do. Windows 7 glass, frames, Superbar, and Start menu, evolved for [System76 COSMIC](https://system76.com/cosmic).

<a href="https://www.youtube.com/watch?v=LSyov36LXhE"><img src="assets/screenshots/launch-demo.webp" alt="COSMIC Aerospace launch demo showing Start menu live search, Brave in unified Aero glass, and the glass Superbar" width="100%"></a>

<sub>**[▶ Watch the launch demo](https://www.youtube.com/watch?v=LSyov36LXhE)**</sub>
</div>

## Visual tour
### Unified glass frames
Firefox and OpenXplorer sit in the same Aero glass as server-side frames: live compositor blur, specular sheen, reflection, accent-color tint, and caption buttons with one hover glow. OpenXplorer gets that parity from the shared GTK theme, without a fork.
### Start menu
<table>
  <tr>
    <td align="center"><img src="assets/screenshots/start-menu.png" alt="Start menu All Applications with sidebar places and the power rail" width="280"></td>
    <td align="center"><img src="assets/screenshots/start-menu-apps.png" alt="Start menu browsing the Games category" width="480"></td>
  </tr>
  <tr>
    <td align="center"><sub>All Applications, places, and the power rail</sub></td>
    <td align="center"><sub>Category browsing inside the glass menu</sub></td>
  </tr>
</table>

Live search across apps, files, and settings, All Applications, sidebar places, a power menu, and a Start orb that flares on hover.
### Alt-Tab live Aero Peek
![Alt-Tab keeping the selected window live while the others become glass outlines](assets/screenshots/alttab-live-preview.png)

Opening Alt-Tab keeps the keyboard-selected window live and turns every other window into a glass outline. Hovering another tile overrides that selection; leaving the tile returns to it.
### Workspaces overview
![Workspaces overview with glass panes beside Firefox and OpenXplorer](assets/screenshots/workspaces-overview.png)

Glass workspace panes and pin buttons, with inline click-to-rename. The collapsed workspaces applet shows a hover preview and marks the active pane.
### Glass taskbar
![Aero glass taskbar with the Start orb, labeled task buttons, and tray](assets/screenshots/taskbar.png)

Labeled glass buttons, cursor-tracking glow, thumbnail previews, jump lists, drag reordering, and close animations that keep the icon from squishing.

## What's included
- **Compositor glass:** blur, specular sheen, reflection, live accent-color tinting, and corner glow in `cosmic-comp`.
- **Unified frames:** SSD, GTK 3, GTK 4, Firefox, and Brave share Aero glass frames and caption hover glow, including OpenXplorer.
- **Start menu:** live search, All Applications, power menu, and Start orb flare.
- **Glass taskbar:** cursor-tracking glow, thumbnails, jump lists, drag reordering, smooth close animations.
- **Alt-Tab live Aero Peek:** keyboard selection previews automatically; hover overrides it.
- **Aero Peek:** Show Desktop turns open windows into glass outlines.
- **Workspaces:** collapsed hover preview, active-pane indicator, overview glass pins, inline click-to-rename.
- **Aero Clock and Clipboard** tray applets.
- **Sound:** middle-click the sound applet to mute. Native freedesktop/COSMIC sound theme.
- **Icons and cursors:** Windows 7 icon theme and Win7OS cursors.

Design standard: [`reference/FLUENT_AERO_DESIGN.md`](reference/FLUENT_AERO_DESIGN.md).

## Quick start
NixOS configuration:

```nix
{
  inputs.aerospace.url = "github:aean0x/cosmic-aerospace";
  outputs = { nixpkgs, aerospace, ... }: {
    nixosConfigurations.my-host = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        { nixpkgs.overlays = [ aerospace.overlays.default ]; }
        aerospace.nixosModules.default
        { programs.aerospace = { enable = true; panel.height = 40; greeter.enable = true; }; }
      ];
    };
  };
}
```

Home Manager (per-user theme, GTK/Qt, Firefox, and sound setup):

```nix
{ imports = [ aerospace.homeManagerModules.default ]; programs.aerospace.enable = true; }
```

The overlay supplies the patched COSMIC components and Aerospace assets; module options live under `programs.aerospace`.

## Install
NixOS uses the flake above. The flake advertises the public Cachix cache `cosmic-aerospace` with trusted key `cosmic-aerospace.cachix.org-1:bEOORXpTEiM8F99TLXvnGBNH8uO0cPzewX/ESB0JYBU=` (set `nix.settings.trusted-public-keys` if your Nix ignores `nixConfig`). Push after a build with `scripts/push-cache.sh`. Overriding the `nixpkgs` input with `follows` causes cache misses.

Distro packages (`.deb`, `.rpm`, pacman) are published on tagged releases from `main` and signed with the release key (`packaging/release-signing-key.asc`, fingerprint `C00F0FC7E60D89B5356FE75FB33625267F54CC8D`; verify with `gpg --import packaging/release-signing-key.asc && gpg --verify <pkg>.asc <pkg>`). Local packaging: `scripts/distro-install/build.sh all` and `packaging/check-release.sh`.
### Distro packages
Packages are on the [v0.1.0 release](https://github.com/aean0x/cosmic-aerospace/releases/tag/v0.1.0). They add a separate **COSMIC Aerospace** session and leave stock COSMIC in place; log out and pick **COSMIC Aerospace** on the login screen.

Pop!_OS 26.04, tested in a VM (no extra dependencies or flags needed):

```bash
curl -LO https://github.com/aean0x/cosmic-aerospace/releases/download/v0.1.0/cosmic-aerospace_0.1.0_1_amd64.deb
sudo apt-get install ./cosmic-aerospace_0.1.0_1_amd64.deb
```

Fedora 45, openSUSE Tumbleweed, and Arch Linux (not on the AUR), with commands that mirror the Pop!_OS steps and are not individually validated:

```bash
sudo dnf install ./cosmic-aerospace-0.1.0-1.fedora.x86_64.rpm
sudo zypper install ./cosmic-aerospace-0.1.0-1.opensuse.x86_64.rpm
sudo pacman -U ./cosmic-aerospace-0.1.0-1-x86_64.pkg.tar.zst
```

## Distro support
| Distro | Version | Format | Status |
|---|---|---|---|
| Pop!_OS | 26.04 LTS (COSMIC 1.12) | `.deb` | Tested in VM (x86_64) |
| Arch Linux | rolling (COSMIC 1.12) | pacman | Tested in VM (x86_64) |
| Fedora Linux | 45 (COSMIC 1.12) | `.rpm` | Tested in VM (x86_64) |
| openSUSE Tumbleweed | rolling OSS (COSMIC 1.7) | `.rpm` | Tested in VM (x86_64); headless stock session has EGL warnings |
| Ubuntu | 26.04 LTS | — | Unsupported: no official COSMIC packages |
| Debian | stable/testing | — | Unsupported: no official COSMIC packages |
| NixOS | flake | Nix | Supported via flake |
| Arch-family orb distros | rolling | pacman | Untested inference: cachyos, endeavouros, garuda, manjaro |
| Ubuntu/Debian orb distros | stable | `.deb` | Untested inference: elementary, kali, linuxmint, mx, zorin |
| RPM-family orb distros | rolling | `.rpm` | Untested inference: almalinux, bazzite, nobara, rocky |
| Other orb distros | — | native | Untested inference: alpine, gentoo, slackware, solus, void |
| Generic Linux | — | — | `cosmic` fallback orb |

All VM proof is x86_64 only; aarch64 is not validated. Release inputs: `packaging/build-binaries.sh`; orb mapping: `packaging/orb-support.toml`.

## Credits & license
- **Project:** COSMIC Aerospace, maintained by [aean0x](https://github.com/aean0x).
- **Windows 7 icon pack:** [Windows 7 SVG with extras](https://gitlab.com/blackcrack/windows-7-svg-with-extras) by blackcrack.
- **Aero glass sources:** [AeroThemePlasma](https://gitgud.io/aeroshell/atp/aerothemeplasma).
- **Desktop:** [COSMIC](https://system76.com/cosmic) by System76.
- Glass textures, sounds, cursors, fonts, and further provenance: [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt).

Contributors and coding agents: start with [`AGENTS.md`](AGENTS.md); upstream patch ledger: [`upstream.md`](upstream.md).
