let
  glassPresets = import ./glass-presets.nix;
  assetPath = rel: name: builtins.path { path = ../../assets + "/${rel}"; inherit name; };
  themeNames = {
    gtk = "Win7Aero";
    icon = "Windows 7 Aero";
    cursor = "Win7OS-cursors";
    sound = "Windows 7";
  };
  fonts = {
    ui = "Segoe UI";
    mono = "Cascadia Mono";
  };
  accentWatchPaths = [
    "%h/.config/cosmic/com.system76.CosmicTheme.Light/v2/accent"
    "%h/.config/cosmic/com.system76.CosmicTheme.Light/v2/background"
    "%h/.config/cosmic/com.system76.CosmicTheme.Light/v2/primary"
    "%h/.config/cosmic/com.system76.CosmicTheme.Light/v2/button"
    "%h/.config/cosmic/com.system76.CosmicTheme.Dark/v2/accent"
    "%h/.config/cosmic/com.system76.CosmicTheme.Dark/v2/background"
    "%h/.config/cosmic/com.system76.CosmicTheme.Dark/v2/primary"
    "%h/.config/cosmic/com.system76.CosmicTheme.Dark/v2/button"
    "%h/.config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark"
  ];
  gtkSettings = { lib, cfg, decorationLayout }: [
    { k = "gtk-theme-name"; v = themeNames.gtk; }
    { k = "gtk-icon-theme-name"; v = themeNames.icon; }
    { k = "gtk-cursor-theme-name"; v = themeNames.cursor; }
    { k = "gtk-cursor-theme-size"; v = toString cfg.cursorSize; }
    { k = "gtk-application-prefer-dark-theme"; v = "0"; }
    { k = "gtk-dialogs-use-header"; v = "0"; }
    { k = "gtk-decoration-layout"; v = decorationLayout; }
    { k = "gtk-overlay-scrolling"; v = "0"; }
  ] ++ lib.optionals cfg.sounds.enable [
    { k = "gtk-sound-theme-name"; v = themeNames.sound; }
    { k = "gtk-enable-event-sounds"; v = "1"; }
  ] ++ [
    { k = "gtk-xft-antialias"; v = "1"; }
    { k = "gtk-xft-hinting"; v = "1"; }
    { k = "gtk-xft-hintstyle"; v = "hintslight"; }
    { k = "gtk-xft-rgba"; v = cfg.fonts.subpixelOrder; }
  ];
  fontconfigConf = ''
    <?xml version="1.0"?>
    <!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
    <fontconfig>
      <alias><family>Consolas</family><prefer><family>${fonts.mono}</family><family>Liberation Mono</family></prefer></alias>
      <alias><family>Calibri</family><prefer><family>Carlito</family><family>${fonts.ui}</family></prefer></alias>
      <alias><family>Selawik</family><prefer><family>${fonts.ui}</family></prefer></alias>
      <alias><family>${fonts.ui}</family><default><family>sans-serif</family></default></alias>
      <!-- FreeType hinting clips ascenders on sub-13px glyphs at fractional scales. -->
      <match target="font">
        <test qual="any" name="pixelsize" compare="less"><double>13</double></test>
        <edit name="hinting" mode="assign"><bool>false</bool></edit>
        <edit name="hintstyle" mode="assign"><const>hintnone</const></edit>
      </match>
    </fontconfig>
  '';
in
{
  inherit glassPresets assetPath themeNames fonts accentWatchPaths gtkSettings fontconfigConf;
  openxplorerDesktopId = "io.winspace.Development.desktop";
  openxplorerMimeTypes = [
    "inode/directory"
    "inode/mount-point"
    "x-scheme-handler/smb"
    "application/zip"
    "application/x-zip"
    "application/x-zip-compressed"
  ];
  openxplorerPreferenceDefaults = {
    contextMenu = "win10";
    classicMenuChosen = true;
    nameColumnWindowsWidth = true;
    allowLinuxNameCharacters = true;
    desktopFont = true;
    linuxFileManagerCommands = true;
  };
  mkAssetDirs = pkgs: {
    assetsDir = if pkgs ? aero-glass-assets then "${pkgs.aero-glass-assets}/share/aerospace" else "/run/current-system/sw/share/aerospace";
    atpSoundsDir = if pkgs ? atp-assets then "${pkgs.atp-assets}/share/sounds" else "/run/current-system/sw/share/sounds";
    adwGtk3ThemesDir = if pkgs ? adw-gtk3 then "${pkgs.adw-gtk3}/share/themes" else "/run/current-system/sw/share/themes";
  };

  aerothemeplasmaSrc = fetchFromGitLab: fetchFromGitLab {
    domain = "gitgud.io";
    owner = "aeroshell";
    repo = "atp/aerothemeplasma";
    rev = "f51ca15f4668a81d908505b422e5d560f35fe241";
    hash = "sha256-VqJVWRNbapfkCDsJGFx0NAuy3A0W34XXnam7HbMHIiU=";
    forceFetchGit = true;
  };

  configSrc = assetPath "config" "aerospace-config";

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
    { k = "csd_glass_app_ids"; v = ''["brave-browser", "brave-browser-beta", "brave-browser-nightly", "com.brave.browser", "io.github.ungoogled_software.ungoogled_chromium", "org.chromium.chromium", "com.google.chrome", "com.vivaldi.vivaldi", "com.microsoft.edge", "vivaldi", "vivaldi-stable", "microsoft-edge", "microsoft-edge-beta", "microsoft-edge-dev", "chromium", "chromium-browser", "google-chrome", "google-chrome-beta", "google-chrome-unstable", "firefox", "firefox-esr", "firefox-beta", "firefox-nightly", "firefox-devedition", "org.mozilla.firefox", "librewolf", "floorp", "zen", "zen-browser", "io.winspace.development", "io.winspace.development.native"]''; }
    { k = "flyout_edge_margin"; v = toString cfg.glass.flyoutEdgeMargin; }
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
        enableCornerGlow = boolOpt true "Enable top-left framecornereffect.png corner shine on glass windows and panes.";
        opaqueMaximized = boolOpt false "Use opaque darkened Windows 7 colorization on maximized windows.";
        flyoutEdgeMargin = opt (lib.types.ints.between 0 64) 8 "Universal logical screen-edge margin (left and right, px) for framed flyouts (toasts, clock, popups).";
      };
      fonts = {
        enable = boolOpt true "Configure Segoe UI, Cascadia Mono, and FreeType/fontconfig hinting.";
        subpixelOrder = opt (lib.types.enum [ "rgb" "bgr" "vrgb" "vbgr" "none" ]) "rgb" "Fontconfig subpixel LCD order.";
      };
      sounds.enable = boolOpt true "Enable Windows 7 freedesktop sound theme and login/logout hooks.";
      clients = {
        qt.enable = boolOpt true "Configure Qt6/Qt5 apps with COSMIC's qt6ct bridge and Wayland SSD.";
        gtk.enable = boolOpt true "Configure GTK3/GTK4 Win7Aero theme and SSD hints.";
        firefox.enable = boolOpt true "Configure Firefox Wayland & Aero Glass CSD titlebar.";
        chromium.enable = boolOpt true "Configure Chromium/Electron Wayland ozone hints.";
      };
    } // lib.optionalAttrs isNixos {
      greeter.enable = boolOpt true "Enable native cosmic-greeter with Evolved Aero theme, font, icon, and cursor defaults.";
    };

  mkCommonSessionVars = { lib, cfg, assetsDir }: [
    { AERO_GLASS_ASSETS_DIR = lib.mkDefault assetsDir; }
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
    (lib.mkIf cfg.clients.firefox.enable {
      MOZ_GTK_TITLEBAR_DECORATION = lib.mkDefault "client";
    })
  ];
  mkGtkSettingsIni = args: "[Settings]\n" + args.lib.concatMapStrings (s: "${s.k}=${s.v}\n") (gtkSettings args);

  mkUserSystemd = { lib, pkgs, cfg, writer, isNixos }:
    let
      mkSvc = { desc, after ? [ ], partOf ? [ ], wantedBy ? [ ], service }:
        if isNixos then
          { description = desc; serviceConfig = service; }
          // lib.optionalAttrs (after != [ ]) { inherit after; }
          // lib.optionalAttrs (partOf != [ ]) { inherit partOf; }
          // lib.optionalAttrs (wantedBy != [ ]) { inherit wantedBy; }
        else
          { Unit = { Description = desc; } // lib.optionalAttrs (after != [ ]) { After = after; } // lib.optionalAttrs (partOf != [ ]) { PartOf = partOf; }; Service = service; }
          // lib.optionalAttrs (wantedBy != [ ]) { Install.WantedBy = wantedBy; };
    in
    {
      paths.aero-accent-sync = lib.mkIf (cfg.clients.qt.enable || cfg.clients.gtk.enable) (
        if isNixos then {
          description = "Watch the COSMIC accent and light/dark mode for Aero Qt/GTK re-sync";
          wantedBy = [ "cosmic-session.target" ];
          pathConfig.PathChanged = accentWatchPaths;
        } else {
          Unit.Description = "Watch the COSMIC accent and light/dark mode for Aero Qt/GTK re-sync";
          Path.PathChanged = accentWatchPaths;
          Install.WantedBy = [ "cosmic-session.target" ];
        }
      );
      services = {
        aero-qt-icon-theme = lib.mkIf cfg.clients.qt.enable (mkSvc {
          desc = "Restore Windows 7 Aero icon_theme in qt{5,6}ct.conf after cosmic-settings-daemon login export";
          after = [ "cosmic-session.target" ]; wantedBy = [ "cosmic-session.target" ];
          service = { Type = "oneshot"; ExecStart = "${writer.qtIconRestoreScript}"; };
        });
        aero-accent-sync = lib.mkIf (cfg.clients.qt.enable || cfg.clients.gtk.enable) (mkSvc {
          desc = "Re-render the accent-derived Qt palette/QSS and re-apply the GTK Aero CSS when the COSMIC accent or light/dark mode changes";
          service = { Type = "oneshot"; ExecStart = "${writer.qtIconRestoreScript}"; };
        });
        aero-flatpak-theme = lib.mkIf (cfg.clients.gtk.enable || cfg.clients.qt.enable || cfg.fonts.enable) (mkSvc {
          desc = "Materialize real Aero GTK, icon/cursor, Qt, and fontconfig files for Flatpak and configure user Flatpak overrides";
          after = [ "cosmic-session.target" ]; wantedBy = [ "cosmic-session.target" ];
          service = { Type = "oneshot"; ExecStart = "${writer.writeFlatpakThemeScript}"; };
        });
        aero-alttab = mkSvc {
          desc = "Resident Windows 7 Aero Alt-Tab switcher daemon (serves aero-alttab --next/--prev)";
          partOf = [ "cosmic-session.target" ]; after = [ "cosmic-session.target" ]; wantedBy = [ "cosmic-session.target" ];
          service = { ExecStart = "${pkgs.aero-applets}/bin/aero-alttab --daemon"; Restart = "on-failure"; RestartSec = 2; };
        };
        aero-session-sounds = lib.mkIf cfg.sounds.enable (mkSvc {
          desc = "Play Windows 7 desktop-login and desktop-logout sounds for COSMIC session lifecycle";
          after = [ "pipewire-pulse.service" ]; wantedBy = [ "cosmic-session.target" ];
          service = { Type = "oneshot"; RemainAfterExit = true; ExecStart = "${writer.playSessionSoundScript} desktop-login"; ExecStop = "${writer.playSessionSoundScript} desktop-logout"; };
        });
      };
    };
}
