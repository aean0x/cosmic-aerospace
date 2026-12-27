{ self }:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.aerospace;
  common = import ../lib/common.nix;
  assetsDir = if pkgs ? aero-glass-assets then "${pkgs.aero-glass-assets}/share/aerospace" else "/run/current-system/sw/share/aerospace";
  atpSoundsDir = if pkgs ? atp-assets then "${pkgs.atp-assets}/share/sounds" else "/run/current-system/sw/share/sounds";
  win7AeroThemeDir = if pkgs ? aero-glass-assets then "${pkgs.aero-glass-assets}/share/themes/Win7Aero" else "/run/current-system/sw/share/themes/Win7Aero";
  adwGtk3ThemesDir = "${pkgs.adw-gtk3}/share/themes";
  writer = import ../lib/cosmic-config-writer.nix { inherit lib pkgs cfg assetsDir atpSoundsDir; };
  userUnits = common.mkUserSystemd { inherit lib pkgs cfg writer; isNixos = false; };
in
{
  options.programs.aerospace = common.mkOptions { inherit lib cfg; isNixos = false; };

  config = lib.mkIf cfg.enable {
    fonts.fontconfig.enable = lib.mkIf cfg.fonts.enable (lib.mkDefault false);
    home.activation.aerospaceConfig = lib.hm.dag.entryAfter [ "writeBoundary" ] ''run "${writer.writeCosmicConfigScript}"'';
    # Flatpak sandboxes cannot follow store symlinks into /nix/store; keep a real,
    # self-contained Win7Aero copy in the user theme directory and rewrite its
    # store imports to files under that directory.
    home.activation.aerospaceFlatpakTheme = lib.hm.dag.entryAfter [ "writeBoundary" ] (lib.optionalString cfg.clients.gtk.enable ''
      run mkdir -p "$HOME/.local/share/themes"
      run rm -rf "$HOME/.local/share/themes/Win7Aero"
      run mkdir -p "$HOME/.local/share/themes/Win7Aero/assets"
      run cp -r --no-preserve=mode ${win7AeroThemeDir}/. "$HOME/.local/share/themes/Win7Aero/"
      run cp -r --no-preserve=mode ${adwGtk3ThemesDir}/adw-gtk3 ${adwGtk3ThemesDir}/adw-gtk3-dark "$HOME/.local/share/themes/Win7Aero/assets/"
      run cp -r --no-preserve=mode ${assetsDir}/captions "$HOME/.local/share/themes/Win7Aero/assets/"
      run sed -i -E "s|file:///nix/store/[^/]*/share/themes/|file://$HOME/.local/share/themes/Win7Aero/assets/|g; s|file:///nix/store/[^/]*/share/aerospace/captions/|file://$HOME/.local/share/themes/Win7Aero/assets/captions/|g" "$HOME/.local/share/themes/Win7Aero"/gtk-3.0/gtk*.css "$HOME/.local/share/themes/Win7Aero"/gtk-4.0/gtk*.css
      if command -v flatpak >/dev/null 2>&1; then
        flatpak override --user --filesystem=xdg-config/gtk-3.0:ro --filesystem=xdg-config/gtk-4.0:ro --filesystem="$HOME/.local/share/themes:ro" >/dev/null 2>&1 || true
        flatpak override --user --unset-env=GTK_THEME >/dev/null 2>&1 || true
      fi
    '');
    dconf.settings = lib.mkIf cfg.clients.gtk.enable {
      "org/gnome/desktop/wm/preferences".button-layout = lib.mkDefault ":minimize,maximize,close";
      "org/gnome/desktop/interface" = {
        icon-theme = lib.mkDefault "Windows 7 Aero";
        cursor-theme = lib.mkDefault "Win7OS-cursors";
        color-scheme = lib.mkDefault "prefer-light";
      };
    };
    home.sessionVariables = lib.mkMerge ([
      { MOZ_GTK_TITLEBAR_DECORATION = lib.mkDefault "client"; AERO_GLASS_ASSETS_DIR = lib.mkDefault assetsDir; }
    ] ++ common.mkCommonSessionVars { inherit lib cfg; });

    systemd.user = userUnits;
  };
}
