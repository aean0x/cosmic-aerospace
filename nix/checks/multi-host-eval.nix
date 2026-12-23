{
  nixpkgs,
  system,
  aerospace,
}:

let
  pkgs = import nixpkgs {
    inherit system;
    overlays = [ aerospace.overlays.default ];
  };
  glassPresets = import ../lib/glass-presets.nix;

  evalSystem =
    extraModule:
    nixpkgs.lib.nixosSystem {
      inherit system;
      modules = [
        aerospace.nixosModules.default
        {
          nixpkgs.overlays = [ aerospace.overlays.default ];
          boot.loader.grub.device = "nodev";
          fileSystems."/" = {
            device = "tmpfs";
            fsType = "tmpfs";
          };
          system.stateVersion = "26.05";
        }
        extraModule
      ];
    };

  presetRubyEvaled = evalSystem {
    programs.aerospace = {
      enable = true;
      glass.preset = "ruby";
    };
  };

  presetChecksOk =
    builtins.length glassPresets.names == 16
    && builtins.all (name: glassPresets.presets ? ${name}) glassPresets.names
    && presetRubyEvaled.config.programs.aerospace.glass.preset == "ruby"
    && presetRubyEvaled.config.programs.aerospace.glass.hue == 0.0
    && presetRubyEvaled.config.programs.aerospace.glass.saturation == 92.7
    && presetRubyEvaled.config.programs.aerospace.glass.brightness == 80.8
    && presetRubyEvaled.config.programs.aerospace.glass.intensity == 168
    && presetRubyEvaled.config.programs.aerospace.glass.reflectionIntensity == 50;

  evalProfile =
    name: extraModule: extraGrepChecks:
    let
      evaled = evalSystem extraModule;
      failedAssertions = builtins.filter (a: !a.assertion) evaled.config.assertions;
      assertionErrors = map (a: a.message) failedAssertions;
      glassCfg = evaled.config.programs.aerospace.glass;
      glassRon = builtins.unsafeDiscardStringContext evaled.config.environment.etc."xdg/aerospace/aero-glass.ron".text;
    in
    assert
      presetChecksOk
      || throw "Win7 glass preset evaluation failed";
    assert
      builtins.length assertionErrors == 0
      || throw "NixOS evaluation failed for ${name}: ${builtins.concatStringsSep "; " assertionErrors}";
    pkgs.runCommand "aerospace-${name}-eval-check" { } ''
      cat > "$out" <<'EOF'
      profile=${name}
      cosmic_comp_version=${if evaled.config.services.desktopManager.cosmic.enable then pkgs.cosmic-comp.version else "disabled"}
      cosmic_greeter_enabled=${builtins.toJSON evaled.config.services.displayManager.cosmic-greeter.enable}
      sddm_enabled=${builtins.toJSON evaled.config.services.displayManager.sddm.enable}
      has_greeter_seed=${builtins.toJSON (evaled.config.systemd.services ? aerospace-seed-greeter)}
      greeter_cursor_theme=${evaled.config.systemd.services.greetd.environment.XCURSOR_THEME or "unset"}
      default_session=${evaled.config.services.displayManager.defaultSession}
      qt_platform_theme=${evaled.config.environment.sessionVariables.QT_QPA_PLATFORMTHEME}
      qt_wayland_no_csd=${evaled.config.environment.sessionVariables.QT_WAYLAND_DISABLE_WINDOWDECORATION}
      freetype_properties=${evaled.config.environment.sessionVariables.FREETYPE_PROPERTIES}
      fontconfig_hint=${evaled.config.fonts.fontconfig.hinting.style}
      fontconfig_subpixel=${evaled.config.fonts.fontconfig.subpixel.rgba}
      panel_height=${toString evaled.config.programs.aerospace.panel.height}
      scale_factor=${toString evaled.config.programs.aerospace.scaleFactor}
      has_session_sounds=${builtins.toJSON (evaled.config.systemd.user.services ? aero-session-sounds)}
      has_legacy_sound_daemon=${builtins.toJSON (evaled.config.systemd.user.services ? aero-sound-daemon)}
      has_qt_icon_restore=${builtins.toJSON (evaled.config.systemd.user.services ? aero-qt-icon-theme)}
      glass_preset=${glassCfg.preset}
      glass_hue=${toString glassCfg.hue}
      glass_saturation=${toString glassCfg.saturation}
      glass_brightness=${toString glassCfg.brightness}
      glass_intensity=${toString glassCfg.intensity}
      glass_reflection_intensity=${toString glassCfg.reflectionIntensity}
      glass_enable_corner_glow=${nixpkgs.lib.boolToString glassCfg.enableCornerGlow}
      glass_ron_matches=${builtins.toJSON (
        builtins.match ".*hue: ${toString glassCfg.hue}.*saturation: ${toString glassCfg.saturation}.*brightness: ${toString glassCfg.brightness}.*intensity: ${toString glassCfg.intensity}.*reflection_intensity: ${toString glassCfg.reflectionIntensity}.*enable_corner_glow: ${nixpkgs.lib.boolToString glassCfg.enableCornerGlow}.*" (builtins.replaceStrings ["\n"] [" "] glassRon) != null
      )}
      EOF
      grep -q "cosmic_greeter_enabled=true" "$out"
      grep -q "sddm_enabled=false" "$out"
      grep -q "has_greeter_seed=true" "$out"
      grep -q "greeter_cursor_theme=Win7OS-cursors" "$out"
      grep -q "qt_platform_theme=qt6ct" "$out"
      grep -q "qt_wayland_no_csd=1" "$out"
      grep -q "truetype:interpreter-version=40" "$out"
      grep -q "fontconfig_hint=slight" "$out"
      grep -q "fontconfig_subpixel=rgb" "$out"
      grep -q "cosmic_comp_version=1.12.0" "$out"
      grep -q "has_session_sounds=true" "$out"
      grep -q "has_legacy_sound_daemon=false" "$out"
      grep -q "has_qt_icon_restore=true" "$out"
      grep -q "glass_ron_matches=true" "$out"
      ${extraGrepChecks}
    '';
in
{
  laptop-eval = evalProfile "laptop"
    {
      programs.aerospace = {
        enable = true;
        scaleFactor = 1.25;
        panel.height = 40;
        greeter.enable = true;
      };
    }
    ''
      grep -q "glass_preset=sky" "$out"
      grep -q "glass_hue=${toString 210.0}" "$out"
      grep -q "glass_saturation=${toString 54.0}" "$out"
      grep -q "glass_brightness=${toString 98.8}" "$out"
      grep -q "glass_intensity=107" "$out"
      grep -q "glass_reflection_intensity=50" "$out"
      grep -q "glass_enable_corner_glow=true" "$out"
    '';

  desktop-pc-eval = evalProfile "desktop-pc"
    {
      programs.aerospace = {
        enable = true;
        scaleFactor = 1.0;
        panel.height = 40;
        greeter.enable = true;
        glass = {
          preset = "twilight";
          intensity = 140;
          opaqueMaximized = false;
        };
      };
    }
    ''
      grep -q "glass_preset=twilight" "$out"
      grep -q "glass_hue=${toString 215.7}" "$out"
      grep -q "glass_saturation=${toString 100.0}" "$out"
      grep -q "glass_brightness=${toString 67.8}" "$out"
      grep -q "glass_intensity=140" "$out"
      grep -q "glass_reflection_intensity=50" "$out"
      grep -q "glass_enable_corner_glow=true" "$out"
    '';
}
