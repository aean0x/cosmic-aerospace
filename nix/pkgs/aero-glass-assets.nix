{ lib, stdenvNoCC, fetchFromGitLab, adw-gtk3 }:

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
  userFrameSrc = common.assetPath "start-user-frame.png" "aerospace-start-user-frame.png";
  css = common.cssAssets;
in
stdenvNoCC.mkDerivation {
  pname = "aerospace-glass-assets";
  version = "1.0.0";
  dontUnpack = true;
  dontFixup = true;
  installPhase = ''
    runHook preInstall
    mkdir -p "$out/share/aerospace"/{captions,orbs} "$out/share/themes/Win7Aero"/gtk-{3,4}.0
    cp "${captionsSrc}"/*.png "$out/share/aerospace/captions/"
    cp "${captionGlowSrc}"/*.png "$out/share/aerospace/"
    cp "${orbsSrc}"/*.png "$out/share/aerospace/orbs/"
    for f in reflection.png framecornereffect.png framecornereffect-unfocus.png; do
      cp "${kwinSrc}/effects_cpp/kde-effects-aeroglassblur/src/$f" "$out/share/aerospace/$f"
    done
    cp "${atpSrc}/plasma/plasmoids/io.gitgud.wackyideas.win7showdesktop/contents/ui/svgs/showdesktop.svg" "$out/share/aerospace/showdesktop.svg"
    cp "${userFrameSrc}" "$out/share/aerospace/start-user-frame.png"
    substitute "${css.gtkCsdGlass}" "$out/share/aerospace/gtk-aero-csd-glass.css" --replace-fail "@AERO_CAPTIONS_DIR@" "$out/share/aerospace/captions"
    substitute "${css.gtk4AeroSsd}" "$out/share/aerospace/gtk4-aero-ssd.css" --replace-fail "@AERO_CAPTIONS_DIR@" "$out/share/aerospace/captions"
    substitute "${css.firefoxUserChrome}" "$out/share/aerospace/firefox-aero-userChrome.css" --replace-fail "@AERO_CAPTIONS_DIR@" "$out/share/aerospace/captions"
    cat > "$out/share/themes/Win7Aero/index.theme" <<'EOF'
[Desktop Entry]
Type=X-GNOME-Metatheme
Name=Win7Aero
Comment=Windows 7 Aero Light theme built on adw-gtk3 (preserves app dark themes like GIMP 3)
Encoding=UTF-8

[X-GNOME-Metatheme]
GtkTheme=Win7Aero
IconTheme=Windows 7 Aero
CursorTheme=Win7OS-cursors
EOF
    for pair in "gtk-3.0:${css.gtkCsdNative}" "gtk-4.0:${css.gtk4AeroSsd}"; do
      gd="''${pair%%:*}"; extra="''${pair#*:}"
      { printf '@import url("file://${adw-gtk3}/share/themes/adw-gtk3/%s/gtk.css");\n\n' "$gd"; cat "${css.gtkScrollbars}"; printf '\n'; cat "$extra"; } > "$out/share/themes/Win7Aero/$gd/gtk.css"
      printf '@import url("file://${adw-gtk3}/share/themes/adw-gtk3-dark/%s/gtk.css");\n' "$gd" > "$out/share/themes/Win7Aero/$gd/gtk-dark.css"
    done
    substituteInPlace "$out/share/themes/Win7Aero/gtk-4.0/gtk.css" --replace-fail "@AERO_CAPTIONS_DIR@" "$out/share/aerospace/captions"
    runHook postInstall
  '';
  meta = {
    description = "Aero glass reflection, corner glow, Show Desktop, Start menu user frame, and Evolved Aero orb/caption assets";
    license = lib.licenses.agpl3Only;
    platforms = lib.platforms.linux;
  };
}
