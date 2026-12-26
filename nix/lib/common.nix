let
  glassPresets = import ./glass-presets.nix;
  assetPath = rel: name: builtins.path { path = ../../assets + "/${rel}"; inherit name; };
in
{
  inherit glassPresets assetPath;

  aerothemeplasmaSrc = fetchFromGitLab: fetchFromGitLab {
    domain = "gitgud.io";
    owner = "aeroshell";
    repo = "atp/aerothemeplasma";
    rev = "f51ca15f4668a81d908505b422e5d560f35fe241";
    hash = "sha256-VqJVWRNbapfkCDsJGFx0NAuy3A0W34XXnam7HbMHIiU=";
    forceFetchGit = true;
  };

  cssAssets = {
    gtkScrollbars = assetPath "config/gtk-aero-scrollbars.css" "aerospace-gtk-scrollbars.css";
    gtkCsdGlass = assetPath "config/gtk-aero-csd-glass.css" "aerospace-gtk-csd-glass.css";
    gtkCsdNative = assetPath "config/gtk-aero-csd-native.css" "aerospace-gtk-csd-native.css";
    gtk4AeroSsd = assetPath "config/gtk4-aero-ssd.css" "aerospace-gtk4-aero-ssd.css";
    gtk3AeroPalette = assetPath "config/gtk3-aero-palette.css" "aerospace-gtk3-aero-palette.css";
    firefoxUserChrome = assetPath "config/firefox-aero-userChrome.css" "aerospace-firefox-userChrome.css";
  };

  aeroGlassFields = lib: cfg: assetsDir: [
    { k = "enabled"; v = lib.boolToString cfg.glass.enabled; }
    { k = "follow_cosmic_accent"; v = lib.boolToString cfg.glass.followCosmicAccent; }
    { k = "hue"; v = toString cfg.glass.hue; }
    { k = "saturation"; v = toString cfg.glass.saturation; }
    { k = "brightness"; v = toString cfg.glass.brightness; }
    { k = "intensity"; v = toString cfg.glass.intensity; }
    { k = "reflection_intensity"; v = toString cfg.glass.reflectionIntensity; }
    { k = "translate_reflection"; v = lib.boolToString cfg.glass.translateReflection; }
    { k = "enable_corner_glow"; v = lib.boolToString cfg.glass.enableCornerGlow; }
    { k = "opaque_maximized"; v = lib.boolToString cfg.glass.opaqueMaximized; }
    { k = "enable_transparency"; v = "true"; }
    { k = "basic_colorization"; v = "false"; }
    { k = "noise"; v = "0.015"; }
    { k = "reflection_path"; v = ''"${assetsDir}/reflection.png"''; }
    { k = "corner_glow_active_path"; v = ''"${assetsDir}/framecornereffect.png"''; }
    { k = "corner_glow_inactive_path"; v = ''"${assetsDir}/framecornereffect-unfocus.png"''; }
    { k = "csd_glass_app_ids"; v = ''["brave-browser", "brave-browser-beta", "brave-browser-nightly", "com.brave.browser", "vivaldi", "vivaldi-stable", "microsoft-edge", "microsoft-edge-beta", "microsoft-edge-dev", "chromium", "chromium-browser", "google-chrome", "google-chrome-beta", "google-chrome-unstable", "firefox", "firefox-esr", "firefox-beta", "firefox-nightly", "firefox-devedition", "org.mozilla.firefox", "librewolf", "floorp", "zen", "zen-browser", "io.winspace.development", "io.winspace.development.native"]''; }
    { k = "glass_layer_exclude_namespaces"; v = ''["Panel", "Dock", "panel", "dock", "cosmic-panel", "aero-panel", "aero-alttab", "aero-start", "aero-clock", "aero-clipboard", "aero-tasks", "aero-workspaces", "aero-show-desktop", "cosmic-workspaces", "cosmic-workspace-overview", "cosmic-greeter", "notifications", "cosmic_launcher_dummy"]''; }
  ];

  mkOptions = { lib, cfg, isNixos }:
    let
      sel = glassPresets.presets.${cfg.glass.preset};
      opt = type: default: description: lib.mkOption { inherit type default description; };
      boolOpt = default: description: opt lib.types.bool default description;
      presetOpt = type: attr: description: lib.mkOption {
        inherit type description;
        default = sel.${attr};
        defaultText = lib.literalExpression "glassPresets.presets.\${config.programs.aerospace.glass.preset}.${attr}";
      };
    in
    {
      enable = lib.mkEnableOption (if isNixos then "COSMIC Aerospace (Windows 7 Aero for COSMIC DE)" else "COSMIC Aerospace user configuration (Home Manager)");
      scaleFactor = opt lib.types.float 1.0 "Per-host DPI scale factor hint.";
      cursorSize = opt (lib.types.ints.between 16 64) 24 "Logical Wayland cursor size in px (compositor scales by output scale).";
      workspaces.hideInactive = lib.mkOption {
        type = lib.types.bool;
        default = false;
        description = "Collapse the Superbar workspace tiles into a single workspaces icon whose hover or click opens a grid preview popover (the applet right-click Hide Inactive checkbox writes the same setting).";
      };
      workspaces.count = lib.mkOption {
        type = lib.types.ints.between 0 16;
        default = 0;
        description = "Minimum number of Superbar workspace tiles. 0 follows the compositor dynamic workspace list; N > 0 keeps at least N workspaces (COSMIC Settings has no workspace-count option). The applet right-click menu can change it later.";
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
        enabled = boolOpt true "Enable Windows 7 DWM Aero Glass shaders in cosmic-comp.";
        followCosmicAccent = boolOpt true "Modulate Aero Glass tint live from the COSMIC Appearance accent color.";
        preset = opt (lib.types.enum glassPresets.names) "sky" ''Stock Windows 7 themecpl.dll glass colorization preset (default: "sky", #74B8FC).'';
        hue = presetOpt lib.types.float "hue" "Aero glass hue in degrees [0.0, 360.0].";
        saturation = presetOpt lib.types.float "saturation" "Aero glass saturation percentage [0.0, 100.0].";
        brightness = presetOpt lib.types.float "brightness" "Aero glass brightness percentage [0.0, 100.0].";
        intensity = presetOpt (lib.types.ints.between 0 255) "intensity" "DWM colorization intensity slider [0, 255].";
        reflectionIntensity = opt (lib.types.ints.between 0 100) 50 "Diagonal specular reflection opacity percentage [0, 100].";
        translateReflection = boolOpt true "Enable horizontal screen-space parallax shift on reflection.png.";
        enableCornerGlow = boolOpt true "Enable mirrored framecornereffect.png corner shine on glass windows.";
        opaqueMaximized = boolOpt false "Use opaque darkened Windows 7 colorization on maximized windows.";
      };
      fonts = {
        enable = boolOpt true "Configure Segoe UI, Cascadia Mono, and FreeType/fontconfig hinting.";
        subpixelOrder = opt (lib.types.enum [ "rgb" "bgr" "vrgb" "vbgr" "none" ]) "rgb" "Fontconfig subpixel LCD order.";
      };
      sounds.enable = boolOpt true "Enable Windows 7 freedesktop sound theme and login/logout hooks.";
      clients = {
        qt.enable = boolOpt true "Configure Qt6/Qt5 apps with COSMIC's qt6ct bridge and Wayland SSD.";
        gtk.enable = boolOpt true "Configure GTK3/GTK4 Win7Aero theme and SSD hints.";
      } // lib.optionalAttrs isNixos {
        firefox.enable = boolOpt true "Configure Firefox Wayland & Aero Glass CSD titlebar.";
        chromium.enable = boolOpt true "Configure Chromium/Electron Wayland ozone hints.";
      };
    } // lib.optionalAttrs isNixos {
      greeter.enable = boolOpt true "Enable native cosmic-greeter with Evolved Aero theme, font, icon, and cursor defaults.";
    };

  mkCommonSessionVars = { lib, cfg }: [
    (lib.mkIf cfg.fonts.enable {
      FREETYPE_PROPERTIES = lib.mkDefault "truetype:interpreter-version=40 cff:no-stem-darkening=0 autofitter:no-stem-darkening=0";
    })
    (lib.mkIf cfg.clients.qt.enable {
      QT_QPA_PLATFORM = lib.mkDefault "wayland";
      QT_QPA_PLATFORMTHEME = lib.mkDefault "qt5ct";
      QT_QUICK_CONTROLS_STYLE = lib.mkDefault "Fusion";
      QT_WAYLAND_DISABLE_WINDOWDECORATION = lib.mkDefault "1";
    })
    (lib.mkIf cfg.clients.gtk.enable {
      GTK_CSD = lib.mkDefault "0";
      GTK_OVERLAY_SCROLLING = lib.mkDefault "0";
    })
  ];

  mkGtkSettingsIni = { lib, cfg, decorationLayout }: ''
    [Settings]
    gtk-theme-name=Win7Aero
    gtk-icon-theme-name=Windows 7 Aero
    gtk-cursor-theme-name=Win7OS-cursors
    gtk-cursor-theme-size=${toString cfg.cursorSize}
    gtk-application-prefer-dark-theme=0
    gtk-dialogs-use-header=0
    gtk-decoration-layout=${decorationLayout}
    gtk-overlay-scrolling=0
    ${lib.optionalString cfg.sounds.enable ''
      gtk-sound-theme-name=Windows 7
      gtk-enable-event-sounds=1
    ''}gtk-xft-antialias=1
    gtk-xft-hinting=1
    gtk-xft-hintstyle=hintslight
    gtk-xft-rgba=${cfg.fonts.subpixelOrder}
  '';
}
