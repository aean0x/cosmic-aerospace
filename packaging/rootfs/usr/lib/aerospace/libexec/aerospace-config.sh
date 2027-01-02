#!/bin/bash
# Portable COSMIC Aerospace user configuration, mirroring nix/lib/cosmic-config-writer.nix.
# Writes only into the session-private $HOME/.config/aerospace by default and records
# any changes outside it so `restore` returns the user to the pre-install state.
set -euo pipefail

ASSETS="${AEROSPACE_ASSETS_DIR:-/usr/share/aerospace}"
LIBEXEC="${AEROSPACE_LIBEXEC_DIR:-/usr/lib/aerospace/libexec}"
SOUNDS="${AEROSPACE_SOUNDS_DIR:-/usr/share/sounds}"
SYS_SHARE="${AEROSPACE_SYS_SHARE:-/usr/share}"
STATE="${AEROSPACE_STATE_DIR:-$HOME/.local/state/aerospace}"
XDG_CFG="${XDG_CONFIG_HOME:-$HOME/.config/aerospace}"
export XDG_CONFIG_HOME="$XDG_CFG"
CFG="$XDG_CFG/cosmic"
AWK="awk"
SED="sed"

record_path() {
  local path="$1" safe
  safe=$(printf '%s' "$path" | tr -c 'A-Za-z0-9._-' '_')
  mkdir -p "$STATE/backup/recorded" "$STATE/backup/keys" "$STATE/backup/orig"
  if [ ! -e "$STATE/backup/recorded/$safe" ]; then
    printf '%s\n' "$path" >"$STATE/backup/keys/$safe"
    if [ -e "$path" ] || [ -L "$path" ]; then
      cp -a "$path" "$STATE/backup/orig/$safe"
      printf 'exists\n' >"$STATE/backup/recorded/$safe"
    else
      printf 'absent\n' >"$STATE/backup/recorded/$safe"
    fi
  fi
}

restore_user_state() {
  local rec safe path state
  [ -d "$STATE/backup/recorded" ] || return 0
  for rec in "$STATE/backup/recorded"/*; do
    [ -f "$rec" ] || continue
    safe=$(basename "$rec")
    [ -f "$STATE/backup/keys/$safe" ] || continue
    path=$(cat "$STATE/backup/keys/$safe")
    state=$(cat "$rec")
    rm -rf "$path"
    if [ "$state" = exists ] && [ -e "$STATE/backup/orig/$safe" ]; then
      mkdir -p "$(dirname "$path")"
      cp -a "$STATE/backup/orig/$safe" "$path"
    fi
  done
  rm -rf "$STATE/backup"
  # Remove now-empty Aerospace state directories.
  rmdir "$STATE" 2>/dev/null || true
  rmdir "$(dirname "$STATE")" 2>/dev/null || true
}

write_file() {
  mkdir -p "$(dirname "$1")"
  [ ! -L "$1" ] || rm -f "$1"
  printf '%s\n' "$2" >"$1"
}

seed_file_if_unset() {
  if [ -f "$1" ] && [ ! -L "$1" ]; then
    local cur
    cur="$(tr -d '[:space:]' <"$1" 2>/dev/null || true)"
    if [ -n "$cur" ] && [ "$cur" != None ]; then return 0; fi
  fi
  write_file "$1" "$2"
}

install_theme_v2() {
  local ns src name dst
  for ns in com.system76.CosmicTheme.{Light,Dark}{,.Builder}; do
    mkdir -p "$CFG/$ns/v2"
    for src in "$ASSETS/cosmic-theme/$ns/v2"/*; do
      [ -f "$src" ] || continue
      name="$(basename "$src")"
      [ "$name" = spacing ] && continue
      dst="$CFG/$ns/v2/$name"
      [ ! -L "$dst" ] || rm -f "$dst"
      install -m 0644 "$src" "$dst"
    done
  done
}

install_accent_palettes() {
  mkdir -p "$CFG/com.system76.CosmicSettings/v1"
  for k in accent_palette_light accent_palette_dark; do
    [ ! -L "$CFG/com.system76.CosmicSettings/v1/$k" ] || rm -f "$CFG/com.system76.CosmicSettings/v1/$k"
    install -m 0644 "$ASSETS/cosmic-settings/$k" "$CFG/com.system76.CosmicSettings/v1/$k"
  done
}

set_ini_key() {
  local file="$1" sec="[$2]" k="$3" v="$4"
  mkdir -p "$(dirname "$file")"
  [ ! -L "$file" ] || rm -f "$file"
  touch "$file"
  "$AWK" -v sec="$sec" -v k="$k" -v v="$v" '
    BEGIN{in_s=0;done=0;found=0}
    /^\[.*\]$/{if(in_s&&!done){print k "=" v;done=1} in_s=($0==sec);if(in_s)found=1;print;next}
    {if(in_s&&index($0,k "=")==1){if(!done){print k "=" v;done=1} next} print}
    END{if(!found){if(NR>0)print "";print sec;print k "=" v} else if(in_s&&!done)print k "=" v}
  ' "$file" >"$file.tmp" && mv "$file.tmp" "$file"
}

upsert_ron_map() {
  local file="$1" re="$2" blk="$3"
  mkdir -p "$(dirname "$file")"
  [ ! -L "$file" ] || rm -f "$file"
  if [ ! -f "$file" ] || [ -z "$(tr -d '[:space:]{}' <"$file" 2>/dev/null || true)" ]; then
    printf '{\n%s\n}\n' "$blk" >"$file"
  else
    "$AWK" -v re="$re" -v blk="$blk" '
      $0~re{next}{lines[++n]=$0}
      END{ci=0;for(i=n;i>=1;i--)if(lines[i]~/\}[[:space:]]*$/){ci=i;break}
        if(ci==0){print "{";print blk;print "}";exit}
        for(i=ci-1;i>=1;i--)if(lines[i]~/[^[:space:]]/){if(lines[i]!~/[{,][[:space:]]*$/)sub(/[[:space:]]*$/,",",lines[i]);break}
        for(i=1;i<ci;i++)print lines[i];print blk;for(i=ci;i<=n;i++)print lines[i]}
    ' "$file" >"$file.tmp" && mv "$file.tmp" "$file"
  fi
}

sh_sync_gtk_css() {
  local t rt gtk4_live
  for t in "$XDG_CFG"/gtk-{3,4}.0/cosmic/{light,dark}.css "$XDG_CFG"/gtk-{3,4}.0/gtk.css; do
    [ -f "$t" ] || continue
    rt="$(readlink -f "$t" 2>/dev/null || printf '%s' "$t")"
    if grep -qE 'AERO-WIN7-(CSD-GLASS|SCROLLBARS|CSD-NATIVE|GTK4-SSD|GTK4-FALLBACK|GTK3-PALETTE)' "$rt"; then
      "$AWK" '/\/\* AERO-WIN7-(CSD-GLASS|SCROLLBARS|CSD-NATIVE|GTK4-SSD|GTK4-FALLBACK|GTK3-PALETTE) \*\//{s=1;next}/\/\* END AERO-WIN7-(CSD-GLASS|SCROLLBARS|CSD-NATIVE|GTK4-SSD|GTK4-FALLBACK|GTK3-PALETTE) \*\//{s=0;next}!s' "$rt" >"$rt.tmp" && mv "$rt.tmp" "$rt"
    fi
  done
  # If apply_theme_global is on and gtk-4.0/gtk.css is a broken link or empty after stripping
  # Aero blocks, link it to COSMIC's live theme export so GTK 4 apps inherit live COSMIC tokens.
  if grep -q true "$CFG/com.system76.CosmicTk/v1/apply_theme_global" 2>/dev/null; then
    gtk4_live="$XDG_CFG/gtk-4.0/cosmic/light.css"
    if grep -q true "$CFG/com.system76.CosmicTheme.Mode/v1/is_dark" 2>/dev/null; then
      gtk4_live="$XDG_CFG/gtk-4.0/cosmic/dark.css"
    fi
    if [ -f "$gtk4_live" ]; then
      if [ -L "$XDG_CFG/gtk-4.0/gtk.css" ] && [ ! -e "$XDG_CFG/gtk-4.0/gtk.css" ]; then
        ln -sfn "$gtk4_live" "$XDG_CFG/gtk-4.0/gtk.css"
      elif [ ! -L "$XDG_CFG/gtk-4.0/gtk.css" ] && { [ ! -e "$XDG_CFG/gtk-4.0/gtk.css" ] || ! grep -q '[^[:space:]]' "$XDG_CFG/gtk-4.0/gtk.css"; }; then
        ln -sfn "$gtk4_live" "$XDG_CFG/gtk-4.0/gtk.css"
      fi
    fi
  fi
  inject_css() {
    mkdir -p "$XDG_CFG/$1"
    [ -e "$XDG_CFG/$1/gtk.css" ] || : >"$XDG_CFG/$1/gtk.css"
    for t in "$XDG_CFG/$1/gtk.css" "$XDG_CFG/$1/cosmic/light.css" "$XDG_CFG/$1/cosmic/dark.css"; do
      [ -f "$t" ] || continue
      rt="$(readlink -f "$t" 2>/dev/null || printf '%s' "$t")"
      if [ -w "$rt" ] && ! grep -qF "/* $2 */" "$rt"; then
        printf '\n' >>"$rt"
        cat "$3" >>"$rt"
      fi
    done
  }
  # Plain GTK 4 Default-theme apps do not define @window_bg_color / @view_bg_color /
  # @card_bg_color / @window_fg_color; ensure any gtk-4.0 target without COSMIC's live
  # export header gets the CosmicTheme/v2 fallback tokens ahead of AERO-WIN7-GTK4-SSD.
  mkdir -p "$XDG_CFG/gtk-4.0"
  [ -e "$XDG_CFG/gtk-4.0/gtk.css" ] || : >"$XDG_CFG/gtk-4.0/gtk.css"
  for t in "$XDG_CFG/gtk-4.0/gtk.css" "$XDG_CFG/gtk-4.0/cosmic/light.css" "$XDG_CFG/gtk-4.0/cosmic/dark.css"; do
    [ -f "$t" ] || continue
    rt="$(readlink -f "$t" 2>/dev/null || printf '%s' "$t")"
    if [ -w "$rt" ] && ! grep -qE '^[[:space:]]*@define-color[[:space:]]+window_bg_color\b' "$rt"; then
      printf '\n' >>"$rt"
      cat "$ASSETS/gtk4-cosmic-fallback.css" >>"$rt"
    fi
  done
  # GTK 3 palette lives inside Win7Aero (PRIORITY_THEME=200); the strip loop above
  # purges any legacy AERO-WIN7-GTK3-PALETTE block from user GTK CSS.
  inject_css gtk-3.0 AERO-WIN7-CSD-GLASS "$ASSETS/gtk-aero-csd-glass.css"
  inject_css gtk-4.0 AERO-WIN7-GTK4-SSD "$ASSETS/gtk4-aero-ssd.css"
}

sh_sync_qt_appearance() {
  local req_ex="${1:-false}" CFG_QT="$XDG_CFG/cosmic" qt_mode=light qt_accent qt_tmp ct conf grp vals
  qt_accent="$CFG_QT/com.system76.CosmicTheme.Light/v2/accent"
  if grep -q true "$CFG_QT/com.system76.CosmicTheme.Mode/v1/is_dark" 2>/dev/null; then
    qt_mode=dark
    qt_accent="$CFG_QT/com.system76.CosmicTheme.Dark/v2/accent"
  fi
  qt_tmp="$(mktemp -d)"
  "$AWK" -f "$LIBEXEC/qt-aero-accent.awk" "$qt_accent" "$qt_mode" "$ASSETS/qt-aero-scrollbars.qss" "$qt_tmp/palette.conf" "$qt_tmp/global.qss" "$ASSETS/qt-aero-global.qss"
  install_changed() { if [ -f "$2" ] && cmp -s "$1" "$2"; then return 0; fi; install -m 0644 "$1" "$2"; }
  for ct in qt6ct qt5ct; do
    conf="$XDG_CFG/$ct/$ct.conf"
    mkdir -p "$XDG_CFG/$ct/colors" "$XDG_CFG/$ct/qss"
    install_changed "$qt_tmp/palette.conf" "$XDG_CFG/$ct/colors/Win7Aero.conf"
    install_changed "$qt_tmp/global.qss" "$XDG_CFG/$ct/qss/win7-aero.qss"
    if [ "$req_ex" = true ]; then [ -f "$conf" ] || continue; fi
    set_ini_key "$conf" Appearance cosmic_qt_version 2
    set_ini_key "$conf" Appearance style Fusion
    set_ini_key "$conf" Appearance custom_palette true
    set_ini_key "$conf" Appearance color_scheme_path "$XDG_CFG/$ct/colors/Win7Aero.conf"
    set_ini_key "$conf" Appearance icon_theme "Windows 7 Aero"
    [ "$req_ex" = true ] || set_ini_key "$conf" Appearance standard_dialogs xdgdesktopportal
    set_ini_key "$conf" Appearance stylesheets "$XDG_CFG/$ct/qss/win7-aero.qss"
  done
  rm -rf "$qt_tmp"
}

write_config() {
  record_path "$XDG_CFG"
  mkdir -p "$CFG"
  install_theme_v2
  install_accent_palettes

  seed_file_if_unset "$CFG/com.system76.CosmicTheme.Mode/v1/auto_switch" 'false'
  seed_file_if_unset "$CFG/com.system76.CosmicTheme.Mode/v1/is_dark" 'false'
  write_file "$CFG/com.system76.CosmicTk/v1/apply_theme_global" 'true'
  write_file "$CFG/com.system76.CosmicTk/v1/show_minimize" 'false'
  write_file "$CFG/com.system76.CosmicTk/v1/show_maximize" 'false'
  write_file "$CFG/com.system76.CosmicComp/v1/decoration_preference" 'ServerSide'
  write_file "$CFG/com.system76.CosmicComp/v1/active_hint" 'false'
  write_file "$CFG/com.system76.CosmicComp/v1/cursor_size" 'Some(24)'
  write_file "$CFG/com.system76.CosmicTerm/v1/show_headerbar" 'false'
  write_file "$CFG/com.system76.CosmicTerm/v1/app_theme" 'Dark'
  write_file "$CFG/com.system76.CosmicTerm/v1/opacity" '100'
  write_file "$CFG/com.system76.CosmicPanel/v1/entries" '["Panel"]'
  write_file "$CFG/com.system76.CosmicPanel.Panel/v1/name" '"Panel"'
  write_file "$CFG/com.system76.CosmicPanel.Panel/v1/anchor" 'Bottom'
  write_file "$CFG/com.system76.CosmicPanel.Panel/v1/anchor_gap" 'false'
  write_file "$CFG/com.system76.CosmicPanel.Panel/v1/layer" 'Top'
  write_file "$CFG/com.system76.CosmicPanel.Panel/v1/keyboard_interactivity" 'None'
  write_file "$CFG/com.system76.CosmicPanel.Panel/v1/size" 'Custom(40)'
  write_file "$CFG/com.system76.CosmicPanel.Panel/v1/output" 'All'
  write_file "$CFG/com.system76.CosmicPanel.Panel/v1/background" 'ThemeDefault'
  write_file "$CFG/com.system76.CosmicPanel.Panel/v1/size_wings" 'Some((None, Some(XS)))'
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
  write_file "$CFG/com.system76.CosmicSettings/v1/sound_theme" '["Windows 7", "cosmic", "freedesktop"]'

  local ag="$CFG/com.aerospace.AeroGlass/v1"
  write_file "$ag/enabled" 'true'
  write_file "$ag/follow_cosmic_accent" 'true'
  write_file "$ag/hue" '210.0'
  write_file "$ag/saturation" '54.0'
  write_file "$ag/brightness" '98.8'
  write_file "$ag/intensity" '67'
  write_file "$ag/reflection_intensity" '50'
  write_file "$ag/translate_reflection" 'true'
  write_file "$ag/enable_corner_glow" 'true'
  write_file "$ag/opaque_maximized" 'false'
  write_file "$ag/enable_transparency" 'true'
  write_file "$ag/basic_colorization" 'false'
  write_file "$ag/noise" '0.015'
  write_file "$ag/reflection_path" "\"$ASSETS/reflection.png\""
  write_file "$ag/corner_glow_active_path" "\"$ASSETS/framecornereffect.png\""
  write_file "$ag/corner_glow_inactive_path" "\"$ASSETS/framecornereffect-unfocus.png\""
  write_file "$ag/csd_glass_app_ids" '["brave-browser", "brave-browser-beta", "brave-browser-nightly", "com.brave.browser", "io.github.ungoogled_software.ungoogled_chromium", "org.chromium.chromium", "com.google.chrome", "com.vivaldi.vivaldi", "com.microsoft.edge", "vivaldi", "vivaldi-stable", "microsoft-edge", "microsoft-edge-beta", "microsoft-edge-dev", "chromium", "chromium-browser", "google-chrome", "google-chrome-beta", "google-chrome-unstable", "firefox", "firefox-esr", "firefox-beta", "firefox-nightly", "firefox-devedition", "org.mozilla.firefox", "librewolf", "floorp", "zen", "zen-browser", "io.winspace.development", "io.winspace.development.native"]'
  write_file "$ag/flyout_edge_margin" '8'

  seed_file_if_unset "$CFG/com.system76.CosmicComp/v1/edge_snap_threshold" '8'
  seed_file_if_unset "$CFG/com.system76.CosmicNotifications/v1/anchor" 'BottomRight'
  seed_file_if_unset "$CFG/com.system76.CosmicTerm/v1/font_name" '"Cascadia Mono"'
  seed_file_if_unset "$CFG/com.system76.CosmicPanel.Panel/v1/plugins_wings" 'Some((["com.aerospace.AeroStart", "com.aerospace.AeroTasks"], ["com.aerospace.AeroWorkspaces", "com.system76.CosmicAppletStatusArea", "com.system76.CosmicAppletBluetooth", "com.system76.CosmicAppletNetwork", "com.system76.CosmicAppletAudio", "com.system76.CosmicAppletBattery", "com.system76.CosmicAppletTiling", "com.aerospace.AeroClipboard", "com.aerospace.AeroClock", "com.aerospace.AeroShowDesktop"]))'
  seed_file_if_unset "$CFG/com.system76.CosmicPanel.Panel/v1/plugins_center" 'None'

  local WINGS="$CFG/com.system76.CosmicPanel.Panel/v1/plugins_wings"
  "$SED" -i -e 's/, *"com.aerospace.AeroWorkspaces"//g' -e 's/"com.aerospace.AeroWorkspaces", *//g' -e 's/"com.aerospace.AeroWorkspaces"//g' "$WINGS"
  "$SED" -i -e 's/\], *\[/], ["com.aerospace.AeroWorkspaces", /' -e 's/\], *\["com.aerospace.AeroWorkspaces", \]/], ["com.aerospace.AeroWorkspaces"]/' "$WINGS"

  # Notifications live in AeroClock; drop the stock notification applet from existing panels.
  "$SED" -i -e 's/, *"com.system76.CosmicAppletNotifications"//g' -e 's/"com.system76.CosmicAppletNotifications", *//g' -e 's/"com.system76.CosmicAppletNotifications"//g' "$WINGS"

  local qs_mark="$XDG_CFG/aerospace/.quick_settings_seeded"
  if [ -f "$WINGS" ] && [ ! -e "$qs_mark" ]; then
    local prev=com.system76.CosmicAppletStatusArea app
    for app in com.system76.CosmicAppletBluetooth com.system76.CosmicAppletBattery com.system76.CosmicAppletTiling; do
      if ! grep -q "\"$app\"" "$WINGS"; then
        if grep -q "\"$prev\"" "$WINGS"; then
          "$SED" -i "s/\"$prev\"/\"$prev\", \"$app\"/" "$WINGS"
        else
          "$SED" -i 's/\], *\[/], ["'"$app"'", /' "$WINGS"
        fi
      fi
      prev="$app"
    done
    mkdir -p "$(dirname "$qs_mark")"; : >"$qs_mark"
  fi
  if ! grep -q '"com.aerospace.AeroClipboard"' "$WINGS"; then
    "$SED" -i -e 's/"com.aerospace.AeroClock"/"com.aerospace.AeroClipboard", "com.aerospace.AeroClock"/' "$WINGS"
  fi

  local slots=""
  local n
  for n in 1 2 3 4 5 6 7 8 9; do
    slots+="    (modifiers: [Super], key: \"$n\", description: Some(\"Aero Taskbar Slot $n\")): Spawn(\"aero-tasks --activate-slot $n\"),"$'\n'
  done
  upsert_ron_map "$CFG/com.system76.CosmicSettings.Shortcuts/v1/custom" 'Aero Taskbar Slot [1-9]' "${slots%$'\n'}"
  upsert_ron_map "$CFG/com.system76.CosmicSettings.Shortcuts/v1/system_actions" '^[[:space:]]*Launcher[[:space:]]*:' '    Launcher: "aero-start --toggle",'
  upsert_ron_map "$CFG/com.system76.CosmicSettings.Shortcuts/v1/system_actions" '^[[:space:]]*WindowSwitcher(Previous)?[[:space:]]*:' '    WindowSwitcher: "aero-alttab --next",
    WindowSwitcherPrevious: "aero-alttab --prev",'

  sh_sync_qt_appearance false
  set_ini_key "$XDG_CFG/qt6ct/qt6ct.conf" Fonts fixed '"Cascadia Mono,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"'
  set_ini_key "$XDG_CFG/qt6ct/qt6ct.conf" Fonts general '"Segoe UI,9,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"'
  set_ini_key "$XDG_CFG/qt5ct/qt5ct.conf" Fonts fixed '"Cascadia Mono,10,-1,5,50,0,0,0,0,0"'
  set_ini_key "$XDG_CFG/qt5ct/qt5ct.conf" Fonts general '"Segoe UI,9,-1,5,50,0,0,0,0,0"'

  set_ini_key "$XDG_CFG/gtk-3.0/settings.ini" Settings gtk-theme-name Win7Aero
  set_ini_key "$XDG_CFG/gtk-3.0/settings.ini" Settings gtk-icon-theme-name "Windows 7 Aero"
  set_ini_key "$XDG_CFG/gtk-3.0/settings.ini" Settings gtk-cursor-theme-name Win7OS-cursors
  set_ini_key "$XDG_CFG/gtk-3.0/settings.ini" Settings gtk-cursor-theme-size 24
  set_ini_key "$XDG_CFG/gtk-3.0/settings.ini" Settings gtk-decoration-layout ":minimize,maximize,close"
  set_ini_key "$XDG_CFG/gtk-3.0/settings.ini" Settings gtk-overlay-scrolling 0
  set_ini_key "$XDG_CFG/gtk-3.0/settings.ini" Settings gtk-sound-theme-name "Windows 7"
  set_ini_key "$XDG_CFG/gtk-3.0/settings.ini" Settings gtk-enable-event-sounds 1
  set_ini_key "$XDG_CFG/gtk-3.0/settings.ini" Settings gtk-xft-hintstyle hintslight
  set_ini_key "$XDG_CFG/gtk-3.0/settings.ini" Settings gtk-xft-rgba rgb
  set_ini_key "$XDG_CFG/gtk-4.0/settings.ini" Settings gtk-theme-name Win7Aero
  set_ini_key "$XDG_CFG/gtk-4.0/settings.ini" Settings gtk-icon-theme-name "Windows 7 Aero"
  set_ini_key "$XDG_CFG/gtk-4.0/settings.ini" Settings gtk-cursor-theme-name Win7OS-cursors
  set_ini_key "$XDG_CFG/gtk-4.0/settings.ini" Settings gtk-decoration-layout ""
  sh_sync_gtk_css

  if command -v gsettings >/dev/null 2>&1; then
    for pair in "interface:font-name:Segoe UI 9" "interface:monospace-font-name:Cascadia Mono 10" "interface:icon-theme:Windows 7 Aero" "interface:cursor-theme:Win7OS-cursors" "interface:color-scheme:prefer-light" "interface:gtk-theme:Win7Aero" "sound:theme-name:Windows 7"; do
      s="${pair%%:*}"; r="${pair#*:}"
      gsettings set "org.gnome.desktop.$s" "${r%%:*}" "${r#*:}" 2>/dev/null || true
    done
    gsettings set org.gnome.desktop.interface cursor-size 24 2>/dev/null || true
    gsettings set org.gnome.desktop.sound event-sounds true 2>/dev/null || true
  fi
  write_default_file_manager
  write_openxplorer_settings
  : >"$XDG_CFG/aerospace-seeded-v25"
}

write_default_file_manager() {
  local desired="io.winspace.Development.desktop" key file cur
  local keys="inode/directory inode/mount-point x-scheme-handler/smb application/zip application/x-zip application/x-zip-compressed"
  local openxplorer_exec="/usr/lib/aerospace/bin/openxplorer-native"
  mime_first_value() {
    "$AWK" -v k="$2" '
      /^\[/ { sec=$0 }
      sec=="[Default Applications]" && index($0, k "=")==1 {
        v=substr($0, length(k)+2); split(v, a, ";")
        gsub(/^[[:space:]]+|[[:space:]]+$/, "", a[1]); print a[1]; exit
      }
    ' "$1"
  }
  sync_mimeapps() {
    local file="$1"
    mkdir -p "$(dirname "$file")"
    [ ! -L "$file" ] || rm -f "$file"
    touch "$file"
    for key in $keys; do
      cur="$(mime_first_value "$file" "$key")"
      case "$cur" in
        ""|com.system76.CosmicFiles.desktop|"$desired")
          set_ini_key "$file" "Default Applications" "$key" "$desired" ;;
      esac
    done
  }
  sync_mimeapps "$XDG_CFG/cosmic-mimeapps.list"
  sync_mimeapps "$XDG_CFG/mimeapps.list"
  seed_managed_reveal_file() {
    local path="$1" kind="$2" dir tmp
    [ ! -L "$path" ] || return 0
    if [ -e "$path" ]; then
      if grep -qF '# Managed by Winspace: file-manager-integration v1' "$path" 2>/dev/null && grep -qF '/usr/bin/winspace --filemanager-service' "$path" 2>/dev/null; then
        :
      else
        return 0
      fi
    fi
    dir="$(dirname "$path")"; mkdir -p "$dir"
    tmp="$(mktemp "$dir/.aerospace-reveal.XXXXXX")"
    case "$kind" in
      service)
        printf '%s\n' \
          '# Managed by Winspace: file-manager-integration v1' \
          '[D-BUS Service]' \
          'Name=org.freedesktop.FileManager1' \
          "Exec=$openxplorer_exec --filemanager-service" > "$tmp" ;;
      autostart)
        printf '%s\n' \
          '# Managed by Winspace: file-manager-integration v1' \
          '[Desktop Entry]' \
          'Type=Application' \
          'Name=Winspace Show in Folder integration' \
          'Comment=Handle explicit file-reveal requests without opening a window at login' \
          "Exec=$openxplorer_exec --filemanager-service" \
          'Icon=io.winspace.Development' \
          'NoDisplay=true' \
          'X-GNOME-Autostart-enabled=true' > "$tmp" ;;
    esac
    chmod 600 "$tmp"
    mv -f "$tmp" "$path"
  }
  if [ ! -f "$XDG_CFG/aerospace-openxplorer-v2" ]; then
    local xdg_data="${XDG_DATA_HOME:-$HOME/.local/share}"
    seed_managed_reveal_file "$xdg_data/dbus-1/services/org.freedesktop.FileManager1.service" service
    seed_managed_reveal_file "$XDG_CFG/autostart/io.winspace.FileManager1.desktop" autostart
    : >"$XDG_CFG/aerospace-openxplorer-v2"
  fi
}

write_openxplorer_settings() {
  command -v python3 >/dev/null 2>&1 || return 0
  local cfg="$XDG_CFG/winspace" file="$XDG_CFG/winspace/settings.json"
  [ -d "$cfg" ] || mkdir -m 700 "$cfg"
  if [ -L "$file" ] || [ -L "$cfg/settings.lock" ]; then return 0; fi
  python3 - "$cfg" "$file" <<'PY'
import fcntl, json, os, sys, tempfile
cfg, path = sys.argv[1], sys.argv[2]
defaults = {
    "contextMenu": "win10",
    "classicMenuChosen": True,
    "nameColumnWindowsWidth": True,
    "allowLinuxNameCharacters": True,
    "desktopFont": True,
    "linuxFileManagerCommands": True,
}
with open(os.path.join(cfg, "settings.lock"), "a+", encoding="utf-8") as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    if os.path.exists(path) and os.path.getsize(path) > 0:
        with open(path, "r", encoding="utf-8") as f:
            try:
                data = json.load(f)
            except Exception:
                print(f"aerospace: {path} is not valid JSON; leaving it unchanged", file=sys.stderr)
                sys.exit(0)
        if not isinstance(data, dict) or ("preferences" in data and not isinstance(data["preferences"], dict)):
            print(f"aerospace: {path} is not a valid settings object; leaving it unchanged", file=sys.stderr)
            sys.exit(0)
        prefs = data.get("preferences") or {}
        if not (set(defaults) - set(prefs)):
            sys.exit(0)
        data["preferences"] = {**defaults, **prefs}
    else:
        data = {"version": 2, "pins": [], "shares": [], "hiddenQuick": [], "quickOrder": [], "recent": [], "preferences": defaults}
    fd, tmp = tempfile.mkstemp(prefix=".settings.", dir=cfg)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(data, f, indent=2)
            f.write("\n")
        os.chmod(tmp, 0o600)
        os.replace(tmp, path)
    except Exception:
        if os.path.exists(tmp):
            os.unlink(tmp)
        raise
PY
}

seed_openxplorer() {
  write_default_file_manager
  write_openxplorer_settings
}

qt_icon_restore() {
  local i conf="$XDG_CFG/qt6ct/qt6ct.conf"
  for i in $(seq 1 60); do
    if [ -f "$conf" ] && grep -q '^cosmic_qt_version=2$' "$conf"; then break; fi
    sleep 0.5
  done
  sh_sync_qt_appearance true
  sh_sync_gtk_css
}

deref_store_links() {
  local root="$1" link target
  while IFS= read -r -d '' link; do
    target="$(readlink -f "$link")" || { echo "aerospace: broken symlink: $link" >&2; exit 1; }
    rm -f "$link"
    cp -RL --no-preserve=mode "$target" "$link"
  done < <(find "$root" -type l -lname '/nix/store/*' -print0)
  if find "$root" -type l -lname '/nix/store/*' -print -quit | grep -q .; then
    echo "aerospace: /nix/store symlink remains under $root" >&2
    exit 1
  fi
}

flatpak_theme() {
  local XDG_DATA="$HOME/.local/share" theme_dst="$HOME/.local/share/themes/Win7Aero"
  record_path "$theme_dst"
  record_path "$XDG_DATA/icons/Windows 7 Aero"
  record_path "$XDG_DATA/icons/Win7OS-cursors"
  record_path "$XDG_DATA/fonts/aerospace"
  record_path "$HOME/.local/share/flatpak/overrides/global"
  local stamp="distro v2 $(cksum "$SYS_SHARE/themes/Win7Aero/gtk-3.0/gtk.css" "$SYS_SHARE/themes/Win7Aero/gtk-3.0/gtk-dark.css" "$SYS_SHARE/themes/Win7Aero/gtk-4.0/gtk.css" 2>/dev/null | tr '\n' ';')"
  if [ ! -d "$theme_dst" ] || [ "$(cat "$theme_dst/.aerospace-theme-stamp" 2>/dev/null || true)" != "$stamp" ]; then
    rm -rf "$theme_dst"
    mkdir -p "$theme_dst/assets"
    cp -R --no-dereference --no-preserve=mode "$SYS_SHARE/themes/Win7Aero/." "$theme_dst/"
    cp -R --no-dereference --no-preserve=mode "$ASSETS/adw-gtk3/adw-gtk3" "$ASSETS/adw-gtk3/adw-gtk3-dark" "$theme_dst/assets/"
    cp -R --no-dereference --no-preserve=mode "$ASSETS/captions" "$theme_dst/assets/"
    printf '%s\n' "$stamp" >"$theme_dst/.aerospace-theme-stamp"
  fi
  deref_store_links "$theme_dst"
  "$SED" -i -E "s|file:///nix/store/[^/]*/share/themes/|file://$theme_dst/assets/|g; s|file:///nix/store/[^/]*/share/aerospace/captions/|file://$theme_dst/assets/captions/|g" "$theme_dst"/gtk-3.0/gtk*.css "$theme_dst"/gtk-4.0/gtk*.css
  local icons_dst="$XDG_DATA/icons"
  if [ ! -d "$icons_dst/Windows 7 Aero" ] || [ ! -d "$icons_dst/Win7OS-cursors" ]; then
    mkdir -p "$icons_dst"
    rm -rf "$icons_dst/Windows 7 Aero" "$icons_dst/Win7OS-cursors"
    cp -R --no-dereference --no-preserve=mode "$SYS_SHARE/icons/Windows 7 Aero" "$SYS_SHARE/icons/Win7OS-cursors" "$icons_dst/"
  fi
  deref_store_links "$icons_dst/Windows 7 Aero"
  deref_store_links "$icons_dst/Win7OS-cursors"
  local fonts_dst="$XDG_DATA/fonts/aerospace"
  if [ ! -d "$fonts_dst" ]; then
    mkdir -p "$XDG_DATA/fonts"
    rm -rf "$fonts_dst"
    cp -R --no-dereference --no-preserve=mode "$SYS_SHARE/fonts/truetype/aerospace" "$fonts_dst"
  fi
  deref_store_links "$fonts_dst"
  mkdir -p "$XDG_CFG/fontconfig/conf.d"
  install -m 0644 "$ASSETS/fontconfig/99-aerospace.conf" "$XDG_CFG/fontconfig/conf.d/99-aerospace.conf"
  if command -v flatpak >/dev/null 2>&1; then
    flatpak override --user --filesystem=xdg-data/icons:ro \
      --env=XCURSOR_THEME=Win7OS-cursors --env=XCURSOR_SIZE=24 \
      --filesystem=xdg-config/gtk-3.0:ro --filesystem=xdg-config/gtk-4.0:ro \
      --filesystem=xdg-data/themes:ro --filesystem=xdg-config/qt5ct:ro \
      --filesystem=xdg-config/qt6ct:ro --filesystem=xdg-config/fontconfig:ro \
      --filesystem=xdg-data/fonts:ro >/dev/null || true
    flatpak override --user --unset-env=GTK_THEME >/dev/null || true
  fi
}

play_sound() {
  local event="${1:-desktop-login}" theme="Windows 7" ext c
  if command -v canberra-gtk-play >/dev/null 2>&1 && XDG_SOUND_THEME="$theme" canberra-gtk-play --id "$event" --description "COSMIC Aerospace" >/dev/null 2>&1; then
    exit 0
  fi
  if command -v pw-play >/dev/null 2>&1; then
    for ext in oga ogg wav; do
      c="$SOUNDS/$theme/stereo/$event.$ext"
      if [ -f "$c" ]; then pw-play --media-role=Notification "$c" >/dev/null 2>&1 || true; exit 0; fi
    done
  fi
}


sync_identity_dconf() {
  command -v dconf >/dev/null 2>&1 || return 0
  local ident="/usr/lib/aerospace/share/aero-identity.env"
  [ -f "$ident" ] || return 0
  # Values come from assets/config/aero-identity.json via packaging/build.py.
  AERO_GTK_THEME=; AERO_ICON_THEME=; AERO_CURSOR_THEME=; AERO_CURSOR_SIZE=; AERO_FONT_NAME=
  . "$ident"
  sync_db() {
    local db="$1" profile cur
    profile="$(mktemp)"
    printf 'user-db:%s\n' "$db" > "$profile"
    sync_key() {
      cur="$(DCONF_PROFILE="$profile" dconf read "$1" || true)"
      if [ "$cur" != "$2" ]; then
        DCONF_PROFILE="$profile" dconf write "$1" "$2" || true
      fi
    }
    sync_key /org/gnome/desktop/interface/gtk-theme "'$AERO_GTK_THEME'"
    sync_key /org/gnome/desktop/interface/icon-theme "'$AERO_ICON_THEME'"
    sync_key /org/gnome/desktop/interface/cursor-theme "'$AERO_CURSOR_THEME'"
    sync_key /org/gnome/desktop/interface/cursor-size "$AERO_CURSOR_SIZE"
    sync_key /org/gnome/desktop/interface/font-name "'$AERO_FONT_NAME'"
    rm -f "$profile"
  }
  sync_db user
  sync_db cosmic
}

case "${1:-}" in
  write) write_config ;;
  seed-openxplorer) seed_openxplorer ;;
  sync-identity-dconf) sync_identity_dconf ;;
  qt-icon-restore) qt_icon_restore ;;
  flatpak-theme) flatpak_theme ;;
  play-sound) shift; play_sound "${1:-desktop-login}" ;;
  restore) restore_user_state ;;
  *) echo "usage: aerospace-config.sh write|seed-openxplorer|sync-identity-dconf|qt-icon-restore|flatpak-theme|play-sound <event>|restore" >&2; exit 2 ;;
esac
