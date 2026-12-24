<div align="center">

# COSMIC Aerospace

**Evolved Aero glass for the COSMIC desktop on NixOS**

Windows 7 Aero glass, frames, Superbar, and Start menu, evolved for [System76 COSMIC](https://system76.com/cosmic) on a modern HiDPI canvas.

![COSMIC Aerospace desktop with the Windows 7 Harmony wallpaper and Aero glass Superbar](assets/screenshots/hero-desktop.png)

</div>

## Visual tour

### Taskbar & Start orb

![Aero glass Superbar with the glowing Start orb on hover, pinned apps, and system tray](assets/screenshots/taskbar-orb-hover.png)

A 40 px glossy glass Superbar with grouped task buttons, pinned apps, a luminous Start orb hover glow, and a crisp Windows 7 tray.

### Start Menu v2

<table>
  <tr>
    <td align="center"><img src="assets/screenshots/start-menu.png" alt="Start Menu v2 with sidebar places and All Applications" width="420"></td>
    <td align="center"><img src="assets/screenshots/start-menu-search.png" alt="Start Menu live search filtering for Firefox" width="420"></td>
  </tr>
  <tr>
    <td align="center"><sub>Two-column Aero glass menu with sidebar places</sub></td>
    <td align="center"><sub>Live search across apps, files, and settings</sub></td>
  </tr>
</table>

Sidebar places, pinned apps, category browsing, a power rail, and instant search across apps, files, and settings. Drag the top-right corner or the sidebar divider to resize the menu.

### Start Menu Settings

<table>
  <tr>
    <td align="center"><img src="assets/screenshots/start-menu-settings.png" alt="Start Menu Settings with grouped glass cards, glossy segmented controls, and Aero toggles" width="420"></td>
    <td align="center"><img src="assets/screenshots/start-menu-settings-places.png" alt="Start Menu Settings scrolled to the Aero toggles and Sidebar Places chips" width="420"></td>
  </tr>
  <tr>
    <td align="center"><sub>Grouped glass cards and glossy segmented controls</sub></td>
    <td align="center"><sub>Aero toggle switches and Sidebar Places chips</sub></td>
  </tr>
</table>

An inline settings page inside the Start menu: grouped glass cards, glossy segmented controls, Aero toggle switches, and Sidebar Places chips.

### Aero glass windows & grouped previews

![COSMIC Settings, COSMIC Terminal, and COSMIC Files in Aero glass server-side frames](assets/screenshots/aero-glass-windows.png)

![Grouped taskbar thumbnail previews for two COSMIC Terminal windows](assets/screenshots/grouped-window-previews.png)

Server-side Aero glass frames with a single clean caption button set, blur and colorization shaders, and grouped live thumbnail previews on the Superbar.

### Firefox live Aero glass

![Firefox with a translucent Aero glass tab strip and titlebar](assets/screenshots/firefox-aero-glass.png)

Firefox picks up the same translucent Aero glass tab strip and titlebar through its bundled styling.

### Tray, clock & Aero Peek

<table>
  <tr>
    <td align="center"><img src="assets/screenshots/tray-clock-calendar.png" alt="Windows 7 clock and calendar popup above the tray" width="300"></td>
    <td align="center"><img src="assets/screenshots/aero-peek.png" alt="Aero Peek turning open windows into glass outlines" width="540"></td>
  </tr>
  <tr>
    <td align="center"><sub>Windows 7 clock &amp; calendar popup</sub></td>
    <td align="center"><sub>Show Desktop / Aero Peek glass outlines</sub></td>
  </tr>
</table>

Enlarged tray icons with Aero hover glow, the Windows 7 clock and calendar popup, and Show Desktop / Aero Peek that turns windows into glass outlines.

## What's included

- **Superbar & Start orb:** glossy glass taskbar, grouped and reorderable task buttons, live thumbnails, luminous orb hover.
- **Start Menu v2 + inline Settings:** two-column glass layout, places, search, resizable frame, and a full Taskbar & Start Menu Settings page.
- **Aero glass compositor & SSD frames:** two-pass blur, Windows 7 colorization, parallax reflection, corner shine, glass server-side decorations, and popup shadows.
- **Grouped previews & Peek:** thumbnail flyouts for grouped windows, Show Desktop, and Aero Peek outlines.
- **GTK, Qt & Firefox styling:** Win7Aero GTK3/GTK4 theme, Qt bridge, and Firefox glass chrome.
- **Icon & sound theming:** Windows 7 Aero icons, Win7OS cursors, Segoe UI, and Windows 7 system sounds.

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

The overlay supplies the patched COSMIC components and Aerospace assets; the module options live under `programs.aerospace`.

## Credits & license

- **Project:** [Achaean Engineering LLC](https://achaean.dev).
- **Windows 7 icon pack:** [Windows 7 SVG with extras](https://gitlab.com/blackcrack/windows-7-svg-with-extras) by blackcrack.
- **Desktop:** [COSMIC](https://system76.com/cosmic) by System76.
- Glass textures, sounds, cursors, fonts, and further provenance: [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt).

Contributors and coding agents: start with [`AGENTS.md`](AGENTS.md).
