{ self }:

{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.aerospace;
  glassPresets = import ../lib/glass-presets.nix;
  selectedGlassPreset = glassPresets.presets.${cfg.glass.preset};

  aeroGlassRon = ''
    (
        enabled: ${lib.boolToString cfg.glass.enabled},
        follow_cosmic_accent: ${lib.boolToString cfg.glass.followCosmicAccent},
        hue: ${toString cfg.glass.hue},
        saturation: ${toString cfg.glass.saturation},
        brightness: ${toString cfg.glass.brightness},
        intensity: ${toString cfg.glass.intensity},
        reflection_intensity: ${toString cfg.glass.reflectionIntensity},
        translate_reflection: ${lib.boolToString cfg.glass.translateReflection},
        enable_corner_glow: ${lib.boolToString cfg.glass.enableCornerGlow},
        opaque_maximized: ${lib.boolToString cfg.glass.opaqueMaximized},
        enable_transparency: true,
        basic_colorization: false,
        noise: 0.015,
        reflection_path: "${pkgs.aero-glass-assets}/share/aerospace/reflection.png",
        corner_glow_active_path: "${pkgs.aero-glass-assets}/share/aerospace/framecornereffect.png",
        corner_glow_inactive_path: "${pkgs.aero-glass-assets}/share/aerospace/framecornereffect-unfocus.png",
    )
  '';
  writer = import ../lib/cosmic-config-writer.nix {
    inherit lib pkgs cfg;
    assetsDir = "${pkgs.aero-glass-assets}/share/aerospace";
    atpSoundsDir = "${pkgs.atp-assets}/share/sounds";
  };

  seedScript = pkgs.writeShellScript "aerospace-seed-config" ''
    set -euo pipefail
    # Migrate settings saved under the legacy pre-rename namespaces first,
    # even when the seed stamp already exists.
    "${writer.migrateLegacyConfigScript}"
    STAMP="''${XDG_CONFIG_HOME:-$HOME/.config}/aerospace-seeded-v25"
    LEGACY_STAMP="''${XDG_CONFIG_HOME:-$HOME/.config}/aerothemecosmic-seeded-v25"
    if [ -f "$STAMP" ] || [ -f "$LEGACY_STAMP" ]; then
      exit 0
    fi
    "${writer.writeCosmicConfigScript}"
    touch "$STAMP"
  '';
in
{
  options.programs.aerospace = {
    enable = lib.mkEnableOption "COSMIC Aerospace (Windows 7 Aero for COSMIC DE)";

    scaleFactor = lib.mkOption {
      type = lib.types.float;
      default = 1.0;
      description = "Per-host DPI scale factor hint (e.g. 1.25 on HiDPI laptop, 1.0 on 1x desktop PC).";
    };

    cursorSize = lib.mkOption {
      type = lib.types.ints.between 16 64;
      default = 24;
      description = "Logical Wayland cursor size in px (compositor scales by output scale; do not pre-multiply by scaleFactor).";
    };

    panel = {
      smallIcons = lib.mkEnableOption "Windows 7 Small Icons taskbar mode (30px Superbar height with 20px icons)";
      height = lib.mkOption {
        type = lib.types.ints.between 30 48;
        default = if cfg.panel.smallIcons then 30 else 40;
        defaultText = lib.literalExpression "if config.programs.aerospace.panel.smallIcons then 30 else 40";
        description = "Height in logical pixels of the Windows 7 bottom Superbar (40 normal, 30 small icons).";
      };
    };

    glass = {
      enabled = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Enable Windows 7 DWM Aero Glass colorization and reflection shaders in cosmic-comp.";
      };
      followCosmicAccent = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Modulate Windows 7 Aero Glass hue/tint live from the COSMIC Appearance accent color.";
      };
      preset = lib.mkOption {
        type = lib.types.enum glassPresets.names;
        default = "sky";
        description = "Stock Windows 7 themecpl.dll glass colorization preset driving default hue, saturation, brightness, and intensity (default: \"sky\", #74B8FC).";
      };
      hue = lib.mkOption {
        type = lib.types.float;
        default = selectedGlassPreset.hue;
        defaultText = lib.literalExpression "glassPresets.presets.\${config.programs.aerospace.glass.preset}.hue";
        description = "Aero glass hue in degrees [0.0, 360.0] (210.0 = Windows 7 Sky #74B8FC).";
      };
      saturation = lib.mkOption {
        type = lib.types.float;
        default = selectedGlassPreset.saturation;
        defaultText = lib.literalExpression "glassPresets.presets.\${config.programs.aerospace.glass.preset}.saturation";
        description = "Aero glass saturation percentage [0.0, 100.0] (54.0 = Windows 7 Sky #74B8FC).";
      };
      brightness = lib.mkOption {
        type = lib.types.float;
        default = selectedGlassPreset.brightness;
        defaultText = lib.literalExpression "glassPresets.presets.\${config.programs.aerospace.glass.preset}.brightness";
        description = "Aero glass brightness percentage [0.0, 100.0] (98.8 = Windows 7 Sky #74B8FC).";
      };
      intensity = lib.mkOption {
        type = lib.types.ints.between 0 255;
        default = selectedGlassPreset.intensity;
        defaultText = lib.literalExpression "glassPresets.presets.\${config.programs.aerospace.glass.preset}.intensity";
        description = "DWM colorization intensity slider [0, 255] (107 / 0x6B = Windows 7 Sky #74B8FC).";
      };
      reflectionIntensity = lib.mkOption {
        type = lib.types.ints.between 0 100;
        default = 50;
        description = "Diagonal specular reflection opacity percentage [0, 100] (50 = stock Windows 7 GlassReflectionIntensity).";
      };
      translateReflection = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Enable horizontal screen-space parallax shift on reflection.png.";
      };
      enableCornerGlow = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Enable mirrored framecornereffect.png corner shine on glass windows.";
      };
      opaqueMaximized = lib.mkOption {
        type = lib.types.bool;
        default = false;
        description = "Use opaque darkened Windows 7 colorization on maximized windows.";
      };
    };

    greeter = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Enable native COSMIC greeter (cosmic-greeter) with unified Evolved Aero theme, font, icon, and cursor defaults.";
      };
    };

    fonts = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Install Segoe UI, Cascadia Mono, metric-compatible fallbacks, and crisp FreeType/fontconfig hinting.";
      };
      subpixelOrder = lib.mkOption {
        type = lib.types.enum [
          "rgb"
          "bgr"
          "vrgb"
          "vbgr"
          "none"
        ];
        default = "rgb";
        description = "Fontconfig subpixel LCD order ('rgb' for standard desktop monitors, 'none' for OLED/HiDPI).";
      };
    };

    sounds = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Install the Windows 7 freedesktop sound theme, wire COSMIC/GTK natively, and enable login/logout session sound hooks.";
      };
    };

    clients = {
      qt.enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Configure Qt6/Qt5 apps with COSMIC's qt6ct bridge, and Wayland SSD.";
      };
      gtk.enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Install adw-gtk3 so COSMIC's built-in GTK3/GTK4 theme exporter styles GTK apps natively, plus SSD hints.";
      };
      firefox.enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Configure Firefox Wayland & disable CSD titlebar so Firefox gets Aero Glass SSD frames and inherits COSMIC libadwaita colors.";
      };
      chromium.enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Configure Chromium/Electron Wayland ozone hints.";
      };
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = lib.versionAtLeast pkgs.cosmic-comp.version "1.12.0";
        message = "programs.aerospace requires nixpkgs with cosmic-comp >= 1.12.0 (epoch-1.12.0); got ${pkgs.cosmic-comp.version}.";
      }
      {
        assertion = pkgs ? aero-applets && pkgs ? aero-glass-assets && pkgs ? atp-assets;
        message = "programs.aerospace requires nixpkgs.overlays = [ aerospace.overlays.default ].";
      }
    ];

    services.desktopManager.cosmic.enable = true;

    environment.pathsToLink = [
      "/share/aerospace"
      "/share/sounds"
      "/share/themes"
    ];

    environment.systemPackages =
      with pkgs;
      [
        aero-applets
        aero-glass-assets
        atp-assets
      ]
      ++ lib.optionals cfg.clients.gtk.enable [
        adw-gtk3
      ]
      ++ lib.optionals cfg.clients.qt.enable [
        kdePackages.qt6ct
        libsForQt5.qt5ct
      ]
      ++ lib.optionals cfg.sounds.enable [
        libcanberra-gtk3
        pipewire
      ];

    fonts.packages = lib.optionals cfg.fonts.enable (
      with pkgs;
      [
        atp-assets
        cascadia-code
        carlito
        liberation_ttf
        noto-fonts
        noto-fonts-color-emoji
      ]
    );

    fonts.fontconfig = lib.mkIf cfg.fonts.enable {
      enable = lib.mkDefault true;
      antialias = lib.mkDefault true;
      hinting = {
        enable = lib.mkDefault true;
        autohint = lib.mkDefault false;
        style = lib.mkDefault "slight";
      };
      subpixel = {
        rgba = lib.mkDefault cfg.fonts.subpixelOrder;
        lcdfilter = lib.mkDefault "default";
      };
      defaultFonts = {
        sansSerif = lib.mkDefault [
          "Segoe UI"
          "Noto Sans"
        ];
        serif = lib.mkDefault [
          "Liberation Serif"
          "DejaVu Serif"
        ];
        monospace = lib.mkDefault [
          "Cascadia Mono"
          "Liberation Mono"
          "DejaVu Sans Mono"
        ];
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

    xdg.icons.fallbackCursorThemes = lib.mkDefault [
      "Win7OS-cursors"
      "Cosmic"
    ];

    qt = lib.mkIf cfg.clients.qt.enable {
      enable = lib.mkDefault true;
    };

    environment.sessionVariables = lib.mkMerge [
      {
        XCURSOR_THEME = lib.mkDefault "Win7OS-cursors";
        XCURSOR_SIZE = lib.mkDefault (toString cfg.cursorSize);
        AERO_GLASS_ASSETS_DIR = "${pkgs.aero-glass-assets}/share/aerospace";
      }
      (lib.mkIf cfg.fonts.enable {
        FREETYPE_PROPERTIES = lib.mkDefault "truetype:interpreter-version=40 cff:no-stem-darkening=0 autofitter:no-stem-darkening=0";
      })
      (lib.mkIf cfg.clients.qt.enable {
        QT_QPA_PLATFORM = lib.mkDefault "wayland";
        # Neither Qt5 nor Qt6 splits QT_QPA_PLATFORMTHEME on ":"; qt6ct registers
        # both "qt6ct" and "qt5ct" plugin keys (matching NixOS qt.platformTheme = "qt5ct"),
        # so "qt5ct" activates qt5ct in Qt5 apps and qt6ct in Qt6 apps.
        QT_QPA_PLATFORMTHEME = lib.mkDefault "qt5ct";
        QT_QUICK_CONTROLS_STYLE = lib.mkDefault "Fusion";
        QT_WAYLAND_DISABLE_WINDOWDECORATION = lib.mkDefault "1";
      })
      (lib.mkIf cfg.clients.gtk.enable {
        GTK_CSD = lib.mkDefault "0";
        GTK_OVERLAY_SCROLLING = lib.mkDefault "0";
      })
      (lib.mkIf cfg.clients.firefox.enable {
        MOZ_ENABLE_WAYLAND = lib.mkDefault "1";
        MOZ_GTK_TITLEBAR_DECORATION = lib.mkDefault "client";
      })
      (lib.mkIf cfg.clients.chromium.enable {
        NIXOS_OZONE_WL = lib.mkDefault "1";
      })
    ];

    environment.etc = lib.mkMerge [
      {
        "xdg/aerospace/aero-glass.ron".text = aeroGlassRon;
      }
      (lib.mkIf cfg.clients.gtk.enable {
        # NixOS/XWayland GTK3 & GTK4 defaults: suppress duplicate CSD min/max/close buttons
        # and keep Windows 7 Aero Light theme + icon theme aligned across GTK3/GTK4.
        "xdg/gtk-3.0/settings.ini".text = ''
          [Settings]
          gtk-theme-name=Win7Aero
          gtk-icon-theme-name=Windows 7 Aero
          gtk-cursor-theme-name=Win7OS-cursors
          gtk-cursor-theme-size=${toString cfg.cursorSize}
          gtk-application-prefer-dark-theme=0
          gtk-dialogs-use-header=0
          gtk-decoration-layout=:minimize,maximize,close
          gtk-overlay-scrolling=0
          ${lib.optionalString cfg.sounds.enable ''
            gtk-sound-theme-name=Windows 7
            gtk-enable-event-sounds=1
          ''}
          gtk-xft-antialias=1
          gtk-xft-hinting=1
          gtk-xft-hintstyle=hintslight
          gtk-xft-rgba=${cfg.fonts.subpixelOrder}
        '';
        "xdg/gtk-4.0/settings.ini".text = ''
          [Settings]
          gtk-theme-name=Win7Aero
          gtk-icon-theme-name=Windows 7 Aero
          gtk-cursor-theme-name=Win7OS-cursors
          gtk-cursor-theme-size=${toString cfg.cursorSize}
          gtk-application-prefer-dark-theme=0
          gtk-dialogs-use-header=0
          gtk-decoration-layout=
          gtk-overlay-scrolling=0
          ${lib.optionalString cfg.sounds.enable ''
            gtk-sound-theme-name=Windows 7
            gtk-enable-event-sounds=1
          ''}
          gtk-xft-antialias=1
          gtk-xft-hinting=1
          gtk-xft-hintstyle=hintslight
          gtk-xft-rgba=${cfg.fonts.subpixelOrder}
        '';
      })
      (lib.mkIf cfg.clients.firefox.enable {
        "firefox/policies/policies.json".text = builtins.toJSON {
          policies.Preferences = {
            "widget.gtk.csd.enabled" = {
              Value = true;
              Status = "default";
            };
            "browser.tabs.inTitlebar" = {
              Value = 1;
              Status = "default";
            };
            "toolkit.legacyUserProfileCustomizations.stylesheets" = {
              Value = true;
              Status = "default";
            };
          };
        };
      })
    ];

    services.displayManager = lib.mkIf cfg.greeter.enable {
      defaultSession = lib.mkDefault "cosmic";
      cosmic-greeter.enable = lib.mkDefault true;
    };

    systemd.services.greetd = lib.mkIf (cfg.greeter.enable && config.services.displayManager.cosmic-greeter.enable) {
      environment = {
        XCURSOR_THEME = lib.mkDefault "Win7OS-cursors";
        XCURSOR_SIZE = lib.mkDefault (toString cfg.cursorSize);
      };
    };

    systemd.services.aerospace-seed-greeter = lib.mkIf (cfg.greeter.enable && config.services.displayManager.cosmic-greeter.enable) {
      description = "Seed COSMIC Aerospace COSMIC v2 theme defaults for cosmic-greeter";
      wantedBy = [ "greetd.service" ];
      before = [ "greetd.service" ];
      serviceConfig = {
        Type = "oneshot";
        User = "cosmic-greeter";
        Group = "cosmic-greeter";
        ExecStart = writer.writeGreeterConfigScript;
      };
    };

    systemd.user.services.aerospace-seed-config = {
      description = "Seed initial COSMIC Aerospace COSMIC v2 RON and Qt configs on first login";
      wantedBy = [ "cosmic-session.target" ];
      before = [ "cosmic-comp.service" ];
      serviceConfig = {
        Type = "oneshot";
        ExecStart = seedScript;
      };
    };

    systemd.user.services.aero-qt-icon-theme = lib.mkIf cfg.clients.qt.enable {
      description = "Restore Windows 7 Aero icon_theme in qt{5,6}ct.conf after cosmic-settings-daemon login export";
      wantedBy = [ "cosmic-session.target" ];
      after = [ "cosmic-session.target" ];
      serviceConfig = {
        Type = "oneshot";
        ExecStart = writer.qtIconRestoreScript;
      };
    };

    systemd.user.services.aero-session-sounds = lib.mkIf cfg.sounds.enable {
      description = "Play Windows 7 desktop-login and desktop-logout sounds for COSMIC session lifecycle";
      wantedBy = [ "cosmic-session.target" ];
      after = [ "pipewire-pulse.service" ];
      serviceConfig = {
        Type = "oneshot";
        RemainAfterExit = true;
        ExecStart = "${writer.playSessionSoundScript} desktop-login";
        ExecStop = "${writer.playSessionSoundScript} desktop-logout";
      };
    };
  };
}
