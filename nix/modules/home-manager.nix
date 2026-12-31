{ self }:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.aerospace;
  common = import ../lib/common.nix;
  dirs = common.mkAssetDirs pkgs;
  inherit (dirs) assetsDir atpSoundsDir adwGtk3ThemesDir;
  writer = import ../lib/cosmic-config-writer.nix { inherit lib pkgs cfg assetsDir atpSoundsDir adwGtk3ThemesDir; };
  userUnits = common.mkUserSystemd { inherit lib pkgs cfg writer; isNixos = false; };
in
{
  options.programs.aerospace = common.mkOptions { inherit lib cfg; isNixos = false; };

  config = lib.mkIf cfg.enable {
    fonts.fontconfig.enable = lib.mkIf cfg.fonts.enable (lib.mkDefault false);
    home.activation.aerospaceConfig = lib.hm.dag.entryAfter [ "writeBoundary" ] ''run "${writer.writeCosmicConfigScript}"'';
    home.activation.aerospaceDefaultFileManager = lib.hm.dag.entryAfter [ "writeBoundary" ] ''run "${writer.writeDefaultFileManagerScript}"'';
    home.activation.aerospaceOpenxplorerSettings = lib.hm.dag.entryAfter [ "writeBoundary" ] ''run "${writer.writeOpenxplorerSettingsScript}"'';
    home.activation.aerospaceFlatpakTheme = lib.hm.dag.entryAfter [ "writeBoundary" "aerospaceConfig" ] ''run "${writer.writeFlatpakThemeScript}"'';
    dconf.settings = lib.mkIf cfg.clients.gtk.enable {
      "org/gnome/desktop/wm/preferences".button-layout = lib.mkDefault ":minimize,maximize,close";
      "org/gnome/desktop/interface" = {
        icon-theme = lib.mkDefault common.themeNames.icon;
        cursor-theme = lib.mkDefault common.themeNames.cursor;
        color-scheme = lib.mkDefault "prefer-light";
      };
    };
    home.sessionVariables = lib.mkMerge (common.mkCommonSessionVars { inherit lib cfg assetsDir; });

    systemd.user = userUnits;
  };
}
