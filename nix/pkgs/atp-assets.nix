{
  lib,
  stdenvNoCC,
  fetchFromGitLab,
  fetchFromGitHub,
  fetchurl,
  gtk3,
  librsvg,
  gzip,
  python3,
}:
let
  aerothemeplasma-repo = fetchFromGitLab {
    domain = "gitgud.io";
    owner = "aeroshell";
    repo = "atp/aerothemeplasma";
    rev = "f51ca15f4668a81d908505b422e5d560f35fe241";
    hash = "sha256-VqJVWRNbapfkCDsJGFx0NAuy3A0W34XXnam7HbMHIiU=";
    forceFetchGit = true;
  };

  # Win7OS-cursors (GPL-3.0): prebuilt multi-size XCursor theme from SVG sources.
  win7os-cursors-repo = fetchFromGitHub {
    owner = "yeyushengfan258";
    repo = "Win7OS-cursors";
    rev = "69a53654b8ad2a33b0c7e7f837b86a72684dbe0f";
    hash = "sha256-2KGiV/mc94ejgylTIqMaE2qAIh+zYgh8Y9LnFF0sp10=";
  };

  windows-7-svg-repo = fetchFromGitLab {
    owner = "blackcrack";
    repo = "windows-7-svg-with-extras";
    rev = "ec62dfd5a8d12a5e2f36e5ce0f6cccffcee7cd2f";
    hash = "sha256-JgJWSv2cIMRHZy2kL9ZfurDh3CUTOnkxzw7plPUje2g=";
  };

  aerothemeplasma-sounds-repo = fetchFromGitLab {
    domain = "gitgud.io";
    owner = "aeroshell";
    repo = "atp/aerothemeplasma-sounds";
    rev = "55d2f5fd15f53cccbbb13388941b930442db1159";
    hash = "sha256-z73owMl2+mAQJKGgjuJAmPIYOYuoVug0nWZ3WqWY0DY=";
    forceFetchGit = true;
  };

  fetchSegoe =
    name: hash:
    fetchurl {
      inherit hash;
      url = "https://media.githubusercontent.com/media/microsoft/MixedReality-AzureCommunicationServices-Sample/0be22d2d10aa8172053206fa3d3a29799817313a/unity/acsShowcase/Assets/Resources/Fonts/Segue%20UI/${name}";
    };

  segoeFonts = [
    {
      name = "SegoeUI.ttf";
      src = fetchSegoe "SegoeUI.ttf" "sha256-UgTdsxVMCHGkhDOuhezneXwY+HD6WNpD6XHI+T4vu7k=";
    }
    {
      name = "SegoeUI-Bold.ttf";
      src = fetchSegoe "SegoeUI-Bold.ttf" "sha256-LMO76M+n10zvV6AZ7dLdqSZ021874s8o+6+1MagAZnQ=";
    }
    {
      name = "SegoeUI-SemiBold.ttf";
      src = fetchSegoe "SegoeUI-SemiBold.ttf" "sha256-qw6wberphuy66f5h7cP7520HNTFq9N3kiK3yfY+l5FM=";
    }
    {
      name = "SegoeUI-Italic.ttf";
      src = fetchSegoe "SegoeUI-Italic.ttf" "sha256-0aKKZ4TwaUQ24W2999PjLCLsch845UpLQXdEOqBlwrc=";
    }
  ];
in
stdenvNoCC.mkDerivation {
  pname = "aerospace-atp-assets";
  version = "6.8.0";

  dontUnpack = true;
  dontFixup = true;
  dontDropIconThemeCache = true;

  nativeBuildInputs = [
    gtk3
    librsvg
    gzip
    (python3.withPackages (ps: [ ps.pillow ]))
  ];
  installPhase = ''
    runHook preInstall
    mkdir -p "$out/share/icons" \
             "$out/share/sounds" \
             "$out/share/fonts/truetype"

    mkdir -p "$out/share/icons/Win7OS-cursors"
    cp -a "${win7os-cursors-repo}/dist/." "$out/share/icons/Win7OS-cursors/"
    chmod -R u+w "$out/share/icons/Win7OS-cursors"
    # Add CSS/Wayland resize names upstream's cursorList omits.
    (cd "$out/share/icons/Win7OS-cursors/cursors" && for pair in ew-resize:size_hor ns-resize:size_ver nesw-resize:size_bdiag nwse-resize:size_fdiag all-resize:fleur; do
      [ -e "''${pair%%:*}" ] || ln -s "''${pair#*:}" "''${pair%%:*}"; done)
    python3 - "$out/share/icons/Win7OS-cursors/cursors" <<'PYEOF'
import os, struct, sys
from PIL import Image

XCURSOR_IMAGE = 0xfffd0002
TARGET_SIZE = 24
cursors_dir = sys.argv[1]

def add_24px_size(path):
    with open(path, "rb") as f:
        data = f.read()
    if len(data) < 16 or data[:4] != b"Xcur":
        return
    _, header_len, version, ntoc = struct.unpack_from("<4sIII", data, 0)
    toc = [struct.unpack_from("<III", data, header_len + i * 12) for i in range(ntoc)]

    other_chunks = []
    images_by_size = {}
    for ctype, subtype, pos in toc:
        if ctype == XCURSOR_IMAGE:
            csz, ct, csub, cver, w, h, xhot, yhot, delay = struct.unpack_from("<IIIIIIIII", data, pos)
            pixels = data[pos + csz : pos + csz + w * h * 4]
            images_by_size.setdefault(csub, []).append((w, h, xhot, yhot, delay, pixels))
        else:
            csz = struct.unpack_from("<I", data, pos)[0]
            extra = struct.unpack_from("<I", data, pos + 16)[0] if pos + 20 <= len(data) else 0
            other_chunks.append((ctype, subtype, data[pos : pos + csz + extra]))

    if TARGET_SIZE in images_by_size or not images_by_size:
        return

    ge = [s for s in images_by_size if s >= TARGET_SIZE]
    src_size = min(ge) if ge else max(images_by_size)
    new_frames = []
    for w, h, xhot, yhot, delay, pixels in images_by_size[src_size]:
        nw = max(1, round(w * TARGET_SIZE / src_size))
        nh = max(1, round(h * TARGET_SIZE / src_size))
        nxhot = min(nw - 1, max(0, round(xhot * nw / w)))
        nyhot = min(nh - 1, max(0, round(yhot * nh / h)))
        rgba = bytearray(len(pixels))
        for off in range(0, len(pixels), 4):
            b, g, r, a = pixels[off], pixels[off + 1], pixels[off + 2], pixels[off + 3]
            if a == 0:
                rgba[off:off+4] = b"\x00\x00\x00\x00"
            elif a == 255:
                rgba[off] = r; rgba[off + 1] = g; rgba[off + 2] = b; rgba[off + 3] = 255
            else:
                rgba[off] = min(255, (r * 255 + a // 2) // a)
                rgba[off + 1] = min(255, (g * 255 + a // 2) // a)
                rgba[off + 2] = min(255, (b * 255 + a // 2) // a)
                rgba[off + 3] = a
        im = Image.frombytes("RGBA", (w, h), bytes(rgba)).resize((nw, nh), Image.Resampling.LANCZOS)
        out_rgba = im.tobytes()
        out_bgra = bytearray(len(out_rgba))
        for off in range(0, len(out_rgba), 4):
            r, g, b, a = out_rgba[off], out_rgba[off + 1], out_rgba[off + 2], out_rgba[off + 3]
            if a == 0:
                out_bgra[off:off+4] = b"\x00\x00\x00\x00"
            elif a == 255:
                out_bgra[off] = b; out_bgra[off + 1] = g; out_bgra[off + 2] = r; out_bgra[off + 3] = 255
            else:
                out_bgra[off] = (b * a + 127) // 255
                out_bgra[off + 1] = (g * a + 127) // 255
                out_bgra[off + 2] = (r * a + 127) // 255
                out_bgra[off + 3] = a
        new_frames.append((nw, nh, nxhot, nyhot, delay, bytes(out_bgra)))

    images_by_size[TARGET_SIZE] = new_frames
    chunks = []
    for ctype, subtype, raw in other_chunks:
        chunks.append((ctype, subtype, raw))
    for sz in sorted(images_by_size):
        for w, h, xhot, yhot, delay, pixels in images_by_size[sz]:
            hdr = struct.pack("<IIIIIIIII", 36, XCURSOR_IMAGE, sz, 1, w, h, xhot, yhot, delay)
            chunks.append((XCURSOR_IMAGE, sz, hdr + pixels))

    out_ntoc = len(chunks)
    pos = 16 + out_ntoc * 12
    out_toc = bytearray()
    out_body = bytearray()
    for ctype, subtype, payload in chunks:
        out_toc += struct.pack("<III", ctype, subtype, pos)
        out_body += payload
        pos += len(payload)
    out_hdr = struct.pack("<4sIII", b"Xcur", 16, version, out_ntoc)
    with open(path, "wb") as f:
        f.write(out_hdr + out_toc + out_body)

for name in sorted(os.listdir(cursors_dir)):
    full = os.path.join(cursors_dir, name)
    if os.path.islink(full) or not os.path.isfile(full):
        continue
    add_24px_size(full)
PYEOF
    cp -r "${aerothemeplasma-sounds-repo}"/Windows* "$out/share/sounds/"
    chmod -R u+w "$out/share/sounds/Windows 7"

    # Ensure the Windows 7 freedesktop sound theme inherits cosmic/freedesktop
    # fallbacks and provides aliases for every COSMIC epoch-1.12.0 sound event.
    WIN7_SOUNDS="$out/share/sounds/Windows 7"
    if ! grep -q '^Inherits=' "$WIN7_SOUNDS/index.theme"; then
      sed -i '/^Directories=/a Inherits=cosmic,freedesktop' "$WIN7_SOUNDS/index.theme"
    fi
    ln -sfn message-new-instant.wav "$WIN7_SOUNDS/stereo/message.wav"
    ln -sfn desktop-login.wav "$WIN7_SOUNDS/stereo/system-ready.wav"
    ln -sfn battery-low.wav "$WIN7_SOUNDS/stereo/power-unplug-battery-low.wav"
    ln -sfn dialog-information.wav "$WIN7_SOUNDS/stereo/complete.wav"
    ln -sfn message-highlight.wav "$WIN7_SOUNDS/stereo/window-attention-inactive.wav"

    ${lib.concatMapStringsSep "\n" (
      f: ''cp "${f.src}" "$out/share/fonts/truetype/${f.name}"''
    ) segoeFonts}

    # Build the curated "Windows 7 Aero" SVG icon theme from
    # blackcrack/windows-7-svg-with-extras:
    # - Include Aero-styled folders (places), apps, categories, preferences,
    #   devices, mimetypes, emblems, emotes, status, and explicit navigation
    #   actions (go-*, folder-*, user-*, edit-find*, system-search*).
    # - Exclude generic function/menu action buttons (list-add, list-remove,
    #   zoom-*, window-*, pan-*, view-*, edit-copy/cut/paste/delete, etc.) so
    #   COSMIC/Adwaita native symbolic icons handle them cleanly via Inherits=.
    THEME="$out/share/icons/Windows 7 Aero"
    UPSTREAM_SCALABLE="${windows-7-svg-repo}/Win7-plasma5up-scalable-icontheme-blackysgate.de/scalable"
    mkdir -p "$THEME/scalable/actions" \
             "$THEME/status/16" \
             "$THEME/status/22" \
             "$THEME/status/32" \
             "$THEME/preferences/32" \
             "$THEME/devices/32" \
             "$THEME/mimetypes/32"

    for cat in apps categories devices emblems emotes mimetypes places preferences status; do
      cp -r "$UPSTREAM_SCALABLE/$cat" "$THEME/scalable/$cat"
    done

    # Copy ONLY explicit navigation icons from scalable/actions (no function/menu buttons).
    shopt -s nullglob
    for pat in "go-*.svg" "folder-*.svg" "user-*.svg" "edit-find*.svg" "system-search*.svg"; do
      for f in "$UPSTREAM_SCALABLE/actions/"$pat; do
        cp -P "$f" "$THEME/scalable/actions/"
      done
    done
    shopt -u nullglob

    chmod -R u+w "$THEME"

    # Dereference symlinks whose target lives outside our curated subset (e.g.
    # apps/categories/places/preferences symlinks pointing into ../actions/),
    # prune any broken upstream symlinks, remove stray non-SVG files, and ensure
    # no function/menu action buttons leak into any scalable directory.
    python3 - "$UPSTREAM_SCALABLE" "$THEME/scalable" <<'PYEOF'
import fnmatch, os, re, shutil, sys

midpoint_re = re.compile(r"<a:midPointStop\b[^>]*/>", re.DOTALL)
svg_open_re = re.compile(r"<svg\b")

upstream_root = os.path.realpath(sys.argv[1])
theme_root = os.path.realpath(sys.argv[2])

banned_action_globs = (
    "list-add*",
    "list-remove*",
    "zoom-in*",
    "zoom-out*",
    "zoom-original*",
    "zoom-fit*",
    "window-close*",
    "window-maximize*",
    "window-minimize*",
    "window-restore*",
    "pan-*",
    "view-list*",
    "view-grid*",
    "view-more*",
    "view-refresh*",
    "view-fullscreen*",
    "view-sort*",
    "application-menu*",
    "application-exit*",
    "open-menu*",
    "value-*",
    "edit-*",
    "object-*",
    "format-*",
    "dialog-*",
    "media-*",
    "document-*",
    "configure*",
    "process-stop*",
)

for dirpath, _, filenames in os.walk(theme_root):
    rel_dir = os.path.relpath(dirpath, theme_root)
    for name in filenames:
        dst = os.path.join(dirpath, name)
        if not name.endswith(".svg") or "-symbolic" in name:
            os.unlink(dst)
            continue
        if any(fnmatch.fnmatch(name, pat) for pat in banned_action_globs):
            os.unlink(dst)
            continue
        if os.path.islink(dst):
            if os.path.exists(dst):
                continue
            # Resolve against the original upstream directory
            src = os.path.join(upstream_root, rel_dir, name)
            real_src = os.path.realpath(src)
            if os.path.isfile(real_src) and real_src.startswith(upstream_root + os.sep):
                os.unlink(dst)
                shutil.copy2(real_src, dst)
                os.chmod(dst, 0o644)
            else:
                os.unlink(dst)
                continue
        # Fix Inkscape/Illustrator SVGs that contain <a:midPointStop/> without xmlns:a
        # so librsvg / resvg / GTK / COSMIC parse every icon cleanly.
        if os.path.isfile(dst) and not os.path.islink(dst):
            try:
                with open(dst, "r", encoding="utf-8") as f:
                    text = f.read()
            except UnicodeDecodeError:
                continue
            changed = False
            if "<a:midPointStop" in text:
                text = midpoint_re.sub("", text)
                changed = True
            if "<a:" in text and "xmlns:a=" not in text:
                text = svg_open_re.sub('<svg xmlns:a="http://ns.adobe.com/AdobeSVGViewerExtensions/3.0/"', text, count=1)
                changed = True
            if changed:
                with open(dst, "w", encoding="utf-8") as f:
                    f.write(text)
PYEOF

    # COSMIC app icon aliases so aero-tasks, aero-start, and cosmic-comp resolve
    # crisp Windows 7 SVG icons for COSMIC native apps.
    # Restore classic Windows 7 Command Prompt (C:\_) icon for Terminal.
    cp "${../../assets/icons/win7-terminal.svg}" "$THEME/scalable/apps/utilities-terminal.svg"
    chmod 644 "$THEME/scalable/apps/utilities-terminal.svg"
    ln -sfn utilities-terminal.svg "$THEME/scalable/apps/com.system76.CosmicTerm.svg"
    ln -sfn utilities-terminal.svg "$THEME/scalable/apps/foot.svg"
    ln -sfn utilities-terminal.svg "$THEME/scalable/apps/cmd.svg"
    ln -sfn system-file-manager.svg "$THEME/scalable/apps/com.system76.CosmicFiles.svg"
    ln -sfn systemsettings.svg "$THEME/scalable/apps/preferences-system.svg"
    ln -sfn systemsettings.svg "$THEME/scalable/apps/com.system76.CosmicSettings.svg"
    ln -sfn notepad.svg "$THEME/scalable/apps/accessories-text-editor.svg"
    ln -sfn notepad.svg "$THEME/scalable/apps/com.system76.CosmicEdit.svg"
    ln -sfn system-software-install.svg "$THEME/scalable/apps/com.system76.CosmicStore.svg"
    [ -f "$THEME/scalable/apps/ksnapshot.svg" ] && ln -sfn ksnapshot.svg "$THEME/scalable/apps/com.system76.CosmicScreenshot.svg"
    [ -f "$THEME/scalable/devices/multimedia-player.svg" ] && cp "$THEME/scalable/devices/multimedia-player.svg" "$THEME/scalable/apps/com.system76.CosmicPlayer.svg"

    # Rasterize visually verified full-color 32px PNG aliases for COSMIC Settings
    # sidebar categories and sub-pages (PNGs ignore libcosmic's .symbolic(true)
    # monochrome tint so Settings shows full-color Win7 Aero category icons rather
    # than solid-black silhouettes). Also install matching non-symbolic SVG aliases
    # in scalable/preferences for .desktop entries.
    render_32() {
      local src_svg="$1" dst_png="$2"
      if [ -f "$src_svg" ]; then
        rsvg-convert -w 32 -h 32 -o "$dst_png" "$src_svg"
      fi
    }

    for pair in \
      "places/global_network-02:preferences-network-and-wireless-symbolic" \
      "places/global_network-02:preferences-network-and-wireless" \
      "places/global_network-02:preferences-system-network" \
      "preferences/network-wired:preferences-wired-symbolic" \
      "preferences/network-wired:preferences-wired" \
      "devices/network-wireless-connected-100:preferences-wireless-symbolic" \
      "devices/network-wireless-connected-100:preferences-wireless" \
      "preferences/preferences-system-network-vpn:preferences-vpn-symbolic" \
      "preferences/preferences-system-network-vpn:preferences-vpn" \
      "preferences/preferences-system-bluetooth:bluetooth-symbolic" \
      "preferences/preferences-system-bluetooth:preferences-bluetooth" \
      "preferences/preferences-desktop:preferences-desktop-symbolic" \
      "preferences/preferences-desktop-theme:preferences-appearance-symbolic" \
      "preferences/preferences-desktop-theme:preferences-appearance" \
      "preferences/preferences-desktop-theme:preferences-desktop-theme-symbolic" \
      "preferences/preferences-desktop-display-color:preferences-desktop-wallpaper-symbolic" \
      "preferences/preferences-desktop-display-color:preferences-desktop-wallpaper" \
      "preferences/preferences-system-windows-effect-minimize:preferences-panel-symbolic" \
      "preferences/preferences-system-windows-effect-minimize:preferences-panel" \
      "preferences/preferences-desktop-icons-03:preferences-dock-symbolic" \
      "preferences/preferences-desktop-icons-03:preferences-dock" \
      "preferences/preferences-system-windows-behavior:preferences-window-management-symbolic" \
      "preferences/preferences-system-windows-behavior:preferences-window-management" \
      "preferences/preferences-system-windows-effect-desktopgrid:preferences-workspaces-symbolic" \
      "preferences/preferences-system-windows-effect-desktopgrid:preferences-workspaces" \
      "preferences/preferences-desktop-display:preferences-desktop-display-symbolic" \
      "preferences/preferences-desktop-display:preferences-displays" \
      "preferences/preferences-desktop-display:display-symbolic" \
      "preferences/preferences-desktop-peripherals:preferences-input-devices-symbolic" \
      "preferences/preferences-desktop-peripherals:preferences-input-devices" \
      "preferences/preferences-desktop-keyboard:input-keyboard-symbolic" \
      "preferences/preferences-desktop-mouse:input-mouse-symbolic" \
      "preferences/preferences-desktop-mouse:preferences-mouse" \
      "preferences/preferences-desktop-touchpad:input-touchpad-symbolic" \
      "preferences/preferences-desktop-touchpad:preferences-touchpad" \
      "preferences/preferences-desktop-tablet:input-tablet-symbolic" \
      "preferences/preferences-system-power-management:preferences-power-and-battery-symbolic" \
      "preferences/preferences-system-power-management:preferences-power-and-battery" \
      "preferences/preferences-desktop-sound:preferences-sound-symbolic" \
      "preferences/preferences-desktop-sound:preferences-sound" \
      "categories/applications-other:preferences-applications-symbolic" \
      "categories/applications-other:preferences-applications" \
      "preferences/preferences-desktop-default-applications:preferences-default-applications-symbolic" \
      "preferences/preferences-desktop-default-applications:preferences-default-applications" \
      "preferences/preferences-system-startup:preferences-startup-applications-symbolic" \
      "preferences/preferences-system-startup:preferences-startup-applications" \
      "apps/xorg:preferences-X11-applications-symbolic" \
      "apps/xorg:preferences-x11-applications-compatibility-symbolic" \
      "apps/xorg:preferences-x11-applications-compatibility" \
      "preferences/preferences-desktop-locale:preferences-time-and-language-symbolic" \
      "preferences/preferences-desktop-locale:preferences-time-and-language" \
      "preferences/preferences-system-time:preferences-system-time-symbolic" \
      "preferences/preferences-system-time:preferences-date-and-time" \
      "preferences/preferences-desktop-locale:preferences-region-and-language-symbolic" \
      "preferences/preferences-desktop-locale:preferences-region-and-language" \
      "preferences/preferences-desktop-accessibility:preferences-desktop-accessibility-symbolic" \
      "apps/systemsettings:preferences-system-symbolic" \
      "apps/systemsettings:preferences-system-and-accounts" \
      "preferences/preferences-system-users:system-users-symbolic" \
      "preferences/preferences-system-users:preferences-users" \
      "status/data-information:help-about-symbolic" \
      "status/data-information:preferences-about-symbolic" \
      "status/data-information:preferences-about" \
      "preferences/preferences-system:preferences-other-symbolic" \
      "apps/system-software-update:preferences-updates-and-recovery-symbolic"
    do
      src_rel="''${pair%%:*}"
      dst_name="''${pair##*:}"
      render_32 "$THEME/scalable/$src_rel.svg" "$THEME/preferences/32/$dst_name.png"
    done

    render_32 "$THEME/scalable/devices/audio-speakers.svg" "$THEME/devices/32/audio-speakers-symbolic.png"
    render_32 "$THEME/scalable/devices/audio-input-microphone.svg" "$THEME/devices/32/audio-input-microphone-symbolic.png"
    render_32 "$THEME/scalable/mimetypes/text-x-generic.svg" "$THEME/mimetypes/32/text-x-generic-symbolic.png"

    # Remove conflicting -symbolic SVGs from scalable/status where we provide
    # crisp full-color 16px/22px Win7 tray PNGs below.
    rm -f \
      "$THEME"/scalable/status/network-wireless-*-symbolic.svg \
      "$THEME"/scalable/status/network-wired-*-symbolic.svg \
      "$THEME"/scalable/status/network-offline-symbolic.svg \
      "$THEME"/scalable/status/audio-volume-*-symbolic.svg \
      "$THEME"/scalable/status/cosmic-applet-notification*-symbolic.svg \
      "$THEME"/scalable/status/display-brightness-symbolic.svg \
      "$THEME"/scalable/status/battery-*-symbolic.svg

    # Rasterize authentic full-color 16x16 & 22x22 Win7 tray icons.
    # PNGs ignore libcosmic's .symbolic(true) monochrome tint, whereas SVGs get
    # recolored solid black.
    tmp_icons="$(mktemp -d)"
    gzip -cd "${aerothemeplasma-repo}/plasma/desktoptheme/Seven-Black/icons/network.svgz" \
      > "$tmp_icons/network.svg"

    render_status() {
      id="$1"
      svg="$2"
      size="$3"
      name="$4"
      mkdir -p "$THEME/status/$size"
      rsvg-convert -w "$size" -h "$size" -i "$id" -o "$THEME/status/$size/$name" "$svg"
    }

    # Authentic Windows 7 5-bar vertical signal stairs for Wi-Fi.
    draw_wireless() {
      size="$1"
      name="$2"
      active="$3"
      redx="$4"
      svg="$tmp_icons/$name.svg"
      {
        echo '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">'
        i=0
        for spec in "0 4" "3 6" "6 8" "9 10" "12 12"; do
          set -- $spec
          x="$1"
          h="$2"
          top=$((14 - h))
          echo "<rect x=\"$x\" y=\"$top\" width=\"3\" height=\"$h\" fill=\"#52565a\"/>"
          if [ "$i" -lt "$active" ]; then
            echo "<rect x=\"$((x + 1))\" y=\"$((top + 1))\" width=\"1\" height=\"$((h - 2))\" fill=\"#ffffff\"/>"
          else
            echo "<rect x=\"$((x + 1))\" y=\"$((top + 1))\" width=\"1\" height=\"$((h - 2))\" fill=\"#ffffff\" fill-opacity=\"0.28\"/>"
          fi
          i=$((i + 1))
        done
        if [ "$redx" = "1" ]; then
          echo '<path d="M10 10 L15 15 M15 10 L10 15" stroke="#d23b2a" stroke-width="1.6" stroke-linecap="square"/>'
        fi
        echo '</svg>'
      } > "$svg"
      mkdir -p "$THEME/status/$size"
      rsvg-convert -w "$size" -h "$size" -o "$THEME/status/$size/$name" "$svg"
    }

    # Crisp white Windows 7 tray speaker icons (matching Win7 taskbar white-on-glass style).
    draw_speaker() {
      size="$1"
      name="$2"
      waves="$3"
      muted="$4"
      svg="$tmp_icons/$name.svg"
      {
        echo '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">'
        echo '<path d="M1.5 6 L4.6 6 L8.2 2.8 L8.2 13.2 L4.6 10 L1.5 10 Z" fill="#ffffff" stroke="#2a3138" stroke-width="1.1" stroke-linejoin="round"/>'
        if [ "$muted" = "1" ]; then
          echo '<circle cx="12.5" cy="11.5" r="3.1" fill="#d23b2a" stroke="#4a1510" stroke-width="0.7"/>'
          echo '<path d="M11.1 10.1 L13.9 12.9 M13.9 10.1 L11.1 12.9" stroke="#ffffff" stroke-width="1.2" stroke-linecap="round"/>'
        else
          if [ "$waves" -ge 1 ]; then
            echo '<path d="M10.1 6.0 A2.7 2.7 0 0 1 10.1 10.0" fill="none" stroke="#3c4248" stroke-width="2.1" stroke-linecap="round"/>'
            echo '<path d="M10.1 6.0 A2.7 2.7 0 0 1 10.1 10.0" fill="none" stroke="#ffffff" stroke-width="1.15" stroke-linecap="round"/>'
          fi
          if [ "$waves" -ge 2 ]; then
            echo '<path d="M11.9 4.3 A4.8 4.8 0 0 1 11.9 11.7" fill="none" stroke="#3c4248" stroke-width="2.1" stroke-linecap="round"/>'
            echo '<path d="M11.9 4.3 A4.8 4.8 0 0 1 11.9 11.7" fill="none" stroke="#ffffff" stroke-width="1.15" stroke-linecap="round"/>'
          fi
          if [ "$waves" -ge 3 ]; then
            echo '<path d="M13.6 2.6 A7.0 7.0 0 0 1 13.6 13.4" fill="none" stroke="#3c4248" stroke-width="2.1" stroke-linecap="round"/>'
            echo '<path d="M13.6 2.6 A7.0 7.0 0 0 1 13.6 13.4" fill="none" stroke="#ffffff" stroke-width="1.15" stroke-linecap="round"/>'
          fi
        fi
        echo '</svg>'
      } > "$svg"
      mkdir -p "$THEME/status/$size"
      rsvg-convert -w "$size" -h "$size" -o "$THEME/status/$size/$name" "$svg"
    }

    # Crisp white Aero notification bell (dome, flared rim, clapper) for CosmicAppletNotifications.
    draw_notification() {
      size="$1"
      name="$2"
      mode="$3"
      svg="$tmp_icons/$name.svg"
      bell='M8 1.1 C8.75 1.1 9.25 1.6 9.25 2.25 L9.25 2.75 C11.55 3.35 12.75 5.15 12.75 7.7 L12.75 10.25 L14.35 12.35 C14.6 12.7 14.4 13.2 13.95 13.2 L2.05 13.2 C1.6 13.2 1.4 12.7 1.65 12.35 L3.25 10.25 L3.25 7.7 C3.25 5.15 4.45 3.35 6.75 2.75 L6.75 2.25 C6.75 1.6 7.25 1.1 8 1.1 Z'
      {
        echo '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">'
        if [ "$mode" = "disabled" ]; then
          echo '<g opacity="0.72">'
        fi
        echo "<path d=\"$bell\" fill=\"#2a3138\" stroke=\"#2a3138\" stroke-width=\"1.3\" stroke-linejoin=\"round\"/>"
        echo '<circle cx="8" cy="14.35" r="1.55" fill="#ffffff" stroke="#2a3138" stroke-width="0.9"/>'
        echo "<path d=\"$bell\" fill=\"#ffffff\" stroke=\"#ffffff\" stroke-width=\"0.2\" stroke-linejoin=\"round\"/>"
        echo '<path d="M5.0 7.9 C5.0 6.0 5.7 4.75 6.9 4.25" fill="none" stroke="#d6e6f5" stroke-width="0.9" stroke-linecap="round"/>'
        if [ "$mode" = "disabled" ]; then
          echo '</g>'
          echo '<path d="M2.2 2.0 L13.8 14.4" stroke="#ffffff" stroke-width="3.0" stroke-linecap="round"/>'
          echo '<path d="M2.2 2.0 L13.8 14.4" stroke="#d23b2a" stroke-width="1.7" stroke-linecap="round"/>'
        elif [ "$mode" = "new" ]; then
          echo '<circle cx="12.9" cy="3.6" r="2.7" fill="#2e8ce6" stroke="#ffffff" stroke-width="1.0"/>'
        fi
        echo '</svg>'
      } > "$svg"
      mkdir -p "$THEME/status/$size"
      rsvg-convert -w "$size" -h "$size" -o "$THEME/status/$size/$name" "$svg"
    }

    for sz in 16 22 32; do
      draw_wireless "$sz" network-wireless-signal-excellent-symbolic.png 5 0
      draw_wireless "$sz" network-wireless-signal-good-symbolic.png 4 0
      draw_wireless "$sz" network-wireless-signal-ok-symbolic.png 3 0
      draw_wireless "$sz" network-wireless-signal-weak-symbolic.png 2 0
      draw_wireless "$sz" network-wireless-signal-none-symbolic.png 0 1
      draw_wireless "$sz" network-offline-symbolic.png 0 1
      draw_wireless "$sz" network-wireless-error-symbolic.png 0 1
      draw_wireless "$sz" network-wireless-disconnected-symbolic.png 0 1
      draw_wireless "$sz" network-wireless-offline-symbolic.png 0 1

      render_status network-wired-activated "$tmp_icons/network.svg" "$sz" network-wired-symbolic.png
      render_status network-wired-activated "$tmp_icons/network.svg" "$sz" network-wired-acquiring-symbolic.png
      render_status network-wired "$tmp_icons/network.svg" "$sz" network-wired-disconnected-symbolic.png
      draw_wireless "$sz" network-wireless-acquiring-symbolic.png 2 0

      # Crisp white Win7 tray speaker icons for CosmicAppletAudio
      draw_speaker "$sz" audio-volume-overamplified-symbolic.png 3 0
      draw_speaker "$sz" audio-volume-high-symbolic.png 3 0
      draw_speaker "$sz" audio-volume-medium-symbolic.png 2 0
      draw_speaker "$sz" audio-volume-low-symbolic.png 1 0
      draw_speaker "$sz" audio-volume-muted-symbolic.png 0 1

      # Light Aero-matched notification tray icons for CosmicAppletNotifications
      draw_notification "$sz" notification-symbolic.png normal
      draw_notification "$sz" notification-new-symbolic.png new
      draw_notification "$sz" notification-disabled-symbolic.png disabled

      # Win7 glossy Bluetooth tray icons
      if [ -f "$THEME/scalable/preferences/preferences-system-bluetooth-activated.svg" ]; then
        rsvg-convert -w "$sz" -h "$sz" -o "$THEME/status/$sz/bluetooth-active-symbolic.png" "$THEME/scalable/preferences/preferences-system-bluetooth-activated.svg"
      fi
      if [ -f "$THEME/scalable/preferences/preferences-system-bluetooth-inactive.svg" ]; then
        rsvg-convert -w "$sz" -h "$sz" -o "$THEME/status/$sz/bluetooth-disabled-symbolic.png" "$THEME/scalable/preferences/preferences-system-bluetooth-inactive.svg"
      fi

      # COSMIC notification applet icon names
      draw_notification "$sz" cosmic-applet-notification-symbolic.png normal
      draw_notification "$sz" cosmic-applet-notification-new-symbolic.png new
      draw_notification "$sz" cosmic-applet-notification-disabled-symbolic.png disabled

      # Display-brightness / plugged-in PNGs rasterized from windows-7-svg video-display.svg
      rsvg-convert -w "$sz" -h "$sz" -o "$tmp_icons/display-$sz.png" "$THEME/scalable/devices/video-display.svg"
      for name in \
        display-brightness-symbolic.png \
        plugged-into-power-symbolic.png \
        cosmic-applet-battery-display-brightness-low-symbolic.png \
        cosmic-applet-battery-display-brightness-medium-symbolic.png \
        cosmic-applet-battery-display-brightness-high-symbolic.png \
        cosmic-applet-battery-display-brightness-off-symbolic.png
      do
        cp "$tmp_icons/display-$sz.png" "$THEME/status/$sz/$name"
      done
    done

    # Full-color battery level PNGs rasterized from windows-7-svg status/battery-*.svg
    for lvl in 0 10 20 30 40 50 60 70 80 90 100; do
      pad=$(printf '%03d' "$lvl")
      for sz in 16 22; do
        if [ -f "$THEME/scalable/status/battery-$pad.svg" ]; then
          rsvg-convert -w "$sz" -h "$sz" -o "$THEME/status/$sz/battery-$pad.png" "$THEME/scalable/status/battery-$pad.svg"
          ln -sfn "battery-$pad.png" "$THEME/status/$sz/cosmic-applet-battery-level-$lvl-symbolic.png"
        fi
        if [ -f "$THEME/scalable/status/battery-$pad-charging.svg" ]; then
          rsvg-convert -w "$sz" -h "$sz" -o "$THEME/status/$sz/battery-$pad-charging.png" "$THEME/scalable/status/battery-$pad-charging.svg"
          ln -sfn "battery-$pad-charging.png" "$THEME/status/$sz/cosmic-applet-battery-level-$lvl-charging-symbolic.png"
        fi
      done
    done
    for pair in 5:0 35:30 65:60; do
      lvl="''${pair%%:*}"
      from="''${pair##*:}"
      pad=$(printf '%03d' "$from")
      for sz in 16 22; do
        [ -f "$THEME/status/$sz/battery-$pad.png" ] && ln -sfn "battery-$pad.png" "$THEME/status/$sz/cosmic-applet-battery-level-$lvl-symbolic.png"
        [ -f "$THEME/status/$sz/battery-$pad-charging.png" ] && ln -sfn "battery-$pad-charging.png" "$THEME/status/$sz/cosmic-applet-battery-level-$lvl-charging-symbolic.png"
      done
    done
    rm -rf "$tmp_icons"

    # Generate freedesktop-compliant index.theme with Cosmic & Adwaita fallback
    # so excluded function/menu action buttons resolve cleanly to COSMIC native icons.
    cat > "$THEME/index.theme" <<'EOF'
[Icon Theme]
Name=Windows 7 Aero
Comment=Windows 7 SVG with extras (blackcrack / blackysgate.de) curated for COSMIC Aerospace
Inherits=Cosmic,Adwaita,breeze,hicolor
Example=folder
Directories=status/16,status/22,status/32,preferences/32,devices/32,mimetypes/32,scalable/apps,scalable/places,scalable/categories,scalable/preferences,scalable/devices,scalable/mimetypes,scalable/emblems,scalable/emotes,scalable/status,scalable/actions

[status/16]
Size=16
Context=Status
MinSize=8
MaxSize=16
Type=Fixed

[status/22]
Size=22
Context=Status
MinSize=17
MaxSize=24
Type=Fixed

[status/32]
Size=32
Context=Status
MinSize=25
MaxSize=48
Type=Fixed

[preferences/32]
Size=32
Context=Categories
MinSize=16
MaxSize=64
Type=Scalable

[devices/32]
Size=32
Context=Devices
MinSize=16
MaxSize=64
Type=Scalable

[mimetypes/32]
Size=32
Context=MimeTypes
MinSize=16
MaxSize=64
Type=Scalable

[scalable/apps]
Size=128
Context=Applications
MinSize=8
MaxSize=256
Type=Scalable

[scalable/places]
Size=128
Context=Places
MinSize=8
MaxSize=256
Type=Scalable

[scalable/categories]
Size=128
Context=Categories
MinSize=8
MaxSize=256
Type=Scalable

[scalable/preferences]
Size=128
Context=Categories
MinSize=8
MaxSize=256
Type=Scalable

[scalable/devices]
Size=128
Context=Devices
MinSize=8
MaxSize=256
Type=Scalable

[scalable/mimetypes]
Size=128
Context=MimeTypes
MinSize=8
MaxSize=256
Type=Scalable

[scalable/emblems]
Size=128
Context=Emblems
MinSize=8
MaxSize=256
Type=Scalable

[scalable/emotes]
Size=128
Context=Emotes
MinSize=8
MaxSize=256
Type=Scalable

[scalable/status]
Size=128
Context=Status
MinSize=8
MaxSize=256
Type=Scalable

[scalable/actions]
Size=128
Context=Actions
MinSize=8
MaxSize=256
Type=Scalable
EOF

    find -L "$THEME" -type l -delete
    gtk-update-icon-cache --force "$THEME"

    runHook postInstall
  '';

  meta = {
    description = "Windows 7 SVG icon theme (blackcrack/windows-7-svg-with-extras), Win7OS-cursors, Windows 7 sounds, and Segoe UI fonts";
    # Upstream AeroThemePlasma repos are AGPL-3.0; bundled windows-7-svg-with-extras
    # icons are CC BY-NC-SA 4.0; Segoe UI TTFs come from Microsoft's MIT-licensed
    # sample repo (see README.md and THIRD_PARTY_NOTICES.txt).
    license = lib.licenses.agpl3Only;
    platforms = lib.platforms.linux;
  };
}
