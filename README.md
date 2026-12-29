<div align="center">

# COSMIC Aerospace

**Fluent with Aero Glass elements — for the COSMIC desktop on NixOS**

Aero where the shell owns the surface, Fluent where modern toolkits already do. Windows 7 glass, frames, Superbar, and Start menu, evolved for [System76 COSMIC](https://system76.com/cosmic).

![COSMIC Aerospace desktop with translucent Firefox and OpenXplorer in unified Aero glass frames](assets/screenshots/hero-desktop.png)

</div>

<table>
  <tr>
    <td width="58%" valign="middle">
      <a href="https://www.youtube.com/watch?v=LSyov36LXhE"><img src="assets/screenshots/launch-demo.webp" alt="Watch the COSMIC Aerospace launch demo on YouTube"></a>
    </td>
    <td valign="middle">
      <p><strong><a href="https://www.youtube.com/watch?v=LSyov36LXhE">Watch the launch demo</a></strong></p>
      <ul>
        <li><strong>Start menu:</strong> live search across apps, files, and settings</li>
        <li><strong>Unified glass frames:</strong> Brave and OpenXplorer in shared Aero glass</li>
        <li><strong>Alt-Tab live Aero Peek:</strong> live window preview with glass outlines</li>
        <li><strong>Live accent-color tinting:</strong> compositor glass updates in real time</li>
        <li><strong>Glass taskbar:</strong> labeled buttons, thumbnail previews, and close animations</li>
      </ul>
    </td>
  </tr>
</table>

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
        { programs.aerospace = { enable = true; scaleFactor = 1.0; panel.height = 40; greeter.enable = true; }; }
      ];
    };
  };
}
```

Home Manager (per-user theme, GTK/Qt, Firefox, and sound setup):

```nix
{
  imports = [ aerospace.homeManagerModules.default ];
  programs.aerospace.enable = true;
}
```

The overlay supplies the patched COSMIC components and Aerospace assets; module options live under `programs.aerospace`.

## Credits & license

- **Project:** COSMIC Aerospace, maintained by [aean0x](https://github.com/aean0x).
- **Windows 7 icon pack:** [Windows 7 SVG with extras](https://gitlab.com/blackcrack/windows-7-svg-with-extras) by blackcrack.
- **Aero glass sources:** [AeroThemePlasma](https://gitgud.io/aeroshell/atp/aerothemeplasma).
- **Desktop:** [COSMIC](https://system76.com/cosmic) by System76.
- Glass textures, sounds, cursors, fonts, and further provenance: [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt).

Contributors and coding agents: start with [`AGENTS.md`](AGENTS.md).
