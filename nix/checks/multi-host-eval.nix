{ nixpkgs, system, aerospace }:

let
  pkgs = import nixpkgs { inherit system; overlays = [ aerospace.overlays.default ]; };
  gp = import ../lib/glass-presets.nix;
  evalSystem = extra: nixpkgs.lib.nixosSystem {
    inherit system;
    modules = [
      aerospace.nixosModules.default
      { nixpkgs.overlays = [ aerospace.overlays.default ]; boot.loader.grub.device = "nodev"; fileSystems."/" = { device = "tmpfs"; fsType = "tmpfs"; }; system.stateVersion = "26.05"; }
      extra
    ];
  };
  ruby = (evalSystem { programs.aerospace = { enable = true; glass.preset = "ruby"; }; }).config.programs.aerospace.glass;
  # One source of truth for the shared glass defaults: the Nix preset table and the
  # reflection default must equal the compositor's AeroGlassConfig default and the
  # packaged distro defaults (rootfs aero-glass.ron and aerospace-config.sh).
  nlib = nixpkgs.lib;
  defaultGlass = (evalSystem { programs.aerospace.enable = true; }).config.programs.aerospace.glass;
  glassField = text: name:
    let
      flat = builtins.replaceStrings [ "\n" "reflection_intensity" ] [ " " "reflectionXintensity" ] text;
      key = if name == "reflection_intensity" then "reflectionXintensity" else name;
      parts = builtins.tail (nlib.splitString key flat);
      value = t:
        let m = builtins.match "[^0-9]*([0-9]+).*" t;
        in if m == null then null else builtins.head m;
      nums = builtins.filter (x: x != null) (map value parts);
    in
    if nums == [ ] then throw "glass default ${name} not found" else nlib.toInt (builtins.head nums);
  root = ../..;
  packagedRon = builtins.readFile (root + "/packaging/rootfs/etc/xdg/aerospace/aero-glass.ron");
  distroSeed = builtins.readFile (root + "/packaging/rootfs/usr/lib/aerospace/libexec/aerospace-config.sh");
  compPatch = builtins.readFile (root + "/patches/cosmic-comp/0009-aero-glass-blur-and-shaders.patch");
  compDefault = builtins.head (nlib.splitString "translate_reflection" (builtins.elemAt (nlib.splitString "impl Default for AeroGlassConfig" compPatch) 1));
  sameGlassDefault = name: expected:
    builtins.all (src: glassField src name == expected) [ packagedRon distroSeed compDefault ];
  glassDefaultsMatchSources =
    defaultGlass.intensity == gp.presets.sky.intensity
    && sameGlassDefault "intensity" defaultGlass.intensity
    && sameGlassDefault "reflection_intensity" defaultGlass.reflectionIntensity;

  presetChecksOk = builtins.length gp.names == 16 && builtins.all (n: gp.presets ? ${n}) gp.names
    && ruby.preset == "ruby" && ruby.hue == 0.0 && ruby.saturation == 92.7 && ruby.brightness == 80.8 && ruby.intensity == 106 && ruby.reflectionIntensity == 50
    && glassDefaultsMatchSources;

  evalProfile = name: extra: expectedGlass:
    let
      c = (evalSystem extra).config;
      errs = map (a: a.message) (builtins.filter (a: !a.assertion) c.assertions);
      g = c.programs.aerospace.glass;
      ron = builtins.replaceStrings [ "\n" ] [ " " ] (builtins.unsafeDiscardStringContext c.environment.etc."xdg/aerospace/aero-glass.ron".text);
      ronOk = builtins.match ".*hue: ${toString g.hue}.*saturation: ${toString g.saturation}.*brightness: ${toString g.brightness}.*intensity: ${toString g.intensity}.*reflection_intensity: ${toString g.reflectionIntensity}.*enable_corner_glow: ${nixpkgs.lib.boolToString g.enableCornerGlow}.*" ron != null;
      facts = {
        profile = name;
        cosmic_comp_version = if c.services.desktopManager.cosmic.enable then pkgs.cosmic-comp.version else "disabled";
        cosmic_greeter_enabled = builtins.toJSON c.services.displayManager.cosmic-greeter.enable;
        sddm_enabled = builtins.toJSON c.services.displayManager.sddm.enable;
        has_greeter_seed = builtins.toJSON (c.systemd.services ? aerospace-seed-greeter);
        greeter_cursor_theme = c.systemd.services.greetd.environment.XCURSOR_THEME or "unset";
        default_session = c.services.displayManager.defaultSession;
        qt_platform_theme = c.environment.sessionVariables.QT_QPA_PLATFORMTHEME;
        qt_wayland_no_csd = c.environment.sessionVariables.QT_WAYLAND_DISABLE_WINDOWDECORATION;
        freetype_properties = c.environment.sessionVariables.FREETYPE_PROPERTIES;
        fontconfig_hint = c.fonts.fontconfig.hinting.style;
        fontconfig_subpixel = c.fonts.fontconfig.subpixel.rgba;
        panel_height = toString c.programs.aerospace.panel.height;
        has_session_sounds = builtins.toJSON (c.systemd.user.services ? aero-session-sounds);
        has_legacy_sound_daemon = builtins.toJSON (c.systemd.user.services ? aero-sound-daemon);
        has_qt_icon_restore = builtins.toJSON (c.systemd.user.services ? aero-qt-icon-theme);
        glass_preset = g.preset;
        glass_hue = toString g.hue;
        glass_saturation = toString g.saturation;
        glass_brightness = toString g.brightness;
        glass_intensity = toString g.intensity;
        glass_reflection_intensity = toString g.reflectionIntensity;
        glass_enable_corner_glow = nixpkgs.lib.boolToString g.enableCornerGlow;
        glass_ron_matches = builtins.toJSON ronOk;
      };
      commonGreps = [
        "cosmic_greeter_enabled=true" "sddm_enabled=false" "has_greeter_seed=true" "greeter_cursor_theme=Win7OS-cursors"
        "qt_platform_theme=qt6ct" "qt_wayland_no_csd=1" "truetype:interpreter-version=40" "fontconfig_hint=slight"
        "fontconfig_subpixel=rgb" "cosmic_comp_version=1.12.0" "has_session_sounds=true" "has_legacy_sound_daemon=false"
        "has_qt_icon_restore=true" "glass_ron_matches=true"
      ] ++ expectedGlass;
    in
    assert presetChecksOk || throw "Win7 glass preset evaluation failed";
    assert builtins.length errs == 0 || throw "NixOS evaluation failed for ${name}: ${builtins.concatStringsSep "; " errs}";
    pkgs.runCommand "aerospace-${name}-eval-check" { } (''
      cat > "$out" <<'EOF'
      ${nixpkgs.lib.concatStringsSep "\n" (nixpkgs.lib.mapAttrsToList (k: v: "${k}=${v}") facts)}
      EOF
    '' + nixpkgs.lib.concatMapStringsSep "\n" (pat: ''grep -q "${pat}" "$out"'') commonGreps);
in
{
  laptop-eval = evalProfile "laptop" {
    programs.aerospace = { enable = true; panel.height = 40; greeter.enable = true; };
  } [ "glass_preset=sky" "glass_hue=${toString 210.0}" "glass_saturation=${toString 54.0}" "glass_brightness=${toString 98.8}" "glass_intensity=67" "glass_reflection_intensity=50" "glass_enable_corner_glow=true" ];

  desktop-pc-eval = evalProfile "desktop-pc" {
    programs.aerospace = { enable = true; panel.height = 40; greeter.enable = true; glass = { preset = "twilight"; intensity = 140; opaqueMaximized = false; }; };
  } [ "glass_preset=twilight" "glass_hue=${toString 215.7}" "glass_saturation=${toString 100.0}" "glass_brightness=${toString 67.8}" "glass_intensity=140" "glass_reflection_intensity=50" "glass_enable_corner_glow=true" ];
}
