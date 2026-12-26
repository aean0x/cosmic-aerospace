{ self }:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.aerospace;
  common = import ../lib/common.nix;
  assetsDir = "${pkgs.aero-glass-assets}/share/aerospace";
  writer = import ../lib/cosmic-config-writer.nix {
    inherit lib pkgs cfg assetsDir;
    atpSoundsDir = "${pkgs.atp-assets}/share/sounds";
  };
  aeroGlassRon = "(\n" + lib.concatMapStrings (f: "    ${f.k}: ${f.v},\n") (common.aeroGlassFields lib cfg assetsDir) + ")\n";
  seedScript = pkgs.writeShellScript "aerospace-seed-config" ''
    set -euo pipefail
    "${writer.migrateLegacyConfigScript}"
    XDG="''${XDG_CONFIG_HOME:-$HOME/.config}"; OLD_NS="aerotheme""cosmic"
    if [ -f "$XDG/aerospace-seeded-v25" ] || [ -f "$XDG/$OLD_NS-seeded-v25" ]; then exit 0; fi
    "${writer.writeCosmicConfigScript}"
    touch "$XDG/aerospace-seeded-v25"
  '';
  greeterActive = cfg.greeter.enable && config.services.displayManager.cosmic-greeter.enable;
in
{
  options.programs.aerospace = common.mkOptions { inherit lib cfg; isNixos = true; };

  config = lib.mkIf cfg.enable {
    assertions = [
      { assertion = lib.versionAtLeast pkgs.cosmic-comp.version "1.12.0"; message = "programs.aerospace requires nixpkgs with cosmic-comp >= 1.12.0 (epoch-1.12.0); got ${pkgs.cosmic-comp.version}."; }
      { assertion = pkgs ? aero-applets && pkgs ? aero-glass-assets && pkgs ? atp-assets; message = "programs.aerospace requires nixpkgs.overlays = [ aerospace.overlays.default ]."; }
    ];

    services.desktopManager.cosmic.enable = true;
    environment.pathsToLink = [ "/share/aerospace" "/share/sounds" "/share/themes" ];
    environment.systemPackages = with pkgs; [ aero-applets aero-glass-assets atp-assets ]
      ++ lib.optionals cfg.clients.gtk.enable [ adw-gtk3 ]
      ++ lib.optionals cfg.clients.qt.enable [ kdePackages.qt6ct libsForQt5.qt5ct ]
      ++ lib.optionals cfg.sounds.enable [ libcanberra-gtk3 pipewire ];

    fonts.packages = lib.optionals cfg.fonts.enable (with pkgs; [ atp-assets cascadia-code carlito liberation_ttf noto-fonts noto-fonts-color-emoji ]);
    fonts.fontconfig = lib.mkIf cfg.fonts.enable {
      enable = lib.mkDefault true;
      antialias = lib.mkDefault true;
      hinting = { enable = lib.mkDefault true; autohint = lib.mkDefault false; style = lib.mkDefault "slight"; };
      subpixel = { rgba = lib.mkDefault cfg.fonts.subpixelOrder; lcdfilter = lib.mkDefault "default"; };
      defaultFonts = {
        sansSerif = lib.mkDefault [ "Segoe UI" "Noto Sans" ];
        serif = lib.mkDefault [ "Liberation Serif" "DejaVu Serif" ];
        monospace = lib.mkDefault [ "Cascadia Mono" "Liberation Mono" "DejaVu Sans Mono" ];
      };
      localConf = lib.mkDefault ''
        <?xml version="1.0"?>
        <!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
        <fontconfig>
          <alias><family>Consolas</family><prefer><family>Cascadia Mono</family><family>Liberation Mono</family></prefer></alias>
          <alias><family>Calibri</family><prefer><family>Carlito</family><family>Segoe UI</family></prefer></alias>
          <alias><family>Selawik</family><prefer><family>Segoe UI</family></prefer></alias>
          <alias><family>Segoe UI</family><default><family>sans-serif</family></default></alias>
        </fontconfig>
      '';
    };

    xdg.icons.fallbackCursorThemes = lib.mkDefault [ "Win7OS-cursors" "Cosmic" ];
    qt = lib.mkIf cfg.clients.qt.enable { enable = lib.mkDefault true; };

    environment.sessionVariables = lib.mkMerge ([
      { XCURSOR_THEME = lib.mkDefault "Win7OS-cursors"; XCURSOR_SIZE = lib.mkDefault (toString cfg.cursorSize); AERO_GLASS_ASSETS_DIR = assetsDir; }
      (lib.mkIf cfg.clients.firefox.enable { MOZ_ENABLE_WAYLAND = lib.mkDefault "1"; MOZ_GTK_TITLEBAR_DECORATION = lib.mkDefault "client"; })
      (lib.mkIf cfg.clients.chromium.enable { NIXOS_OZONE_WL = lib.mkDefault "1"; })
    ] ++ common.mkCommonSessionVars { inherit lib cfg; });

    environment.etc = lib.mkMerge [
      { "xdg/aerospace/aero-glass.ron".text = aeroGlassRon; }
      (lib.mkIf cfg.clients.gtk.enable {
        "xdg/gtk-3.0/settings.ini".text = common.mkGtkSettingsIni { inherit lib cfg; decorationLayout = ":minimize,maximize,close"; };
        "xdg/gtk-4.0/settings.ini".text = common.mkGtkSettingsIni { inherit lib cfg; decorationLayout = ""; };
      })
      (lib.mkIf cfg.clients.firefox.enable {
        "firefox/policies/policies.json".text = builtins.toJSON {
          policies.Preferences = lib.mapAttrs (_: Value: { inherit Value; Status = "default"; }) {
            "widget.gtk.csd.enabled" = true;
            "browser.tabs.inTitlebar" = 1;
            "toolkit.legacyUserProfileCustomizations.stylesheets" = true;
          };
        };
      })
    ];

    services.displayManager = lib.mkIf cfg.greeter.enable { defaultSession = lib.mkDefault "cosmic"; cosmic-greeter.enable = lib.mkDefault true; };
    systemd.services.greetd = lib.mkIf greeterActive {
      environment = { XCURSOR_THEME = lib.mkDefault "Win7OS-cursors"; XCURSOR_SIZE = lib.mkDefault (toString cfg.cursorSize); };
    };
    systemd.services.aerospace-seed-greeter = lib.mkIf greeterActive {
      description = "Seed COSMIC Aerospace COSMIC v2 theme defaults for cosmic-greeter";
      wantedBy = [ "greetd.service" ]; before = [ "greetd.service" ];
      serviceConfig = { Type = "oneshot"; User = "cosmic-greeter"; Group = "cosmic-greeter"; ExecStart = writer.writeGreeterConfigScript; };
    };
    systemd.user.paths.aero-accent-sync = lib.mkIf (cfg.clients.qt.enable || cfg.clients.gtk.enable) {
      description = "Watch the COSMIC accent and light/dark mode for Aero Qt/GTK re-sync";
      wantedBy = [ "cosmic-session.target" ];
      pathConfig = {
        PathChanged = [
          "%h/.config/cosmic/com.system76.CosmicTheme.Light/v2/accent"
          "%h/.config/cosmic/com.system76.CosmicTheme.Dark/v2/accent"
          "%h/.config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark"
        ];
      };
    };
    systemd.user.services = {
      aerospace-seed-config = {
        description = "Seed initial COSMIC Aerospace COSMIC v2 RON and Qt configs on first login";
        wantedBy = [ "cosmic-session.target" ]; before = [ "cosmic-comp.service" ];
        serviceConfig = { Type = "oneshot"; ExecStart = seedScript; };
      };
      aero-qt-icon-theme = lib.mkIf cfg.clients.qt.enable {
        description = "Restore Windows 7 Aero icon_theme in qt{5,6}ct.conf after cosmic-settings-daemon login export";
        wantedBy = [ "cosmic-session.target" ]; after = [ "cosmic-session.target" ];
        serviceConfig = { Type = "oneshot"; ExecStart = writer.qtIconRestoreScript; };
      };
      aero-accent-sync = lib.mkIf (cfg.clients.qt.enable || cfg.clients.gtk.enable) {
        description = "Re-render the accent-derived Qt palette/QSS and re-apply the GTK Aero CSS when the COSMIC accent or light/dark mode changes";
        serviceConfig = { Type = "oneshot"; ExecStart = writer.qtIconRestoreScript; };
      };
      aero-session-sounds = lib.mkIf cfg.sounds.enable {
        description = "Play Windows 7 desktop-login and desktop-logout sounds for COSMIC session lifecycle";
        wantedBy = [ "cosmic-session.target" ]; after = [ "pipewire-pulse.service" ];
        serviceConfig = { Type = "oneshot"; RemainAfterExit = true; ExecStart = "${writer.playSessionSoundScript} desktop-login"; ExecStop = "${writer.playSessionSoundScript} desktop-logout"; };
      };
    };
  };
}
