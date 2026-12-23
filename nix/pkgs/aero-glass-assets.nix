{
  lib,
  stdenvNoCC,
  fetchFromGitLab,
  adw-gtk3,
}:

let
  aeroshell-kwin-repo = fetchFromGitLab {
    domain = "gitgud.io";
    owner = "aeroshell";
    repo = "aeroshell-kwin-components";
    rev = "4a28963f1f751e93350e86e2b5bf1afb5380fcd6";
    hash = "sha256-KqqYOZxzxpN8nj0uMw28vEJI8phw3sO/we3rGZG5Edk=";
    forceFetchGit = true;
  };

  aerothemeplasma-repo = fetchFromGitLab {
    domain = "gitgud.io";
    owner = "aeroshell";
    repo = "atp/aerothemeplasma";
    rev = "f51ca15f4668a81d908505b422e5d560f35fe241";
    hash = "sha256-VqJVWRNbapfkCDsJGFx0NAuy3A0W34XXnam7HbMHIiU=";
    forceFetchGit = true;
  };

  captionsSrc = builtins.path {
    path = ../../assets/captions;
    name = "aerospace-captions-v2";
  };
  orbsSrc = builtins.path {
    path = ../../assets/orbs;
    name = "aerospace-orbs";
  };
  startUserFrameSrc = builtins.path {
    path = ../../assets/start-user-frame.png;
    name = "aerospace-start-user-frame.png";
  };
  gtkScrollbarsCss = builtins.path {
    path = ../../assets/config/gtk-aero-scrollbars.css;
    name = "aerospace-gtk-scrollbars.css";
  };
  gtkCsdGlassCss = builtins.path {
    path = ../../assets/config/gtk-aero-csd-glass.css;
    name = "aerospace-gtk-csd-glass.css";
  };
  gtkCsdNativeCss = builtins.path {
    path = ../../assets/config/gtk-aero-csd-native.css;
    name = "aerospace-gtk-csd-native.css";
  };
  gtk4AeroSsdCss = builtins.path {
    path = ../../assets/config/gtk4-aero-ssd.css;
    name = "aerospace-gtk4-aero-ssd.css";
  };
  firefoxUserChromeCss = builtins.path {
    path = ../../assets/config/firefox-aero-userChrome.css;
    name = "aerospace-firefox-userChrome.css";
  };
in
stdenvNoCC.mkDerivation {
  pname = "aerospace-glass-assets";
  version = "1.0.0";

  dontUnpack = true;
  dontFixup = true;

  installPhase = ''
    runHook preInstall
    mkdir -p "$out/share/aerospace/captions" "$out/share/aerospace/orbs"
    cp "${captionsSrc}"/*.png "$out/share/aerospace/captions/"
    cp "${orbsSrc}"/*.png "$out/share/aerospace/orbs/"

    cp "${aeroshell-kwin-repo}/effects_cpp/kde-effects-aeroglassblur/src/reflection.png" \
      "$out/share/aerospace/reflection.png"
    cp "${aeroshell-kwin-repo}/effects_cpp/kde-effects-aeroglassblur/src/framecornereffect.png" \
      "$out/share/aerospace/framecornereffect.png"
    cp "${aeroshell-kwin-repo}/effects_cpp/kde-effects-aeroglassblur/src/framecornereffect-unfocus.png" \
      "$out/share/aerospace/framecornereffect-unfocus.png"

    cp "${aerothemeplasma-repo}/plasma/plasmoids/io.gitgud.wackyideas.win7showdesktop/contents/ui/svgs/showdesktop.svg" \
      "$out/share/aerospace/showdesktop.svg"
    cp "${startUserFrameSrc}" \
      "$out/share/aerospace/start-user-frame.png"
    substitute "${gtkCsdGlassCss}" "$out/share/aerospace/gtk-aero-csd-glass.css" \
      --replace-fail "@AERO_CAPTIONS_DIR@" "$out/share/aerospace/captions"
    cp "${gtk4AeroSsdCss}" "$out/share/aerospace/gtk4-aero-ssd.css"
    substitute "${firefoxUserChromeCss}" "$out/share/aerospace/firefox-aero-userChrome.css" \
      --replace-fail "@AERO_CAPTIONS_DIR@" "$out/share/aerospace/captions"

    # Proper GTK3/GTK4 named theme (PRIORITY_THEME = 200) so apps with their own
    # PRIORITY_APPLICATION (600) dark themes like GIMP 3.0.8 are never clobbered.
    mkdir -p "$out/share/themes/Win7Aero/gtk-3.0" "$out/share/themes/Win7Aero/gtk-4.0"
    cat > "$out/share/themes/Win7Aero/index.theme" <<'THEMEEOF'
[Desktop Entry]
Type=X-GNOME-Metatheme
Name=Win7Aero
Comment=Windows 7 Aero Light theme built on adw-gtk3 (preserves app dark themes like GIMP 3)
Encoding=UTF-8

[X-GNOME-Metatheme]
GtkTheme=Win7Aero
IconTheme=Windows 7 Aero
CursorTheme=Win7OS-cursors
THEMEEOF

    {
      printf '@import url("file://${adw-gtk3}/share/themes/adw-gtk3/gtk-3.0/gtk.css");

'
      cat "${gtkScrollbarsCss}"
      printf '
'
      cat "${gtkCsdNativeCss}"
    } > "$out/share/themes/Win7Aero/gtk-3.0/gtk.css"

    printf '@import url("file://${adw-gtk3}/share/themes/adw-gtk3-dark/gtk-3.0/gtk.css");
' \
      > "$out/share/themes/Win7Aero/gtk-3.0/gtk-dark.css"

    {
      printf '@import url("file://${adw-gtk3}/share/themes/adw-gtk3/gtk-4.0/gtk.css");

'
      cat "${gtkScrollbarsCss}"
      printf '
'
      cat "${gtk4AeroSsdCss}"
    } > "$out/share/themes/Win7Aero/gtk-4.0/gtk.css"

    printf '@import url("file://${adw-gtk3}/share/themes/adw-gtk3-dark/gtk-4.0/gtk.css");
' \
      > "$out/share/themes/Win7Aero/gtk-4.0/gtk-dark.css"

    runHook postInstall
  '';

  meta = {
    description = "Aero glass reflection, corner glow, Show Desktop, Start menu user frame, and Evolved Aero orb/caption assets";
    # Upstream aeroshell-kwin-components and aerothemeplasma assets are AGPL-3.0 (see THIRD_PARTY_NOTICES.txt).
    license = lib.licenses.agpl3Only;
    platforms = lib.platforms.linux;
  };
}
