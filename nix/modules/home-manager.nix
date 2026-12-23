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
  assetsDir =
    if pkgs ? aero-glass-assets then
      "${pkgs.aero-glass-assets}/share/aerospace"
    else
      "/run/current-system/sw/share/aerospace";
  atpSoundsDir =
    if pkgs ? atp-assets then
      "${pkgs.atp-assets}/share/sounds"
    else
      "/run/current-system/sw/share/sounds";

  writer = import ../lib/cosmic-config-writer.nix {
    inherit lib pkgs cfg assetsDir atpSoundsDir;
  };
in
{
  options.programs.aerospace = {
    enable = lib.mkEnableOption "COSMIC Aerospace user configuration (Home Manager)";

    scaleFactor = lib.mkOption {
      type = lib.types.float;
      default = 1.0;
      description = "Per-host DPI scale factor hint.";
    };

    cursorSize = lib.mkOption {
      type = lib.types.ints.between 16 64;
      default = 24;
      description = "Logical Wayland cursor size in px (compositor scales by output scale).";
    };

    panel = {
      smallIcons = lib.mkEnableOption "Windows 7 Small Icons taskbar mode (30px Superbar height with 20px icons)";
      height = lib.mkOption {
        type = lib.types.ints.between 30 48;
        default = if cfg.panel.smallIcons then 30 else 40;
        defaultText = lib.literalExpression "if config.programs.aerospace.panel.smallIcons then 30 else 40";
        description = "Windows 7 Superbar height in logical pixels (40 normal, 30 small icons).";
      };
    };

    glass = {
      enabled = lib.mkOption {
        type = lib.types.bool;
        default = true;
      };
      followCosmicAccent = lib.mkOption {
        type = lib.types.bool;
        default = true;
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
      };
      enableCornerGlow = lib.mkOption {
        type = lib.types.bool;
        default = true;
      };
      opaqueMaximized = lib.mkOption {
        type = lib.types.bool;
        default = false;
      };
    };

    fonts = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Export FreeType stem-darkening properties and avoid conflicting user fontconfig overrides.";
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
        description = "Subpixel LCD order for XWayland GTK3 fallback ('rgb' default, 'none' for OLED/HiDPI).";
      };
    };

    sounds.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
    };

    clients = {
      qt.enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
      };
      gtk.enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
      };
    };
  };

  config = lib.mkIf cfg.enable {
    # Prevent Home Manager from generating a conflicting ~/.config/fontconfig/fonts.conf
    # (e.g. rgba=none / hintfull) that overrides NixOS system fonts.fontconfig.
    fonts.fontconfig.enable = lib.mkIf cfg.fonts.enable (lib.mkDefault false);

    # Plasma-manager-style writable activation: writes real mutable files under
    # ~/.config/cosmic/, and ~/.config/qt{5,6}ct/ so COSMIC's
    # runtime config writers (cosmic-settings, cosmic-settings-daemon) never hit
    # read-only Nix store symlink collisions, and removes stale gtk.css / v1 files.
    home.activation.aerospaceConfig = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
      run "${writer.writeCosmicConfigScript}"
    '';

    dconf.settings = lib.mkIf cfg.clients.gtk.enable {
      "org/gnome/desktop/wm/preferences" = {
        button-layout = lib.mkDefault ":minimize,maximize,close";
      };
      "org/gnome/desktop/interface" = {
        icon-theme = lib.mkDefault "Windows 7 Aero";
        cursor-theme = lib.mkDefault "Win7OS-cursors";
        color-scheme = lib.mkDefault "prefer-light";
      };
    };
    home.sessionVariables = lib.mkMerge [
      {
        MOZ_GTK_TITLEBAR_DECORATION = lib.mkDefault "client";
        AERO_GLASS_ASSETS_DIR = lib.mkDefault assetsDir;
      }
      (lib.mkIf cfg.fonts.enable {
        FREETYPE_PROPERTIES = lib.mkDefault "truetype:interpreter-version=40 cff:no-stem-darkening=0 autofitter:no-stem-darkening=0";
      })
      (lib.mkIf cfg.clients.qt.enable {
        QT_QPA_PLATFORM = lib.mkDefault "wayland";
        # qt6ct registers both "qt6ct" and "qt5ct" plugin keys so "qt5ct" works for Qt5 & Qt6.
        QT_QPA_PLATFORMTHEME = lib.mkDefault "qt5ct";
        QT_QUICK_CONTROLS_STYLE = lib.mkDefault "Fusion";
        QT_WAYLAND_DISABLE_WINDOWDECORATION = lib.mkDefault "1";
      })
      (lib.mkIf cfg.clients.gtk.enable {
        GTK_CSD = lib.mkDefault "0";
        GTK_OVERLAY_SCROLLING = lib.mkDefault "0";
      })
    ];

    systemd.user.services.aero-qt-icon-theme = lib.mkIf cfg.clients.qt.enable {
      Unit = {
        Description = "Restore Windows 7 Aero icon_theme in qt{5,6}ct.conf after cosmic-settings-daemon login export";
        After = [ "cosmic-session.target" ];
      };
      Service = {
        Type = "oneshot";
        ExecStart = "${writer.qtIconRestoreScript}";
      };
      Install = {
        WantedBy = [ "cosmic-session.target" ];
      };
    };

    systemd.user.services.aero-session-sounds = lib.mkIf cfg.sounds.enable {
      Unit = {
        Description = "Play Windows 7 desktop-login and desktop-logout sounds for COSMIC session lifecycle";
        After = [ "pipewire-pulse.service" ];
      };
      Service = {
        Type = "oneshot";
        RemainAfterExit = true;
        ExecStart = "${writer.playSessionSoundScript} desktop-login";
        ExecStop = "${writer.playSessionSoundScript} desktop-logout";
      };
      Install = {
        WantedBy = [ "cosmic-session.target" ];
      };
    };
  };
}
