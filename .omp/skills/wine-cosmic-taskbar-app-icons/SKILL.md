---
name: wine-cosmic-taskbar-app-icons
description: "Give Wine/Bottle XWayland windows (e.g. Battle.net, WoW) app icons in the COSMIC Aerospace taskbar and titlebar by matching StartupWMClass to WM_CLASS-derived app_id and installing theme icons or desktop entries."
---

# Wine and Bottle taskbar icons

Use when a Wine, Bottles, or Proton window appears in the `aero-tasks` taskbar or aero titlebar with no icon, or when making such icon mappings persistent.

## Current resolution

- cosmic-comp sets XWayland `app_id` to the X11 `WM_CLASS` class string (`src/shell/element/surface.rs`: `surface.class()`).
- `aero-tasks` calls `aero_common::icons::find_desktop_entry(locales, app_id)` and matches either desktop id or `StartupWMClass` case-insensitively. It resolves the entry's `Icon=` through `aero_common::icons::icon_source_name`, then passes the result to `icon_handle`.
- Both `Icon=<name>` and absolute `Icon=/path/icon.png` work now: `icon_source_name` preserves `fde::IconSource::Path`, and `icon_handle` loads an absolute file path. Named icons still inherit the active `Windows 7 Aero` and hicolor themes.
- cosmic-comp's titlebar (`aero_desktop_icon`) and `aero-start` resolve icons similarly. A name that looks right in one surface can still fail if the desktop entry lookup missed or the icon file and theme lookup failed.
- COSMIC toplevel protocols carry no icon pixels. Wine's `_NET_WM_ICON` is ignored; a runner patch cannot pass the exe icon through.
- GE-Proton 11-14: WM_CLASS is the exe name when `SteamAppId` is unset, 0, or default (for example `wow.exe`, `battle.net.exe`, `battle.net launcher.exe`).
- Proton runners such as Bottles' `kron4ek-wine-proton-11.0-1` set WM_CLASS to `steam_proton` for every window; they group together and cannot get per-app icons. Setting `SteamAppId=<id>` makes the class `steam_app_<id>` on Valve and GE-Proton builds; match `StartupWMClass=steam_app_<id>`.
- Bottles shortcuts set `StartupWMClass=<program display name>` and only extract the icon into the shortcut; that does not match Wine's WM_CLASS.

## Procedure

1. Identify the real `WM_CLASS` with `xprop -id <win> WM_CLASS` using a working xprop binary (a local symlink may be a dangling store path; fall back to the store xprop and the live `DISPLAY`). Check the live process environment for `SteamAppId` if the expected class is missing. Do not guess from the exe filename when a window exists.
2. Extract a square PNG icon from the exe's PE resources (RT_GROUP_ICON 14 and RT_ICON 3). The 256x256 frame is usually embedded as a raw PNG inside the ICO; pick it directly rather than needing ImageMagick.
3. Either install the PNG into the icon theme by name, `~/.local/share/icons/hicolor/256x256/apps/<name>.png` (for example `wow.png` or `battlenet.png`; the active `Windows 7 Aero` theme inherits `hicolor`), or point `Icon=` at the absolute PNG path. Named icons remain portable across users and themes.
4. Create or edit `~/.local/share/applications/<something>.desktop`:
   ```
   [Desktop Entry]
   Type=Application
   Name=...
   Exec=...
   Icon=<name or absolute path>
   Categories=Game;
   StartupWMClass=<exact wm_class>
   ```
   Add one hidden (`NoDisplay=true`) alias entry per extra candidate class (for example `battle.net launcher.exe` alongside `battle.net.exe`).
5. Validate with `desktop-file-validate <files>` and confirm each expected app_id maps to the intended icon source and that the icon exists in a hicolor apps dir or at the configured path.

## Applying live

- `aero-tasks` reads desktop entries when a window group opens. `cosmic-panel` supervises applets with `ProcessManager` (restarts on exit), so `kill <aero-tasks pid>` respawns it and rebuilds all taskbar groups without closing apps or restarting the compositor.
- cosmic-comp caches titlebar icons per app_id (`aero_desktop_icon` static cache). The titlebar still needs a compositor restart or relogin; the taskbar does not.
- If the window's app_id is `steam_proton`, per-app entries cannot distinguish it. Use a runner that yields exe-name WM_CLASS (GE-Proton 11+ or a Proton runner with `SteamAppId` unset) instead of adding a `steam_proton` entry that hijacks all such windows.

## Making it automatic

- Persistent user config: declare desktop entries and icons in home-manager (`xdg.desktopEntries.<id>` with `icon` and `settings.StartupWMClass`, plus `xdg.dataFile."icons/hicolor/256x256/apps/<name>.png"` when using named icons). Keep machine-specific dotfile paths out of the repo.
- If an app's icon still fails, check the shared resolution path in `crates/aero-common/src/icons.rs` (`find_desktop_entry`, `icon_source_name`, `icon_handle`) before adding app-specific workarounds.
- Isolated Xvfb or nested sessions with a temp HOME start with an empty applications dir. Add the real data dir to `XDG_DATA_DIRS` before starting the panel or symlink applications and icons into the temp home. `_nested.sh` keeps the real `HOME`, so it inherits live entries. For Xvfb sessions capture the display root to verify the taskbar visually.
