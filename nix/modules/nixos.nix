{ self }:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.aerospace;
  common = import ../lib/common.nix;
  dirs = common.mkAssetDirs pkgs;
  inherit (dirs) assetsDir atpSoundsDir adwGtk3ThemesDir;
  writer = import ../lib/cosmic-config-writer.nix {
    inherit lib pkgs cfg assetsDir atpSoundsDir adwGtk3ThemesDir;
  };
  aeroGlassRon = "(\n" + lib.concatMapStrings (f: "    ${f.k}: ${f.v},\n") (common.aeroGlassFields lib cfg assetsDir) + ")\n";
  identity = common.identity;
  dconfKeyfileText = ''
    [org/gnome/desktop/interface]
    icon-theme='${identity.themeNames.icon}'
    font-name='${identity.fonts.ui} ${toString identity.fonts.uiSize}'
    document-font-name='${identity.fonts.document} ${toString identity.fonts.documentSize}'
    monospace-font-name='${identity.fonts.mono} ${toString identity.fonts.monoSize}'
    cursor-theme='${identity.themeNames.cursor}'
    cursor-size=${toString cfg.cursorSize}
    gtk-theme='${identity.themeNames.gtk}'
  '';
  dconfKeyfiles = pkgs.writeTextDir "00-org.gnome.desktop.interface" dconfKeyfileText;
  dconfLocks = pkgs.writeText "aerospace-dconf-locks" ''
    /org/gnome/desktop/interface/gtk-theme
    /org/gnome/desktop/interface/cursor-size
  '';
  dconfPackage = pkgs.runCommand "aerospace-dconf" { } ''
    mkdir -p "$out/etc/dconf/db/aerospace.d/locks"
    cp ${dconfKeyfiles}/00-org.gnome.desktop.interface "$out/etc/dconf/db/aerospace.d/"
    cp ${dconfLocks} "$out/etc/dconf/db/aerospace.d/locks/aerospace"
  '';
  seedScript = pkgs.writeShellScript "aerospace-seed-config" ''
    set -euo pipefail
    "${writer.migrateLegacyConfigScript}"
    XDG="''${XDG_CONFIG_HOME:-$HOME/.config}"; OLD_NS="aerotheme""cosmic"
    if [ ! -f "$XDG/aerospace-seeded-v25" ] && [ ! -f "$XDG/$OLD_NS-seeded-v25" ]; then
      "${writer.writeCosmicConfigScript}"
      touch "$XDG/aerospace-seeded-v25"
    elif [ ! -f "$XDG/aerospace-openxplorer-v2" ]; then
      "${writer.writeDefaultFileManagerScript}"
      "${writer.writeOpenxplorerSettingsScript}"
    fi
    ${lib.optionalString cfg.clients.gtk.enable "\"${writer.syncIdentityDconfScript}\""}
  '';
  greeterActive = cfg.greeter.enable && config.services.displayManager.cosmic-greeter.enable;
  userUnits = common.mkUserSystemd { inherit lib pkgs cfg writer; isNixos = true; };
in
{
  options.programs.aerospace = common.mkOptions { inherit lib cfg; isNixos = true; };

  config = lib.mkIf cfg.enable {
    assertions = [
      { assertion = lib.versionAtLeast pkgs.cosmic-comp.version "1.12.0"; message = "programs.aerospace requires nixpkgs with cosmic-comp >= 1.12.0 (epoch-1.12.0); got ${pkgs.cosmic-comp.version}."; }
      { assertion = pkgs ? aero-applets && pkgs ? aero-glass-assets && pkgs ? atp-assets; message = "programs.aerospace requires nixpkgs.overlays = [ aerospace.overlays.default ]."; }
    ];

    services.desktopManager.cosmic.enable = true;
    # DDC/CI brightness (cosmic-settings-daemon) needs /dev/i2c-* nodes and seat access.
    hardware.i2c.enable = lib.mkDefault true;
    environment.pathsToLink = [ "/share/aerospace" "/share/sounds" "/share/themes" ];
    environment.systemPackages = with pkgs; [ aero-applets aero-glass-assets atp-assets openxplorer ]
      ++ lib.optionals cfg.clients.gtk.enable [ adw-gtk3 gsettings-desktop-schemas ]
      ++ lib.optionals cfg.clients.qt.enable [ kdePackages.qt6ct libsForQt5.qt5ct ]
      ++ lib.optionals cfg.sounds.enable [ libcanberra-gtk3 pipewire ];

    fonts.packages = lib.optionals cfg.fonts.enable (with pkgs; [ atp-assets cascadia-code carlito liberation_ttf noto-fonts noto-fonts-color-emoji ]);
    fonts.fontconfig = lib.mkIf cfg.fonts.enable {
      enable = lib.mkDefault true;
      antialias = lib.mkDefault true;
      hinting = { enable = lib.mkDefault true; autohint = lib.mkDefault false; style = lib.mkDefault "slight"; };
      subpixel = { rgba = lib.mkDefault cfg.fonts.subpixelOrder; lcdfilter = lib.mkDefault "default"; };
      defaultFonts = {
        sansSerif = lib.mkDefault [ common.fonts.ui "Noto Sans" ];
        serif = lib.mkDefault [ "Liberation Serif" "DejaVu Serif" ];
        monospace = lib.mkDefault [ common.fonts.mono "Liberation Mono" "DejaVu Sans Mono" ];
      };
      localConf = lib.mkDefault common.fontconfigConf;
    };

    xdg.icons.fallbackCursorThemes = lib.mkDefault [ common.themeNames.cursor "Cosmic" ];
    programs.dconf.packages = lib.mkIf cfg.clients.gtk.enable [ dconfPackage ];
    programs.dconf.profiles.user.databases = lib.mkIf cfg.clients.gtk.enable [
      { keyfiles = [ dconfKeyfiles ]; }
    ];
    qt = lib.mkIf cfg.clients.qt.enable { enable = lib.mkDefault true; };

    # 32-bit Wine dlopen()s libXcursor.so.1 from the steam-run FHS. extraLibraries
    # feeds multiPkgs, so Steam and steam-run get both 64-bit and 32-bit Xcursor.
    programs.steam.package = lib.mkIf config.programs.steam.enable (lib.mkDefault (pkgs.steam.override {
      extraLibraries = p: [ p.libXcursor ];
    }));

    environment.sessionVariables = lib.mkMerge ([
      { XCURSOR_THEME = lib.mkDefault common.themeNames.cursor; XCURSOR_SIZE = lib.mkDefault (toString cfg.cursorSize); AERO_GLASS_ASSETS_DIR = assetsDir; }
      (lib.mkIf cfg.clients.gtk.enable {
        GSETTINGS_SCHEMA_DIR = lib.mkDefault "${pkgs.gsettings-desktop-schemas}/share/gsettings-schemas/${pkgs.gsettings-desktop-schemas.name}/glib-2.0/schemas";
      })
      (lib.mkIf cfg.clients.firefox.enable { MOZ_ENABLE_WAYLAND = lib.mkDefault "1"; })
      (lib.mkIf cfg.clients.chromium.enable { NIXOS_OZONE_WL = lib.mkDefault "1"; })
    ] ++ common.mkCommonSessionVars { inherit lib cfg assetsDir; });

    xdg.mime.defaultApplications = lib.mkDefault (lib.genAttrs common.openxplorerMimeTypes (_: common.openxplorerDesktopId));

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
      environment = { XCURSOR_THEME = lib.mkDefault common.themeNames.cursor; XCURSOR_SIZE = lib.mkDefault (toString cfg.cursorSize); };
    };
    systemd.services.aerospace-seed-greeter = lib.mkIf greeterActive {
      description = "Seed COSMIC Aerospace COSMIC v2 theme defaults for cosmic-greeter";
      wantedBy = [ "greetd.service" ]; before = [ "greetd.service" ];
      serviceConfig = { Type = "oneshot"; User = "cosmic-greeter"; Group = "cosmic-greeter"; ExecStart = writer.writeGreeterConfigScript; };
    };
    systemd.user.paths = userUnits.paths;
    systemd.user.services = userUnits.services // {
      aerospace-seed-config = {
        description = "Seed initial COSMIC Aerospace COSMIC v2 RON and Qt configs on first login";
        wantedBy = [ "cosmic-session.target" ]; before = [ "cosmic-comp.service" ];
        serviceConfig = { Type = "oneshot"; ExecStart = seedScript; };
      };
    };
  };
}
