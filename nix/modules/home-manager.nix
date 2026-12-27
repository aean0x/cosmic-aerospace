{ self }:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.aerospace;
  common = import ../lib/common.nix;
  assetsDir = if pkgs ? aero-glass-assets then "${pkgs.aero-glass-assets}/share/aerospace" else "/run/current-system/sw/share/aerospace";
  atpSoundsDir = if pkgs ? atp-assets then "${pkgs.atp-assets}/share/sounds" else "/run/current-system/sw/share/sounds";
  adwGtk3ThemesDir = if pkgs ? adw-gtk3 then "${pkgs.adw-gtk3}/share/themes" else "/run/current-system/sw/share/themes";
  writer = import ../lib/cosmic-config-writer.nix { inherit lib pkgs cfg assetsDir atpSoundsDir adwGtk3ThemesDir; };
  userUnits = common.mkUserSystemd { inherit lib pkgs cfg writer; isNixos = false; };
in
{
  options.programs.aerospace = common.mkOptions { inherit lib cfg; isNixos = false; };

  config = lib.mkIf cfg.enable {
    fonts.fontconfig.enable = lib.mkIf cfg.fonts.enable (lib.mkDefault false);
    home.activation.aerospaceConfig = lib.hm.dag.entryAfter [ "writeBoundary" ] ''run "${writer.writeCosmicConfigScript}"'';
    home.activation.aerospaceFlatpakTheme = lib.hm.dag.entryAfter [ "writeBoundary" "aerospaceConfig" ] ''run "${writer.writeFlatpakThemeScript}"'';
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
