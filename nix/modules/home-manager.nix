{ self }:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.aerospace;
  common = import ../lib/common.nix;
  assetsDir = if pkgs ? aero-glass-assets then "${pkgs.aero-glass-assets}/share/aerospace" else "/run/current-system/sw/share/aerospace";
  atpSoundsDir = if pkgs ? atp-assets then "${pkgs.atp-assets}/share/sounds" else "/run/current-system/sw/share/sounds";
  writer = import ../lib/cosmic-config-writer.nix { inherit lib pkgs cfg assetsDir atpSoundsDir; };
in
{
  options.programs.aerospace = common.mkOptions { inherit lib cfg; isNixos = false; };

  config = lib.mkIf cfg.enable {
    fonts.fontconfig.enable = lib.mkIf cfg.fonts.enable (lib.mkDefault false);
    home.activation.aerospaceConfig = lib.hm.dag.entryAfter [ "writeBoundary" ] ''run "${writer.writeCosmicConfigScript}"'';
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

    systemd.user.paths.aero-accent-sync = lib.mkIf (cfg.clients.qt.enable || cfg.clients.gtk.enable) {
      Unit.Description = "Watch the COSMIC accent and light/dark mode for Aero Qt/GTK re-sync";
      Path.PathChanged = [
        "%h/.config/cosmic/com.system76.CosmicTheme.Light/v2/accent"
        "%h/.config/cosmic/com.system76.CosmicTheme.Dark/v2/accent"
        "%h/.config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark"
      ];
      Install.WantedBy = [ "cosmic-session.target" ];
    };
    systemd.user.services = {
      aero-qt-icon-theme = lib.mkIf cfg.clients.qt.enable {
        Unit = { Description = "Restore Windows 7 Aero icon_theme in qt{5,6}ct.conf after cosmic-settings-daemon login export"; After = [ "cosmic-session.target" ]; };
        Service = { Type = "oneshot"; ExecStart = "${writer.qtIconRestoreScript}"; };
        Install.WantedBy = [ "cosmic-session.target" ];
      };
      aero-accent-sync = lib.mkIf (cfg.clients.qt.enable || cfg.clients.gtk.enable) {
        Unit.Description = "Re-render the accent-derived Qt palette/QSS and re-apply the GTK Aero CSS when the COSMIC accent or light/dark mode changes";
        Service = { Type = "oneshot"; ExecStart = "${writer.qtIconRestoreScript}"; };
      };
      aero-alttab = {
        Unit = { Description = "Resident Windows 7 Aero Alt-Tab switcher daemon (serves aero-alttab --next/--prev)"; PartOf = [ "cosmic-session.target" ]; After = [ "cosmic-session.target" ]; };
        Service = { ExecStart = "${pkgs.aero-applets}/bin/aero-alttab --daemon"; Restart = "on-failure"; RestartSec = 2; };
        Install.WantedBy = [ "cosmic-session.target" ];
      };
      aero-session-sounds = lib.mkIf cfg.sounds.enable {
        Unit = { Description = "Play Windows 7 desktop-login and desktop-logout sounds for COSMIC session lifecycle"; After = [ "pipewire-pulse.service" ]; };
        Service = { Type = "oneshot"; RemainAfterExit = true; ExecStart = "${writer.playSessionSoundScript} desktop-login"; ExecStop = "${writer.playSessionSoundScript} desktop-logout"; };
        Install.WantedBy = [ "cosmic-session.target" ];
      };
    };
  };
}
