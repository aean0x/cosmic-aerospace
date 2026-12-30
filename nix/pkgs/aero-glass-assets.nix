{ lib, stdenvNoCC, fetchFromGitLab, adw-gtk3, python3 }:

let
  common = import ../lib/common.nix;
  kwinSrc = fetchFromGitLab {
    domain = "gitgud.io"; owner = "aeroshell"; repo = "aeroshell-kwin-components";
    rev = "4a28963f1f751e93350e86e2b5bf1afb5380fcd6";
    hash = "sha256-KqqYOZxzxpN8nj0uMw28vEJI8phw3sO/we3rGZG5Edk="; forceFetchGit = true;
  };
  atpSrc = common.aerothemeplasmaSrc fetchFromGitLab;
  captionsSrc = common.assetPath "captions" "aerospace-captions-v2";
  captionGlowSrc = common.assetPath "caption-glow" "aerospace-caption-glow";
  orbsSrc = common.assetPath "orbs" "aerospace-orbs";
  shadersSrc = common.assetPath "shaders" "aerospace-shaders";
  userFrameSrc = common.assetPath "start-user-frame.png" "aerospace-start-user-frame.png";
  configSrc = common.configSrc;
in
stdenvNoCC.mkDerivation {
  pname = "aerospace-glass-assets";
  version = "1.0.0";
  dontUnpack = true;
  dontFixup = true;
  installPhase = ''
    runHook preInstall
    mkdir -p "$out/share/aerospace"/{captions,orbs,shaders} "$out/share/themes/Win7Aero"/gtk-{3,4}.0
    cp "${captionsSrc}"/*.png "$out/share/aerospace/captions/"
    cp "${captionGlowSrc}"/*.png "$out/share/aerospace/"
    cp "${orbsSrc}"/*.png "$out/share/aerospace/orbs/"
    cp "${shadersSrc}"/*.frag "$out/share/aerospace/shaders/"
    for f in reflection.png framecornereffect.png framecornereffect-unfocus.png; do
      cp "${kwinSrc}/effects_cpp/kde-effects-aeroglassblur/src/$f" "$out/share/aerospace/$f"
    done
    cp "${atpSrc}/plasma/plasmoids/io.gitgud.wackyideas.win7showdesktop/contents/ui/svgs/showdesktop.svg" "$out/share/aerospace/showdesktop.svg"
    cp "${userFrameSrc}" "$out/share/aerospace/start-user-frame.png"
    ${python3}/bin/python3 "${configSrc}/render-assets.py" --captions-dir "$out/share/aerospace/captions" --out "$out/share/aerospace"
    cat > "$out/share/themes/${common.themeNames.gtk}/index.theme" <<'EOF'
[Desktop Entry]
Type=X-GNOME-Metatheme
Name=${common.themeNames.gtk}
Comment=Windows 7 Aero Light theme built on adw-gtk3 (preserves app dark themes like GIMP 3)
Encoding=UTF-8

[X-GNOME-Metatheme]
GtkTheme=${common.themeNames.gtk}
IconTheme=${common.themeNames.icon}
CursorTheme=${common.themeNames.cursor}
EOF
    {
      printf '@import url("file://${adw-gtk3}/share/themes/adw-gtk3/gtk-3.0/gtk.css");\n\n'
      cat "$out/share/aerospace/gtk-aero-scrollbars.css"
      printf '\n'
      cat "$out/share/aerospace/gtk3-aero-palette.css"
      printf '\n'
      cat "$out/share/aerospace/gtk-aero-csd-native.css"
    } > "$out/share/themes/Win7Aero/gtk-3.0/gtk.css"
    {
      printf '@import url("file://${adw-gtk3}/share/themes/adw-gtk3-dark/gtk-3.0/gtk.css");\n\n'
      cat "$out/share/aerospace/gtk3-aero-palette-dark.css"
      printf '\n'
      cat "$out/share/aerospace/gtk-aero-csd-native.css"
    } > "$out/share/themes/Win7Aero/gtk-3.0/gtk-dark.css"
    {
      printf '@import url("file://${adw-gtk3}/share/themes/adw-gtk3/gtk-4.0/gtk.css");\n\n'
      cat "$out/share/aerospace/gtk-aero-scrollbars.css"
      printf '\n'
      cat "$out/share/aerospace/gtk4-aero-ssd.css"
    } > "$out/share/themes/Win7Aero/gtk-4.0/gtk.css"
    printf '@import url("file://${adw-gtk3}/share/themes/adw-gtk3-dark/gtk-4.0/gtk.css");\n' > "$out/share/themes/Win7Aero/gtk-4.0/gtk-dark.css"
    runHook postInstall
  '';
  meta = {
    description = "Aero glass reflection, corner glow, Show Desktop, Start menu user frame, and Evolved Aero orb/caption assets";
    license = lib.licenses.agpl3Only;
    platforms = lib.platforms.linux;
  };
}
