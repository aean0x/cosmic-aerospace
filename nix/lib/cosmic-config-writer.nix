{
  lib,
  pkgs,
  cfg,
  assetsDir,
  atpSoundsDir,
}:

let
  # Isolated store subpath (avoids `self +` whole-flake invalidation churn).
  cosmicThemeV2Src = builtins.path {
    path = ../../assets/config/cosmic-theme;
    name = "aerospace-cosmic-theme-v2";
  };
  gtkScrollbarsCss = builtins.path {
    path = ../../assets/config/gtk-aero-scrollbars.css;
    name = "aerospace-gtk-scrollbars.css";
  };
  gtkCsdGlassCssSrc = builtins.path {
    path = ../../assets/config/gtk-aero-csd-glass.css;
    name = "aerospace-gtk-csd-glass.css";
  };
  gtk4AeroSsdCss = builtins.path {
    path = ../../assets/config/gtk4-aero-ssd.css;
    name = "aerospace-gtk4-aero-ssd.css";
  };
  gtkCsdGlassCss = pkgs.writeText "aerospace-gtk-csd-glass-resolved.css" (
    builtins.replaceStrings
      [ "@AERO_CAPTIONS_DIR@" ]
      [ "${assetsDir}/captions" ]
      (builtins.readFile gtkCsdGlassCssSrc)
  );
  firefoxUserChromeCssSrc = builtins.path {
    path = ../../assets/config/firefox-aero-userChrome.css;
    name = "aerospace-firefox-userChrome.css";
  };
  firefoxUserChromeCss = pkgs.writeText "aerospace-firefox-userChrome-resolved.css" (
    builtins.replaceStrings
      [ "@AERO_CAPTIONS_DIR@" ]
      [ "${assetsDir}/captions" ]
      (builtins.readFile firefoxUserChromeCssSrc)
  );
  qtScrollbarsQss = builtins.path {
    path = ../../assets/config/qt-aero-scrollbars.qss;
    name = "aerospace-qt-scrollbars.qss";
  };
  qtWin7PaletteConf = builtins.path {
    path = ../../assets/config/qt-win7-aero-palette.conf;
    name = "aerospace-qt-win7-palette.conf";
  };
  # Curated 9-swatch Evolved Aero / Win7 jewel-tone accent palettes for stock
  # COSMIC Settings -> Appearance (official distributor seam:
  # com.system76.CosmicSettings/v1/accent_palette_{light,dark}, Vec<palette::Srgba>).
  accentPaletteLightRon = pkgs.writeText "aerospace-accent-palette-light.ron" ''
    // Evolved Aero Light accent palette (WCAG-legible UI swatches + Win7 glass hues)
    [
        // Aero Steel (Default, #3C7FB1)
        (red: 0.23529412, green: 0.49803922, blue: 0.69411765, alpha: 1.0),
        // Twilight Cobalt (#0046AD)
        (red: 0.00000000, green: 0.27450980, blue: 0.67843137, alpha: 1.0),
        // Sea Cyan-Teal (#0E848C)
        (red: 0.05490196, green: 0.51764706, blue: 0.54901961, alpha: 1.0),
        // Leaf Emerald (#148A00)
        (red: 0.07843137, green: 0.54117647, blue: 0.00000000, alpha: 1.0),
        // Pumpkin Amber (#C86D00)
        (red: 0.78431373, green: 0.42745098, blue: 0.00000000, alpha: 1.0),
        // Ruby Crimson (#C21E1E)
        (red: 0.76078431, green: 0.11764706, blue: 0.11764706, alpha: 1.0),
        // Fuchsia Berry (#C4166E)
        (red: 0.76862745, green: 0.08627451, blue: 0.43137255, alpha: 1.0),
        // Royal Violet (#6E3BA1)
        (red: 0.43137255, green: 0.23137255, blue: 0.63137255, alpha: 1.0),
        // Aero Slate (#556270)
        (red: 0.33333333, green: 0.38431373, blue: 0.43921569, alpha: 1.0),
    ]
  '';
  accentPaletteDarkRon = pkgs.writeText "aerospace-accent-palette-dark.ron" ''
    // Evolved Aero Dark accent palette (luminous midnight Aero glass jewel tones)
    [
        // Evolved Sky (Default, #3AA0FF)
        (red: 0.22745098, green: 0.62745098, blue: 1.00000000, alpha: 1.0),
        // Win7 Ice Sky (#74B8FC)
        (red: 0.45490196, green: 0.72156863, blue: 0.98823529, alpha: 1.0),
        // Sea Aqua (#32CDCD)
        (red: 0.19607843, green: 0.80392157, blue: 0.80392157, alpha: 1.0),
        // Leaf Green (#45D854)
        (red: 0.27058824, green: 0.84705882, blue: 0.32941176, alpha: 1.0),
        // Sun Gold (#FADC0E)
        (red: 0.98039216, green: 0.86274510, blue: 0.05490196, alpha: 1.0),
        // Pumpkin Glow (#FF9C00)
        (red: 1.00000000, green: 0.61176471, blue: 0.00000000, alpha: 1.0),
        // Ruby Coral (#EE6D56)
        (red: 0.93333333, green: 0.42745098, blue: 0.33725490, alpha: 1.0),
        // Fuchsia Rose (#FF5CAD)
        (red: 1.00000000, green: 0.36078431, blue: 0.67843137, alpha: 1.0),
        // Lavender Violet (#B388FF)
        (red: 0.70196078, green: 0.53333333, blue: 1.00000000, alpha: 1.0),
    ]
  '';
  qt6ctFontFixed = "Cascadia Mono,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1";
  qt6ctFontGeneral = "Segoe UI,9,-1,5,400,0,0,0,0,0,0,0,0,0,0,1";
  # Qt5 uses the legacy 0-99 QFont::Weight scale (Normal = 50, NOT Qt6's 400).
  qt5ctFontFixed = "Cascadia Mono,10,-1,5,50,0,0,0,0,0";
  qt5ctFontGeneral = "Segoe UI,9,-1,5,50,0,0,0,0,0";

  # Helper to upsert an INI key inside a section of a writable config file
  # without touching COSMIC's own managed keys (like cosmic_qt_version or
  # color_scheme_path).
  upsertIniPy = ''
    set_ini_key() {
      local file="$1" section="$2" key="$3" val="$4"
      mkdir -p "$(dirname "$file")"
      if [ -L "$file" ]; then
        rm -f "$file"
      fi
      touch "$file"
      ${pkgs.gawk}/bin/awk -v sec="[$section]" -v k="$key" -v v="$val" '
        BEGIN { in_sec = 0; done = 0; found_sec = 0 }
        /^\[.*\]$/ {
          if (in_sec && !done) { print k "=" v; done = 1 }
          in_sec = ($0 == sec)
          if (in_sec) found_sec = 1
          print
          next
        }
        {
          if (in_sec && index($0, k "=") == 1) {
            if (!done) { print k "=" v; done = 1 }
            next
          }
          print
        }
        END {
          if (!found_sec) {
            if (NR > 0) print ""
            print sec
            print k "=" v
          } else if (in_sec && !done) {
            print k "=" v
          }
        }
      ' "$file" > "$file.tmp" && mv "$file.tmp" "$file"
    }
  '';
  # One-time migration of user settings written under the legacy
  # "aerothemecosmic" namespaces (pre-rename) into the "aerospace" namespaces.
  # Legacy directories are moved only when the new target does not exist yet,
  # so existing settings carry over without clobbering newer ones.
  migrateLegacyConfigScript = pkgs.writeShellScript "aerospace-migrate-legacy-config" ''
    set -euo pipefail
    export PATH="${lib.makeBinPath [ pkgs.coreutils pkgs.gnused pkgs.findutils ]}:$PATH"
    XDG_CFG="''${XDG_CONFIG_HOME:-$HOME/.config}"
    CFG="$XDG_CFG/cosmic"

    shopt -s nullglob
    for legacy in "$CFG"/com.aerothemecosmic.*; do
      suffix="''${legacy##*/com.aerothemecosmic.}"
      target="$CFG/com.aerospace.$suffix"
      if [ ! -e "$target" ]; then
        mv "$legacy" "$target"
      fi
    done
    shopt -u nullglob

    if [ -d "$XDG_CFG/aerothemecosmic" ] && [ ! -e "$XDG_CFG/aerospace" ]; then
      mv "$XDG_CFG/aerothemecosmic" "$XDG_CFG/aerospace"
    fi

    # Rewrite legacy applet IDs inside COSMIC config files (panel applet lists,
    # shortcuts, autostart lists, ...). Stored /nix/store asset paths are left
    # alone: old store paths stay valid until garbage-collected, and the config
    # writer refreshes the AeroGlass asset paths on its next run.
    if [ -d "$CFG" ]; then
      while IFS= read -r -d "" file; do
        sed -i -e 's/com\.aerothemecosmic\./com.aerospace./g' "$file"
      done < <(find "$CFG" -type f ! -path "$CFG/com.aerothemecosmic.*" -print0)
    fi
  '';

  writeCosmicConfigScript = pkgs.writeShellScript "aerospace-write-config" ''
    set -euo pipefail
    export PATH="${lib.makeBinPath [ pkgs.coreutils pkgs.gnugrep pkgs.gnused pkgs.gawk pkgs.glib ]}:$PATH"
    XDG_CFG="''${XDG_CONFIG_HOME:-$HOME/.config}"
    CFG="$XDG_CFG/cosmic"

    "${migrateLegacyConfigScript}"

    ${upsertIniPy}

    write_file() {
      local target="$1"
      local content="$2"
      mkdir -p "$(dirname "$target")"
      if [ -L "$target" ]; then
        rm -f "$target"
      fi
      printf '%s\n' "$content" > "$target"
    }

    seed_file_if_unset() {
      local target="$1"
      local content="$2"
      if [ -f "$target" ] && [ ! -L "$target" ]; then
        local cur
        cur="$(tr -d '[:space:]' < "$target" 2>/dev/null || true)"
        if [ -n "$cur" ] && [ "$cur" != "None" ]; then
          return 0
        fi
      fi
      write_file "$target" "$content"
    }

    # 1. Clean up stale legacy v1 theme directories and dead CosmicTk keys so
    #    COSMIC epoch-1.12.0 reads the canonical v2 schema cleanly.
    rm -rf \
      "$CFG/com.system76.CosmicTheme.Light/v1" \
      "$CFG/com.system76.CosmicTheme.Dark/v1" \
      "$CFG/com.system76.CosmicTheme.Light.Builder/v1" \
      "$CFG/com.system76.CosmicTheme.Dark.Builder/v1" \
      "$CFG/com.system76.CosmicTk/v1/interface_font" \
      "$CFG/com.system76.CosmicTk/v1/icon_theme" \
      "$CFG/com.system76.CosmicPanel.Panel/v1/padding" \
      "$CFG/com.system76.CosmicPanel.Panel/v1/border_radius"

    # Remove any read-only Nix store symlink at gtk.css so cosmic-settings-daemon
    # (apply_theme_global = true) can symlink ~/.config/gtk-4.0/cosmic/{light,dark}.css.
    for css in "$XDG_CFG/gtk-3.0/gtk.css" "$XDG_CFG/gtk-4.0/gtk.css"; do
      if [ -L "$css" ]; then
        target="$(readlink "$css" || true)"
        case "$target" in
          /nix/store/*) rm -f "$css" ;;
        esac
      fi
    done

    # Drop conflicting user fontconfig file (e.g. legacy Home Manager rgba=none/hintfull)
    # so NixOS system fonts.fontconfig (hintslight + rgb + lcddefault) takes effect.
    FC_CONF="$XDG_CFG/fontconfig/fonts.conf"
    if [ -L "$FC_CONF" ]; then
      target="$(readlink "$FC_CONF" || true)"
      case "$target" in
        /nix/store/*) rm -f "$FC_CONF" ;;
      esac
    elif [ -f "$FC_CONF" ] && grep -Eq 'hintfull|<const>none</const>' "$FC_CONF"; then
      rm -f "$FC_CONF"
    fi

    # 2. Install validated epoch-1.12.0 CosmicTheme.{Light,Dark}{,.Builder}/v2 trees
    #    as writable regular files (plasma-manager style — no read-only HM symlinks).
    for ns in \
      com.system76.CosmicTheme.Light \
      com.system76.CosmicTheme.Light.Builder \
      com.system76.CosmicTheme.Dark \
      com.system76.CosmicTheme.Dark.Builder
    do
      mkdir -p "$CFG/$ns/v2"
      for src in "${cosmicThemeV2Src}/$ns/v2"/*; do
        [ -f "$src" ] || continue
        name="$(basename "$src")"
        # Let COSMIC's own Interface density setting manage spacing tokens.
        [ "$name" = "spacing" ] && continue
        dst="$CFG/$ns/v2/$name"
        if [ -L "$dst" ]; then
          rm -f "$dst"
        fi
        install -m 0644 "$src" "$dst"
      done
    done

    # 3. Theme Mode (disable sunset auto_switch), CosmicTk (global theme + suppress duplicate CSD min/max), and native sound theme
    write_file "$CFG/com.system76.CosmicTheme.Mode/v1/auto_switch" 'false'
    write_file "$CFG/com.system76.CosmicTheme.Mode/v1/is_dark" 'false'
    write_file "$CFG/com.system76.CosmicTk/v1/apply_theme_global" 'true'
    write_file "$CFG/com.system76.CosmicTk/v1/show_minimize" 'false'
    write_file "$CFG/com.system76.CosmicTk/v1/show_maximize" 'false'
    ${lib.optionalString cfg.sounds.enable ''
      write_file "$CFG/com.system76.CosmicSettings/v1/sound_theme" '["Windows 7", "cosmic", "freedesktop"]'
    ''}
    mkdir -p "$CFG/com.system76.CosmicSettings/v1"
    for pal_key in accent_palette_light accent_palette_dark; do
      if [ -L "$CFG/com.system76.CosmicSettings/v1/$pal_key" ]; then
        rm -f "$CFG/com.system76.CosmicSettings/v1/$pal_key"
      fi
    done
    install -m 0644 "${accentPaletteLightRon}" "$CFG/com.system76.CosmicSettings/v1/accent_palette_light"
    install -m 0644 "${accentPaletteDarkRon}" "$CFG/com.system76.CosmicSettings/v1/accent_palette_dark"

    # 4. Compositor, Terminal, Superbar Panel, and AeroGlass shader configs
    write_file "$CFG/com.system76.CosmicComp/v1/decoration_preference" 'ServerSide'
    write_file "$CFG/com.system76.CosmicComp/v1/active_hint" 'false'
    write_file "$CFG/com.system76.CosmicComp/v1/cursor_size" 'Some(${toString cfg.cursorSize})'
    seed_file_if_unset "$CFG/com.system76.CosmicComp/v1/edge_snap_threshold" '8'
    seed_file_if_unset "$CFG/com.system76.CosmicNotifications/v1/anchor" 'BottomRight'
    write_file "$CFG/com.system76.CosmicTerm/v1/show_headerbar" 'false'
    write_file "$CFG/com.system76.CosmicTerm/v1/app_theme" 'Dark'
    write_file "$CFG/com.system76.CosmicTerm/v1/opacity" '100'
    seed_file_if_unset "$CFG/com.system76.CosmicTerm/v1/font_name" '"Cascadia Mono"'
    write_file "$CFG/com.system76.CosmicPanel/v1/entries" '["Panel"]'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/name" '"Panel"'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/anchor" 'Bottom'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/anchor_gap" 'false'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/layer" 'Top'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/keyboard_interactivity" 'None'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/size" 'Custom(${toString cfg.panel.height})'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/output" 'All'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/background" 'Light'
    seed_file_if_unset "$CFG/com.system76.CosmicPanel.Panel/v1/plugins_wings" 'Some((["com.aerospace.AeroStart", "com.aerospace.AeroTasks"], ["com.system76.CosmicAppletStatusArea", "com.system76.CosmicAppletNetwork", "com.system76.CosmicAppletAudio", "com.aerospace.AeroClock", "com.aerospace.AeroShowDesktop"]))'
    if [ -f "$CFG/com.system76.CosmicPanel.Panel/v1/plugins_wings" ]; then
      sed -i \
        -e 's/"com.aerospace.AeroNetwork"/"com.system76.CosmicAppletNetwork"/g' \
        -e 's/"com.aerospace.AeroAudio"/"com.system76.CosmicAppletAudio"/g' \
        "$CFG/com.system76.CosmicPanel.Panel/v1/plugins_wings"
    fi
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/size_wings" '${if cfg.panel.smallIcons then "None" else "Some((None, Some(XS)))"}'
    if [ ! -e "$CFG/com.system76.CosmicPanel.Panel/v1/plugins_center" ]; then
      write_file "$CFG/com.system76.CosmicPanel.Panel/v1/plugins_center" 'None'
    fi
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/expand_to_edges" 'true'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/padding_override" 'Some(0)'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/spacing" '2'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/padding_overlap" '0.0'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/border_radius_override" 'Some(0)'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/border_width" '1.0'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/exclusive_zone" 'true'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/autohide" 'Never'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/margin" '0'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/opacity" '0.85'
    write_file "$CFG/com.system76.CosmicPanel.Panel/v1/keep_style_on_maximize" 'true'

    write_file "$CFG/com.aerospace.AeroGlass/v1/enabled" '${lib.boolToString cfg.glass.enabled}'
    write_file "$CFG/com.aerospace.AeroGlass/v1/follow_cosmic_accent" '${lib.boolToString cfg.glass.followCosmicAccent}'
    write_file "$CFG/com.aerospace.AeroGlass/v1/hue" '${toString cfg.glass.hue}'
    write_file "$CFG/com.aerospace.AeroGlass/v1/saturation" '${toString cfg.glass.saturation}'
    write_file "$CFG/com.aerospace.AeroGlass/v1/brightness" '${toString cfg.glass.brightness}'
    write_file "$CFG/com.aerospace.AeroGlass/v1/intensity" '${toString cfg.glass.intensity}'
    write_file "$CFG/com.aerospace.AeroGlass/v1/reflection_intensity" '${toString cfg.glass.reflectionIntensity}'
    write_file "$CFG/com.aerospace.AeroGlass/v1/translate_reflection" '${lib.boolToString cfg.glass.translateReflection}'
    write_file "$CFG/com.aerospace.AeroGlass/v1/enable_corner_glow" '${lib.boolToString cfg.glass.enableCornerGlow}'
    write_file "$CFG/com.aerospace.AeroGlass/v1/opaque_maximized" '${lib.boolToString cfg.glass.opaqueMaximized}'
    write_file "$CFG/com.aerospace.AeroGlass/v1/enable_transparency" 'true'
    write_file "$CFG/com.aerospace.AeroGlass/v1/basic_colorization" 'false'
    write_file "$CFG/com.aerospace.AeroGlass/v1/noise" '0.015'
    write_file "$CFG/com.aerospace.AeroGlass/v1/reflection_path" '"${assetsDir}/reflection.png"'
    write_file "$CFG/com.aerospace.AeroGlass/v1/corner_glow_active_path" '"${assetsDir}/framecornereffect.png"'
    write_file "$CFG/com.aerospace.AeroGlass/v1/corner_glow_inactive_path" '"${assetsDir}/framecornereffect-unfocus.png"'

    # 4b. Seed Win+1..9 taskbar slot shortcuts in com.system76.CosmicSettings.Shortcuts/v1/custom
    #     without overwriting existing user custom bindings.
    SHORTCUTS_CUSTOM="$CFG/com.system76.CosmicSettings.Shortcuts/v1/custom"
    mkdir -p "$(dirname "$SHORTCUTS_CUSTOM")"
    if [ -L "$SHORTCUTS_CUSTOM" ]; then
      rm -f "$SHORTCUTS_CUSTOM"
    fi
    AERO_SLOTS_BLOCK="$(cat <<'AERO_SLOTS_EOF'
    (modifiers: [Super], key: "1", description: Some("Aero Taskbar Slot 1")): Spawn("aero-tasks --activate-slot 1"),
    (modifiers: [Super], key: "2", description: Some("Aero Taskbar Slot 2")): Spawn("aero-tasks --activate-slot 2"),
    (modifiers: [Super], key: "3", description: Some("Aero Taskbar Slot 3")): Spawn("aero-tasks --activate-slot 3"),
    (modifiers: [Super], key: "4", description: Some("Aero Taskbar Slot 4")): Spawn("aero-tasks --activate-slot 4"),
    (modifiers: [Super], key: "5", description: Some("Aero Taskbar Slot 5")): Spawn("aero-tasks --activate-slot 5"),
    (modifiers: [Super], key: "6", description: Some("Aero Taskbar Slot 6")): Spawn("aero-tasks --activate-slot 6"),
    (modifiers: [Super], key: "7", description: Some("Aero Taskbar Slot 7")): Spawn("aero-tasks --activate-slot 7"),
    (modifiers: [Super], key: "8", description: Some("Aero Taskbar Slot 8")): Spawn("aero-tasks --activate-slot 8"),
    (modifiers: [Super], key: "9", description: Some("Aero Taskbar Slot 9")): Spawn("aero-tasks --activate-slot 9"),
AERO_SLOTS_EOF
    )"
    if [ ! -f "$SHORTCUTS_CUSTOM" ] || [ -z "$(tr -d '[:space:]{}' < "$SHORTCUTS_CUSTOM" 2>/dev/null || true)" ]; then
      printf '{\n%s\n}\n' "$AERO_SLOTS_BLOCK" > "$SHORTCUTS_CUSTOM"
    else
      # Strip any prior Aero Taskbar Slot entries and append fresh ones inside the outer `{ ... }` map.
      ${pkgs.gawk}/bin/awk -v slots="$AERO_SLOTS_BLOCK" '
        /Aero Taskbar Slot [1-9]/ { next }
        { lines[++n] = $0 }
        END {
          close_idx = 0
          for (i = n; i >= 1; i--) {
            if (lines[i] ~ /\}[[:space:]]*$/) { close_idx = i; break }
          }
          if (close_idx == 0) {
            print "{"
            print slots
            print "}"
            exit
          }
          # Ensure last non-empty entry before `}` ends with a comma if it is not `{`.
          for (i = close_idx - 1; i >= 1; i--) {
            if (lines[i] ~ /[^[:space:]]/) {
              if (lines[i] !~ /[{,][[:space:]]*$/) {
                sub(/[[:space:]]*$/, ",", lines[i])
              }
              break
            }
          }
          for (i = 1; i < close_idx; i++) print lines[i]
          print slots
          for (i = close_idx; i <= n; i++) print lines[i]
        }
      ' "$SHORTCUTS_CUSTOM" > "$SHORTCUTS_CUSTOM.tmp" && mv "$SHORTCUTS_CUSTOM.tmp" "$SHORTCUTS_CUSTOM"
    fi

    # 4c. Bare Super tap -> Aero Start menu. cosmic-comp binds "(modifiers: [Super])"
    #     (key-less, fires on release only when no other key was pressed) to
    #     System(Launcher), which spawns system_actions.Launcher. Overriding only that
    #     action keeps every Super+<key> combo intact. Other user system_actions are kept.
    SYS_ACTIONS="$CFG/com.system76.CosmicSettings.Shortcuts/v1/system_actions"
    if [ -L "$SYS_ACTIONS" ]; then
      rm -f "$SYS_ACTIONS"
    fi
    if [ ! -f "$SYS_ACTIONS" ] || [ -z "$(tr -d '[:space:]{}' < "$SYS_ACTIONS" 2>/dev/null || true)" ]; then
      printf '{\n    Launcher: "aero-start --toggle",\n}\n' > "$SYS_ACTIONS"
    else
      ${pkgs.gawk}/bin/awk '
        /^[[:space:]]*Launcher[[:space:]]*:/ { next }
        { lines[++n] = $0 }
        END {
          close_idx = 0
          for (i = n; i >= 1; i--) if (lines[i] ~ /\}[[:space:]]*$/) { close_idx = i; break }
          if (close_idx == 0) { print "{"; print "    Launcher: \"aero-start --toggle\","; print "}"; exit }
          for (i = close_idx - 1; i >= 1; i--) {
            if (lines[i] ~ /[^[:space:]]/) {
              if (lines[i] !~ /[{,][[:space:]]*$/) sub(/[[:space:]]*$/, ",", lines[i])
              break
            }
          }
          for (i = 1; i < close_idx; i++) print lines[i]
          print "    Launcher: \"aero-start --toggle\","
          for (i = close_idx; i <= n; i++) print lines[i]
        }
      ' "$SYS_ACTIONS" > "$SYS_ACTIONS.tmp" && mv "$SYS_ACTIONS.tmp" "$SYS_ACTIONS"
    fi

    # 5. Writable Qt6 (weight 400) & Qt5 fallback (weight 50) configs with an opaque
    #    Windows 7 Aero Light QPalette (Win7Aero.conf — never overwritten by COSMIC's
    #    qt56ct exporter once cosmic_qt_version=2) and Win7 Aero QScrollBar QSS.
    ${lib.optionalString cfg.clients.qt.enable ''
      for ct in qt6ct qt5ct; do
        mkdir -p "$XDG_CFG/$ct/colors" "$XDG_CFG/$ct/qss"
        install -m 0644 "${qtWin7PaletteConf}" "$XDG_CFG/$ct/colors/Win7Aero.conf"
        install -m 0644 "${qtScrollbarsQss}" "$XDG_CFG/$ct/qss/win7-aero-scrollbars.qss"
        set_ini_key "$XDG_CFG/$ct/$ct.conf" "Appearance" "cosmic_qt_version" "2"
        set_ini_key "$XDG_CFG/$ct/$ct.conf" "Appearance" "style" "Fusion"
        set_ini_key "$XDG_CFG/$ct/$ct.conf" "Appearance" "custom_palette" "true"
        set_ini_key "$XDG_CFG/$ct/$ct.conf" "Appearance" "color_scheme_path" "$XDG_CFG/$ct/colors/Win7Aero.conf"
        set_ini_key "$XDG_CFG/$ct/$ct.conf" "Appearance" "icon_theme" "Windows 7 Aero"
        set_ini_key "$XDG_CFG/$ct/$ct.conf" "Appearance" "standard_dialogs" "xdgdesktopportal"
        set_ini_key "$XDG_CFG/$ct/$ct.conf" "Appearance" "stylesheets" "$XDG_CFG/$ct/qss/win7-aero-scrollbars.qss"
      done
      set_ini_key "$XDG_CFG/qt6ct/qt6ct.conf" "Fonts" "fixed" '"${qt6ctFontFixed}"'
      set_ini_key "$XDG_CFG/qt6ct/qt6ct.conf" "Fonts" "general" '"${qt6ctFontGeneral}"'
      set_ini_key "$XDG_CFG/qt5ct/qt5ct.conf" "Fonts" "fixed" '"${qt5ctFontFixed}"'
      set_ini_key "$XDG_CFG/qt5ct/qt5ct.conf" "Fonts" "general" '"${qt5ctFontGeneral}"'

      # KDE / Kirigami / QtQuick Controls 2 palette, font, icon, and cursor alignment
      KDEGLOBALS="$XDG_CFG/kdeglobals"
      set_ini_key "$KDEGLOBALS" "General" "ColorScheme" "Win7Aero"
      set_ini_key "$KDEGLOBALS" "General" "Name" "Win7Aero"
      set_ini_key "$KDEGLOBALS" "General" "font" "${qt6ctFontGeneral}"
      set_ini_key "$KDEGLOBALS" "General" "fixed" "${qt6ctFontFixed}"
      set_ini_key "$KDEGLOBALS" "General" "menuFont" "${qt6ctFontGeneral}"
      set_ini_key "$KDEGLOBALS" "General" "toolBarFont" "${qt6ctFontGeneral}"
      set_ini_key "$KDEGLOBALS" "General" "smallestReadableFont" "Segoe UI,8,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"
      set_ini_key "$KDEGLOBALS" "Icons" "Theme" "Windows 7 Aero"
      set_ini_key "$KDEGLOBALS" "KDE" "widgetStyle" "Fusion"
      set_ini_key "$KDEGLOBALS" "KDE" "SingleClick" "false"
      set_ini_key "$KDEGLOBALS" "Mouse" "cursorTheme" "Win7OS-cursors"
      set_ini_key "$KDEGLOBALS" "Mouse" "cursorSize" "${toString cfg.cursorSize}"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "BackgroundNormal" "240,240,240"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "BackgroundAlternate" "235,235,235"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "ForegroundNormal" "0,0,0"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "ForegroundInactive" "131,131,131"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "ForegroundActive" "0,102,204"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "ForegroundLink" "0,102,204"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "ForegroundVisited" "128,0,128"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "ForegroundNegative" "213,79,54"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "ForegroundNeutral" "255,156,0"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "ForegroundPositive" "11,216,44"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "DecorationFocus" "85,134,163"
      set_ini_key "$KDEGLOBALS" "Colors:Window" "DecorationHover" "60,127,177"
      set_ini_key "$KDEGLOBALS" "Colors:View" "BackgroundNormal" "255,255,255"
      set_ini_key "$KDEGLOBALS" "Colors:View" "BackgroundAlternate" "247,247,247"
      set_ini_key "$KDEGLOBALS" "Colors:View" "ForegroundNormal" "0,0,0"
      set_ini_key "$KDEGLOBALS" "Colors:View" "ForegroundInactive" "131,131,131"
      set_ini_key "$KDEGLOBALS" "Colors:View" "ForegroundActive" "0,102,204"
      set_ini_key "$KDEGLOBALS" "Colors:View" "ForegroundLink" "0,102,204"
      set_ini_key "$KDEGLOBALS" "Colors:View" "ForegroundVisited" "128,0,128"
      set_ini_key "$KDEGLOBALS" "Colors:View" "ForegroundNegative" "213,79,54"
      set_ini_key "$KDEGLOBALS" "Colors:View" "ForegroundNeutral" "255,156,0"
      set_ini_key "$KDEGLOBALS" "Colors:View" "ForegroundPositive" "11,216,44"
      set_ini_key "$KDEGLOBALS" "Colors:View" "DecorationFocus" "85,134,163"
      set_ini_key "$KDEGLOBALS" "Colors:View" "DecorationHover" "60,127,177"
      set_ini_key "$KDEGLOBALS" "Colors:Button" "BackgroundNormal" "235,235,235"
      set_ini_key "$KDEGLOBALS" "Colors:Button" "BackgroundAlternate" "242,242,242"
      set_ini_key "$KDEGLOBALS" "Colors:Button" "ForegroundNormal" "34,34,34"
      set_ini_key "$KDEGLOBALS" "Colors:Button" "ForegroundInactive" "131,131,131"
      set_ini_key "$KDEGLOBALS" "Colors:Button" "DecorationFocus" "85,134,163"
      set_ini_key "$KDEGLOBALS" "Colors:Button" "DecorationHover" "60,127,177"
      set_ini_key "$KDEGLOBALS" "Colors:Selection" "BackgroundNormal" "60,127,177"
      set_ini_key "$KDEGLOBALS" "Colors:Selection" "BackgroundAlternate" "190,230,253"
      set_ini_key "$KDEGLOBALS" "Colors:Selection" "ForegroundNormal" "255,255,255"
      set_ini_key "$KDEGLOBALS" "Colors:Selection" "ForegroundInactive" "0,0,0"
      set_ini_key "$KDEGLOBALS" "Colors:Selection" "DecorationFocus" "85,134,163"
      set_ini_key "$KDEGLOBALS" "Colors:Selection" "DecorationHover" "190,230,253"
      set_ini_key "$KDEGLOBALS" "Colors:Tooltip" "BackgroundNormal" "245,245,245"
      set_ini_key "$KDEGLOBALS" "Colors:Tooltip" "BackgroundAlternate" "235,235,235"
      set_ini_key "$KDEGLOBALS" "Colors:Tooltip" "ForegroundNormal" "0,0,0"
      set_ini_key "$KDEGLOBALS" "Colors:Header" "BackgroundNormal" "241,244,250"
      set_ini_key "$KDEGLOBALS" "Colors:Header" "BackgroundAlternate" "230,234,246"
      set_ini_key "$KDEGLOBALS" "Colors:Header" "ForegroundNormal" "0,0,0"

    ''}

    # 5b. Writable GTK3 & GTK4 settings.ini (right-only min/max/close for exempted CSD browsers
    #     like Chrome/Brave while cosmic-comp enforces SSD on other GTK apps) and idempotent
    #     Win7 scrollbar + Aero CSD browser glass CSS injection.
    ${lib.optionalString cfg.clients.gtk.enable ''
      for gtkdir in gtk-3.0 gtk-4.0; do
        set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-theme-name" "Win7Aero"
        set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-icon-theme-name" "Windows 7 Aero"
        set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-cursor-theme-name" "Win7OS-cursors"
        set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-cursor-theme-size" "${toString cfg.cursorSize}"
        set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-application-prefer-dark-theme" "0"
        set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-dialogs-use-header" "0"
        if [ "$gtkdir" = "gtk-4.0" ]; then
          # No browser uses GTK4; suppress GtkWindowControls natively under Aero SSD.
          set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-decoration-layout" ""
        else
          set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-decoration-layout" ":minimize,maximize,close"
        fi
        set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-overlay-scrolling" "0"
        ${lib.optionalString cfg.sounds.enable ''
          set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-sound-theme-name" "Windows 7"
          set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-enable-event-sounds" "1"
        ''}
        set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-xft-antialias" "1"
        set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-xft-hinting" "1"
        set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-xft-hintstyle" "hintslight"
        set_ini_key "$XDG_CFG/$gtkdir/settings.ini" "Settings" "gtk-xft-rgba" "${cfg.fonts.subpixelOrder}"
      done
      # Minimal GTK2 rc (Win7 Aero Light colors, font, icons, cursors) so GTK2 stragglers
      # (e.g. GIMP 2.10, HexChat) do not fall back to raw Raleigh grey.
      GTK2_RC_CONTENT="$(cat <<'GTK2_RC_EOF'
# Generated by COSMIC Aerospace (Win7 Aero Light minimal GTK2 fallback)
gtk-font-name = "Segoe UI 9"
gtk-icon-theme-name = "Windows 7 Aero"
gtk-cursor-theme-name = "Win7OS-cursors"
gtk-cursor-theme-size = ${toString cfg.cursorSize}
gtk-xft-antialias = 1
gtk-xft-hinting = 1
gtk-xft-hintstyle = "hintslight"
gtk-xft-rgba = "${cfg.fonts.subpixelOrder}"

style "win7-aero-default" {
  bg[NORMAL]        = "#f0f0f0"
  bg[PRELIGHT]      = "#eaf6fd"
  bg[ACTIVE]        = "#c4e5f6"
  bg[SELECTED]      = "#3c7fb1"
  bg[INSENSITIVE]   = "#f0f0f0"

  base[NORMAL]      = "#ffffff"
  base[PRELIGHT]    = "#eaf6fd"
  base[ACTIVE]      = "#cbe8f6"
  base[SELECTED]    = "#3c7fb1"
  base[INSENSITIVE] = "#f0f0f0"

  fg[NORMAL]        = "#000000"
  fg[PRELIGHT]      = "#000000"
  fg[ACTIVE]        = "#000000"
  fg[SELECTED]      = "#ffffff"
  fg[INSENSITIVE]   = "#838383"

  text[NORMAL]      = "#000000"
  text[PRELIGHT]    = "#000000"
  text[ACTIVE]      = "#000000"
  text[SELECTED]    = "#ffffff"
  text[INSENSITIVE] = "#838383"
}

class "GtkWidget" style "win7-aero-default"
GTK2_RC_EOF
)"
      write_file "$XDG_CFG/gtk-2.0/gtkrc" "$GTK2_RC_CONTENT"
      write_file "$HOME/.gtkrc-2.0" "$GTK2_RC_CONTENT"
      # Aero GTK3/GTK4 widget styling lives in the Win7Aero named theme (PRIORITY_THEME=200)
      # so apps with their own PRIORITY_APPLICATION=600 dark themes (e.g. GIMP 3.0.8) are never
      # clobbered by PRIORITY_USER=800 rules in ~/.config/gtk-3.0/gtk.css. Strip any legacy blocks.
      for css_target in \
        "$XDG_CFG/gtk-4.0/cosmic/light.css" \
        "$XDG_CFG/gtk-4.0/cosmic/dark.css" \
        "$XDG_CFG/gtk-3.0/cosmic/light.css" \
        "$XDG_CFG/gtk-3.0/cosmic/dark.css" \
        "$XDG_CFG/gtk-3.0/gtk.css" \
        "$XDG_CFG/gtk-4.0/gtk.css"
      do
        if [ -f "$css_target" ]; then
          real_target="$(readlink -f "$css_target" 2>/dev/null || printf '%s' "$css_target")"
          if grep -qE 'AERO-WIN7-(SCROLLBARS|CSD-GLASS|CSD-NATIVE|GTK4-SSD)' "$real_target"; then
            ${pkgs.gawk}/bin/awk '
              /\/\* AERO-WIN7-CSD-GLASS \*\// { skip_csd = 1; next }
              /\/\* END AERO-WIN7-CSD-GLASS \*\// { skip_csd = 0; next }
              /\/\* AERO-WIN7-SCROLLBARS \*\// { skip_sb = 1; next }
              /\/\* END AERO-WIN7-SCROLLBARS \*\// { skip_sb = 0; next }
              /\/\* AERO-WIN7-CSD-NATIVE \*\// { skip_nat = 1; next }
              /\/\* END AERO-WIN7-CSD-NATIVE \*\// { skip_nat = 0; next }
              /\/\* AERO-WIN7-GTK4-SSD \*\// { skip_g4 = 1; next }
              /\/\* END AERO-WIN7-GTK4-SSD \*\// { skip_g4 = 0; next }
              !skip_csd && !skip_sb && !skip_nat && !skip_g4 { print }
            ' "$real_target" > "$real_target.tmp"
            mv "$real_target.tmp" "$real_target"
          fi
        fi
      done
      # Chromium-only CSD glass (Sections 1 & 2) + non-Chromium GTK3 titlebutton suppression
      # (Section 4) must sit at PRIORITY_USER=800 to beat COSMIC's cosmic/{light,dark}.css and
      # app themes (e.g. GIMP 3) without touching app colours.
      mkdir -p "$XDG_CFG/gtk-3.0"
      [ -e "$XDG_CFG/gtk-3.0/gtk.css" ] || : > "$XDG_CFG/gtk-3.0/gtk.css"
      for css_target in \
        "$XDG_CFG/gtk-3.0/gtk.css" \
        "$XDG_CFG/gtk-3.0/cosmic/light.css" \
        "$XDG_CFG/gtk-3.0/cosmic/dark.css"
      do
        [ -f "$css_target" ] || continue
        real_target="$(readlink -f "$css_target" 2>/dev/null || printf '%s' "$css_target")"
        [ -w "$real_target" ] || continue
        grep -q 'AERO-WIN7-CSD-GLASS' "$real_target" && continue
        printf '\n' >> "$real_target"
        cat "${gtkCsdGlassCss}" >> "$real_target"
      done
      # GTK4 / libadwaita SSD: hide duplicate windowcontrols & collapse default-decoration
      # at PRIORITY_USER=800 while preserving toolbar widgets and dark themes.
      mkdir -p "$XDG_CFG/gtk-4.0"
      [ -e "$XDG_CFG/gtk-4.0/gtk.css" ] || : > "$XDG_CFG/gtk-4.0/gtk.css"
      for css_target in \
        "$XDG_CFG/gtk-4.0/gtk.css" \
        "$XDG_CFG/gtk-4.0/cosmic/light.css" \
        "$XDG_CFG/gtk-4.0/cosmic/dark.css"
      do
        [ -f "$css_target" ] || continue
        real_target="$(readlink -f "$css_target" 2>/dev/null || printf '%s' "$css_target")"
        [ -w "$real_target" ] || continue
        grep -q 'AERO-WIN7-GTK4-SSD' "$real_target" && continue
        printf '\n' >> "$real_target"
        cat "${gtk4AeroSsdCss}" >> "$real_target"
      done
    ''}

    # 5c. Deploy Firefox Aero Glass CSD userChrome.css into each existing Firefox profile.
    ${lib.optionalString (cfg.clients.firefox.enable or true) ''
      if [ -d "$HOME/.mozilla/firefox" ]; then
        for ff_prof in "$HOME/.mozilla/firefox"/*.default*; do
          [ -d "$ff_prof" ] || continue
          mkdir -p "$ff_prof/chrome"
          ff_uc="$ff_prof/chrome/userChrome.css"
          if [ -f "$ff_uc" ] && grep -q 'AERO-WIN7-FIREFOX' "$ff_uc"; then
            ${pkgs.gawk}/bin/awk '
              /\/\* AERO-WIN7-FIREFOX \*\// { skip = 1; next }
              /\/\* END AERO-WIN7-FIREFOX \*\// { skip = 0; next }
              !skip { print }
            ' "$ff_uc" > "$ff_uc.tmp"
            mv "$ff_uc.tmp" "$ff_uc"
          fi
          printf '\n' >> "$ff_uc"
          cat "${firefoxUserChromeCss}" >> "$ff_uc"
          chmod 0644 "$ff_uc"
        done
      fi
    ''}

    # 6. Seed GNOME GSettings point sizes, icons, light scheme, Win7 right-only button layout, and sounds.
    if command -v gsettings >/dev/null 2>&1; then
      gsettings set org.gnome.desktop.interface font-name "Segoe UI 9" 2>/dev/null || true
      gsettings set org.gnome.desktop.interface monospace-font-name "Cascadia Mono 10" 2>/dev/null || true
      gsettings set org.gnome.desktop.interface icon-theme "Windows 7 Aero" 2>/dev/null || true
      gsettings set org.gnome.desktop.interface cursor-theme "Win7OS-cursors" 2>/dev/null || true
      gsettings set org.gnome.desktop.interface cursor-size ${toString cfg.cursorSize} 2>/dev/null || true
      gsettings set org.gnome.desktop.interface color-scheme "prefer-light" 2>/dev/null || true
      gsettings set org.gnome.desktop.wm.preferences button-layout ":minimize,maximize,close" 2>/dev/null || true
      ${lib.optionalString cfg.clients.gtk.enable ''
        gsettings set org.gnome.desktop.interface gtk-theme "Win7Aero" 2>/dev/null || true
      ''}
      ${lib.optionalString cfg.sounds.enable ''
        gsettings set org.gnome.desktop.sound theme-name "Windows 7" 2>/dev/null || true
        gsettings set org.gnome.desktop.sound event-sounds true 2>/dev/null || true
      ''}
    fi
  '';
  # Post-login Qt & GTK restore hook:
  # cosmic-settings-daemon calls Theme::reset_exports() on logout (removing
  # cosmic_qt_version and icon_theme) and rewrites icon_theme=breeze + CosmicLight.conf
  # plus gtk-4.0/cosmic/light.css on login. Wait until cosmic_qt_version=2 appears
  # (timeout 30s) before restoring Win7Aero.conf palette, Windows 7 Aero icons, QSS
  # scrollbars, and GTK3/GTK4 Win7 scrollbars.
  qtIconRestoreScript = pkgs.writeShellScript "aerospace-qt-icon-restore" ''
    set -euo pipefail
    export PATH="${lib.makeBinPath [ pkgs.coreutils pkgs.gnugrep pkgs.gnused pkgs.gawk ]}:$PATH"
    XDG_CFG="''${XDG_CONFIG_HOME:-$HOME/.config}"
    QT6_CONF="$XDG_CFG/qt6ct/qt6ct.conf"
    QT5_CONF="$XDG_CFG/qt5ct/qt5ct.conf"
    ${upsertIniPy}

    for _ in $(seq 1 60); do
      if [ -f "$QT6_CONF" ] && grep -q '^cosmic_qt_version=2$' "$QT6_CONF"; then
        break
      fi
      sleep 0.5
    done

    for ct in qt6ct qt5ct; do
      conf="$XDG_CFG/$ct/$ct.conf"
      mkdir -p "$XDG_CFG/$ct/colors" "$XDG_CFG/$ct/qss"
      install -m 0644 "${qtWin7PaletteConf}" "$XDG_CFG/$ct/colors/Win7Aero.conf"
      install -m 0644 "${qtScrollbarsQss}" "$XDG_CFG/$ct/qss/win7-aero-scrollbars.qss"
      if [ -f "$conf" ]; then
        set_ini_key "$conf" "Appearance" "cosmic_qt_version" "2"
        set_ini_key "$conf" "Appearance" "style" "Fusion"
        set_ini_key "$conf" "Appearance" "custom_palette" "true"
        set_ini_key "$conf" "Appearance" "color_scheme_path" "$XDG_CFG/$ct/colors/Win7Aero.conf"
        set_ini_key "$conf" "Appearance" "icon_theme" "Windows 7 Aero"
        set_ini_key "$conf" "Appearance" "stylesheets" "$XDG_CFG/$ct/qss/win7-aero-scrollbars.qss"
      fi
    done

    for css_target in \
      "$XDG_CFG/gtk-4.0/cosmic/light.css" \
      "$XDG_CFG/gtk-4.0/cosmic/dark.css" \
      "$XDG_CFG/gtk-3.0/cosmic/light.css" \
      "$XDG_CFG/gtk-3.0/cosmic/dark.css" \
      "$XDG_CFG/gtk-3.0/gtk.css" \
      "$XDG_CFG/gtk-4.0/gtk.css"
    do
      if [ -f "$css_target" ]; then
        real_target="$(readlink -f "$css_target" 2>/dev/null || printf '%s' "$css_target")"
        if grep -qE 'AERO-WIN7-(SCROLLBARS|CSD-GLASS|CSD-NATIVE|GTK4-SSD)' "$real_target"; then
          ${pkgs.gawk}/bin/awk '
            /\/\* AERO-WIN7-CSD-GLASS \*\// { skip_csd = 1; next }
            /\/\* END AERO-WIN7-CSD-GLASS \*\// { skip_csd = 0; next }
            /\/\* AERO-WIN7-SCROLLBARS \*\// { skip_sb = 1; next }
            /\/\* END AERO-WIN7-SCROLLBARS \*\// { skip_sb = 0; next }
            /\/\* AERO-WIN7-CSD-NATIVE \*\// { skip_nat = 1; next }
            /\/\* END AERO-WIN7-CSD-NATIVE \*\// { skip_nat = 0; next }
            /\/\* AERO-WIN7-GTK4-SSD \*\// { skip_g4 = 1; next }
            /\/\* END AERO-WIN7-GTK4-SSD \*\// { skip_g4 = 0; next }
            !skip_csd && !skip_sb && !skip_nat && !skip_g4 { print }
          ' "$real_target" > "$real_target.tmp"
          mv "$real_target.tmp" "$real_target"
        fi
      fi
    done
    # Chromium-only CSD glass (Sections 1 & 2) + non-Chromium GTK3 titlebutton suppression
    # (Section 4) must sit at PRIORITY_USER=800 to beat COSMIC's cosmic/{light,dark}.css and
    # app themes (e.g. GIMP 3) without touching app colours.
    mkdir -p "$XDG_CFG/gtk-3.0"
    [ -e "$XDG_CFG/gtk-3.0/gtk.css" ] || : > "$XDG_CFG/gtk-3.0/gtk.css"
    for css_target in \
      "$XDG_CFG/gtk-3.0/gtk.css" \
      "$XDG_CFG/gtk-3.0/cosmic/light.css" \
      "$XDG_CFG/gtk-3.0/cosmic/dark.css"
    do
      [ -f "$css_target" ] || continue
      real_target="$(readlink -f "$css_target" 2>/dev/null || printf '%s' "$css_target")"
      [ -w "$real_target" ] || continue
      grep -q 'AERO-WIN7-CSD-GLASS' "$real_target" && continue
      printf '\n' >> "$real_target"
      cat "${gtkCsdGlassCss}" >> "$real_target"
    done
    # GTK4 / libadwaita SSD: hide duplicate windowcontrols & collapse default-decoration
    # at PRIORITY_USER=800 while preserving toolbar widgets and dark themes.
    mkdir -p "$XDG_CFG/gtk-4.0"
    [ -e "$XDG_CFG/gtk-4.0/gtk.css" ] || : > "$XDG_CFG/gtk-4.0/gtk.css"
    for css_target in \
      "$XDG_CFG/gtk-4.0/gtk.css" \
      "$XDG_CFG/gtk-4.0/cosmic/light.css" \
      "$XDG_CFG/gtk-4.0/cosmic/dark.css"
    do
      [ -f "$css_target" ] || continue
      real_target="$(readlink -f "$css_target" 2>/dev/null || printf '%s' "$css_target")"
      [ -w "$real_target" ] || continue
      grep -q 'AERO-WIN7-GTK4-SSD' "$real_target" && continue
      printf '\n' >> "$real_target"
      cat "${gtk4AeroSsdCss}" >> "$real_target"
    done
  '';

  # Minimal zero-RAM session login/logout sound hook for the two lifecycle events
  # COSMIC epoch-1.12.0 does not fire natively.
  playSessionSoundScript = pkgs.writeShellScript "aerospace-play-sound" ''
    set -euo pipefail
    export PATH="${lib.makeBinPath [ pkgs.coreutils pkgs.libcanberra-gtk3 pkgs.pipewire ]}:$PATH"
    EVENT="''${1:-desktop-login}"
    THEME="Windows 7"
    if command -v canberra-gtk-play >/dev/null 2>&1; then
      if XDG_SOUND_THEME="$THEME" canberra-gtk-play --id "$EVENT" --description "COSMIC Aerospace" >/dev/null 2>&1; then
        exit 0
      fi
    fi
    if command -v pw-play >/dev/null 2>&1; then
      for ext in oga ogg wav; do
        CANDIDATE="${atpSoundsDir}/$THEME/stereo/$EVENT.$ext"
        if [ -f "$CANDIDATE" ]; then
          pw-play --media-role=Notification "$CANDIDATE" >/dev/null 2>&1 || true
          exit 0
        fi
      done
    fi
  '';
  # Lightweight greeter config seeder for the cosmic-greeter system user.
  # Keeps cosmic-greeter aligned with COSMIC Aerospace's CosmicTheme/v2 palette,
  # Segoe UI / Cascadia Mono fonts, Windows 7 Aero icon theme, and cursor size
  # without forking cosmic-greeter or colliding with cosmic-settings defaults.
  writeGreeterConfigScript = pkgs.writeShellScript "aerospace-write-greeter-config" ''
    set -euo pipefail
    export PATH="${lib.makeBinPath [ pkgs.coreutils ]}:$PATH"
    XDG_CFG="''${XDG_CONFIG_HOME:-$HOME/.config}"
    CFG="$XDG_CFG/cosmic"

    "${migrateLegacyConfigScript}"

    write_file() {
      local target="$1"
      local content="$2"
      mkdir -p "$(dirname "$target")"
      if [ -L "$target" ]; then
        rm -f "$target"
      fi
      printf '%s\n' "$content" > "$target"
    }

    for ns in \
      com.system76.CosmicTheme.Light \
      com.system76.CosmicTheme.Light.Builder \
      com.system76.CosmicTheme.Dark \
      com.system76.CosmicTheme.Dark.Builder
    do
      mkdir -p "$CFG/$ns/v2"
      for src in "${cosmicThemeV2Src}/$ns/v2"/*; do
        [ -f "$src" ] || continue
        name="$(basename "$src")"
        [ "$name" = "spacing" ] && continue
        dst="$CFG/$ns/v2/$name"
        if [ -L "$dst" ]; then
          rm -f "$dst"
        fi
        install -m 0644 "$src" "$dst"
      done
    done

    write_file "$CFG/com.system76.CosmicTheme.Mode/v1/auto_switch" 'false'
    write_file "$CFG/com.system76.CosmicTheme.Mode/v1/is_dark" 'false'
    mkdir -p "$CFG/com.system76.CosmicSettings/v1"
    install -m 0644 "${accentPaletteLightRon}" "$CFG/com.system76.CosmicSettings/v1/accent_palette_light"
    install -m 0644 "${accentPaletteDarkRon}" "$CFG/com.system76.CosmicSettings/v1/accent_palette_dark"
    write_file "$CFG/com.system76.CosmicComp/v1/active_hint" 'false'
    write_file "$CFG/com.system76.CosmicComp/v1/cursor_size" 'Some(${toString cfg.cursorSize})'
  '';
in
{
  inherit
    cosmicThemeV2Src
    migrateLegacyConfigScript
    writeCosmicConfigScript
    writeGreeterConfigScript
    qtIconRestoreScript
    playSessionSoundScript
    ;
}
