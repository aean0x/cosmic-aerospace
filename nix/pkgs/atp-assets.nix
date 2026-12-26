{ lib, stdenvNoCC, fetchFromGitLab, fetchFromGitHub, fetchurl, gtk3, librsvg, cairo, glib, python3 }:

let
  renderIconPngs = ./render-icon-pngs.py;
  iconAliases = import ../lib/icon-aliases.nix;
  iconAliasLines = lib.concatStringsSep "\n" (lib.concatLists (lib.mapAttrsToList (ctx: m: lib.mapAttrsToList (n: t: "${ctx} ${n} ${t}") m) iconAliases.aliases));
  cursorsRepo = fetchFromGitHub { owner = "yeyushengfan258"; repo = "Win7OS-cursors"; rev = "69a53654b8ad2a33b0c7e7f837b86a72684dbe0f"; hash = "sha256-2KGiV/mc94ejgylTIqMaE2qAIh+zYgh8Y9LnFF0sp10="; };
  win7SvgRepo = fetchFromGitLab { owner = "blackcrack"; repo = "windows-7-svg-with-extras"; rev = "ec62dfd5a8d12a5e2f36e5ce0f6cccffcee7cd2f"; hash = "sha256-JgJWSv2cIMRHZy2kL9ZfurDh3CUTOnkxzw7plPUje2g="; };
  soundsRepo = fetchFromGitLab { domain = "gitgud.io"; owner = "aeroshell"; repo = "atp/aerothemeplasma-sounds"; rev = "55d2f5fd15f53cccbbb13388941b930442db1159"; hash = "sha256-z73owMl2+mAQJKGgjuJAmPIYOYuoVug0nWZ3WqWY0DY="; forceFetchGit = true; };
  segoeFonts = lib.mapAttrsToList (name: hash: { inherit name; src = fetchurl { inherit hash; url = "https://media.githubusercontent.com/media/microsoft/MixedReality-AzureCommunicationServices-Sample/0be22d2d10aa8172053206fa3d3a29799817313a/unity/acsShowcase/Assets/Resources/Fonts/Segue%20UI/${name}"; }; }) {
    "SegoeUI.ttf" = "sha256-UgTdsxVMCHGkhDOuhezneXwY+HD6WNpD6XHI+T4vu7k="; "SegoeUI-Bold.ttf" = "sha256-LMO76M+n10zvV6AZ7dLdqSZ021874s8o+6+1MagAZnQ=";
    "SegoeUI-SemiBold.ttf" = "sha256-qw6wberphuy66f5h7cP7520HNTFq9N3kiK3yfY+l5FM="; "SegoeUI-Italic.ttf" = "sha256-0aKKZ4TwaUQ24W2999PjLCLsch845UpLQXdEOqBlwrc=";
  };
  pref32Groups = {
    "places/global_network-02" = [ "preferences-network-and-wireless-symbolic" "preferences-network-and-wireless" "preferences-system-network" ];
    "preferences/network-wired" = [ "preferences-wired-symbolic" "preferences-wired" ];
    "devices/network-wireless-connected-100" = [ "preferences-wireless-symbolic" "preferences-wireless" ];
    "preferences/preferences-system-network-vpn" = [ "preferences-vpn-symbolic" "preferences-vpn" ];
    "preferences/preferences-system-bluetooth" = [ "bluetooth-symbolic" "preferences-bluetooth" ];
    "preferences/preferences-desktop" = [ "preferences-desktop-symbolic" ];
    "preferences/preferences-desktop-theme" = [ "preferences-appearance-symbolic" "preferences-appearance" "preferences-desktop-theme-symbolic" ];
    "preferences/preferences-desktop-display-color" = [ "preferences-desktop-wallpaper-symbolic" "preferences-desktop-wallpaper" ];
    "preferences/preferences-system-windows-effect-minimize" = [ "preferences-panel-symbolic" "preferences-panel" ];
    "preferences/preferences-desktop-icons-03" = [ "preferences-dock-symbolic" "preferences-dock" ];
    "preferences/preferences-system-windows-behavior" = [ "preferences-window-management-symbolic" "preferences-window-management" ];
    "preferences/preferences-system-windows-effect-desktopgrid" = [ "preferences-workspaces-symbolic" "preferences-workspaces" ];
    "preferences/preferences-desktop-display" = [ "preferences-desktop-display-symbolic" "preferences-displays" "display-symbolic" ];
    "preferences/preferences-desktop-peripherals" = [ "preferences-input-devices-symbolic" "preferences-input-devices" ];
    "preferences/preferences-desktop-keyboard" = [ "input-keyboard-symbolic" ];
    "preferences/preferences-desktop-mouse" = [ "input-mouse-symbolic" "preferences-mouse" ];
    "preferences/preferences-desktop-touchpad" = [ "input-touchpad-symbolic" "preferences-touchpad" ];
    "preferences/preferences-desktop-tablet" = [ "input-tablet-symbolic" ];
    "preferences/preferences-system-power-management" = [ "preferences-power-and-battery-symbolic" "preferences-power-and-battery" ];
    "preferences/preferences-desktop-sound" = [ "preferences-sound-symbolic" "preferences-sound" ];
    "categories/applications-other" = [ "preferences-applications-symbolic" "preferences-applications" ];
    "preferences/preferences-desktop-default-applications" = [ "preferences-default-applications-symbolic" "preferences-default-applications" ];
    "preferences/preferences-system-startup" = [ "preferences-startup-applications-symbolic" "preferences-startup-applications" ];
    "apps/xorg" = [ "preferences-X11-applications-symbolic" "preferences-x11-applications-compatibility-symbolic" "preferences-x11-applications-compatibility" ];
    "preferences/preferences-desktop-locale" = [ "preferences-time-and-language-symbolic" "preferences-time-and-language" "preferences-region-and-language-symbolic" "preferences-region-and-language" ];
    "preferences/preferences-system-time" = [ "preferences-system-time-symbolic" "preferences-date-and-time" ];
    "preferences/preferences-desktop-accessibility" = [ "preferences-desktop-accessibility-symbolic" ];
    "apps/systemsettings" = [ "preferences-system-symbolic" "preferences-system-and-accounts" ];
    "preferences/preferences-system-users" = [ "system-users-symbolic" "preferences-users" ];
    "status/data-information" = [ "help-about-symbolic" "preferences-about-symbolic" "preferences-about" ];
    "preferences/preferences-system" = [ "preferences-other-symbolic" ];
    "apps/system-software-update" = [ "preferences-updates-and-recovery-symbolic" ];
  };
  pref32Cmds = lib.concatStringsSep "\n" (lib.flatten (lib.mapAttrsToList (src: dsts: map (d: ''render_32 "$THEME/scalable/${src}.svg" "$THEME/preferences/32/${d}.png"'') dsts) pref32Groups));
  pngContexts = { actions = "Actions"; apps = "Applications"; categories = "Categories"; devices = "Devices"; emblems = "Emblems"; emotes = "Emotes"; mimetypes = "MimeTypes"; places = "Places"; preferences = "Categories"; status = "Status"; };
  pngSizes = [ [ 16 8 18 ] [ 22 19 22 ] [ 24 23 28 ] [ 32 29 40 ] [ 48 41 64 ] ];
  existingDirs = [ "preferences/32" "devices/32" "mimetypes/32" "status/16" "status/22" "status/24" "status/32" "status/48" ];
  pngDirs = lib.filter (d: !(builtins.elem (builtins.elemAt d 0) existingDirs)) (lib.concatMap (c: map (z: [ "${c}/${toString (builtins.elemAt z 0)}" (builtins.elemAt z 0) pngContexts.${c} (builtins.elemAt z 1) (builtins.elemAt z 2) "Fixed" ]) pngSizes) (builtins.attrNames pngContexts));
  indexDirs = [
    [ "status/16" 16 "Status" 8 18 "Fixed" ] [ "status/22" 22 "Status" 19 22 "Fixed" ] [ "status/24" 24 "Status" 23 28 "Fixed" ] [ "status/32" 32 "Status" 29 40 "Fixed" ] [ "status/48" 48 "Status" 41 64 "Fixed" ]
    [ "preferences/32" 32 "Categories" 16 64 "Scalable" ] [ "devices/32" 32 "Devices" 16 64 "Scalable" ] [ "mimetypes/32" 32 "MimeTypes" 16 64 "Scalable" ]
    [ "scalable/apps" 128 "Applications" 8 256 "Scalable" ] [ "scalable/places" 128 "Places" 8 256 "Scalable" ] [ "scalable/categories" 128 "Categories" 8 256 "Scalable" ]
    [ "scalable/preferences" 128 "Categories" 8 256 "Scalable" ] [ "scalable/devices" 128 "Devices" 8 256 "Scalable" ] [ "scalable/mimetypes" 128 "MimeTypes" 8 256 "Scalable" ]
    [ "scalable/emblems" 128 "Emblems" 8 256 "Scalable" ] [ "scalable/emotes" 128 "Emotes" 8 256 "Scalable" ] [ "scalable/status" 128 "Status" 8 256 "Scalable" ] [ "scalable/actions" 128 "Actions" 8 256 "Scalable" ]
  ] ++ pngDirs;
  indexThemeText = "[Icon Theme]\nName=Windows 7 Aero\nComment=Windows 7 SVG with extras (blackcrack / blackysgate.de) curated for COSMIC Aerospace\nInherits=Cosmic,Adwaita,breeze,hicolor\nExample=folder\nDirectories=${lib.concatMapStringsSep "," (d: builtins.elemAt d 0) indexDirs}\n"
    + lib.concatMapStrings (d: "\n[${builtins.elemAt d 0}]\nSize=${toString (builtins.elemAt d 1)}\nContext=${builtins.elemAt d 2}\nMinSize=${toString (builtins.elemAt d 3)}\nMaxSize=${toString (builtins.elemAt d 4)}\nType=${builtins.elemAt d 5}\n") indexDirs;
in
stdenvNoCC.mkDerivation {
  pname = "aerospace-atp-assets"; version = "6.8.0"; dontUnpack = true; dontFixup = true; dontDropIconThemeCache = true;
  nativeBuildInputs = [ gtk3 librsvg (python3.withPackages (ps: [ ps.pillow ])) ];
  installPhase = ''
    runHook preInstall
    mkdir -p "$out/share/icons/Win7OS-cursors" "$out/share/sounds" "$out/share/fonts/truetype"
    cp -a "${cursorsRepo}/dist/." "$out/share/icons/Win7OS-cursors/"; chmod -R u+w "$out/share/icons/Win7OS-cursors"
    (cd "$out/share/icons/Win7OS-cursors/cursors" && for p in ew-resize:size_hor ns-resize:size_ver nesw-resize:size_bdiag nwse-resize:size_fdiag all-resize:fleur; do if [ ! -e "''${p%%:*}" ]; then ln -s "''${p#*:}" "''${p%%:*}"; fi; done)
    python3 - "$out/share/icons/Win7OS-cursors/cursors" <<'PYEOF'
import os, struct, sys
from PIL import Image
XIMG, TGT = 0xfffd0002, 24
for name in sorted(os.listdir(sys.argv[1])):
    path = os.path.join(sys.argv[1], name)
    if os.path.islink(path) or not os.path.isfile(path): continue
    data = open(path, "rb").read()
    if len(data) < 16 or data[:4] != b"Xcur": continue
    _, hlen, ver, ntoc = struct.unpack_from("<4sIII", data, 0)
    other, imgs = [], {}
    for ct, sub, pos in (struct.unpack_from("<III", data, hlen + i * 12) for i in range(ntoc)):
        if ct == XIMG:
            csz, _, csub, _, w, h, xh, yh, dl = struct.unpack_from("<IIIIIIIII", data, pos)
            imgs.setdefault(csub, []).append((w, h, xh, yh, dl, data[pos+csz:pos+csz+w*h*4]))
        else:
            csz = struct.unpack_from("<I", data, pos)[0]; ex = struct.unpack_from("<I", data, pos+16)[0] if pos+20 <= len(data) else 0
            other.append((ct, sub, data[pos:pos+csz+ex]))
    if TGT in imgs or not imgs: continue
    ssz = min((s for s in imgs if s >= TGT), default=max(imgs)); frames = []
    for w, h, xh, yh, dl, px in imgs[ssz]:
        nw, nh, rgba = max(1, round(w * TGT / ssz)), max(1, round(h * TGT / ssz)), bytearray(len(px))
        for o in range(0, len(px), 4):
            b, g, r, a = px[o:o+4]
            if a == 255: rgba[o:o+4] = bytes((r, g, b, 255))
            elif a: rgba[o:o+4] = bytes((min(255,(r*255+a//2)//a), min(255,(g*255+a//2)//a), min(255,(b*255+a//2)//a), a))
        out = Image.frombytes("RGBA", (w, h), bytes(rgba)).resize((nw, nh), Image.Resampling.LANCZOS).tobytes(); bgra = bytearray(len(out))
        for o in range(0, len(out), 4):
            r, g, b, a = out[o:o+4]
            if a == 255: bgra[o:o+4] = bytes((b, g, r, 255))
            elif a: bgra[o:o+4] = bytes(((b*a+127)//255, (g*a+127)//255, (r*a+127)//255, a))
        frames.append((nw, nh, min(nw-1, max(0, round(xh*nw/w))), min(nh-1, max(0, round(yh*nh/h))), dl, bytes(bgra)))
    imgs[TGT] = frames
    chunks = list(other) + [(XIMG, sz, struct.pack("<IIIIIIIII", 36, XIMG, sz, 1, *fr[:5]) + fr[5]) for sz in sorted(imgs) for fr in imgs[sz]]
    pos, toc, body = 16 + len(chunks) * 12, bytearray(), bytearray()
    for ct, sub, pay in chunks: toc += struct.pack("<III", ct, sub, pos); body += pay; pos += len(pay)
    open(path, "wb").write(struct.pack("<4sIII", b"Xcur", 16, ver, len(chunks)) + toc + body)
PYEOF
    cp -r "${soundsRepo}"/Windows* "$out/share/sounds/"; WIN7_SOUNDS="$out/share/sounds/Windows 7"; chmod -R u+w "$WIN7_SOUNDS"
    if ! grep -q '^Inherits=' "$WIN7_SOUNDS/index.theme"; then sed -i '/^Directories=/a Inherits=cosmic,freedesktop' "$WIN7_SOUNDS/index.theme"; fi
    for p in message-new-instant:message desktop-login:system-ready battery-low:power-unplug-battery-low dialog-information:complete message-highlight:window-attention-inactive; do ln -sfn "''${p%%:*}.wav" "$WIN7_SOUNDS/stereo/''${p#*:}.wav"; done
    ${lib.concatMapStringsSep "\n" (f: ''cp "${f.src}" "$out/share/fonts/truetype/${f.name}"'') segoeFonts}
    THEME="$out/share/icons/Windows 7 Aero"; UP="${win7SvgRepo}/Win7-plasma5up-scalable-icontheme-blackysgate.de/scalable"
    mkdir -p "$THEME/scalable/actions" "$THEME"/status/{16,22,24,32,48} "$THEME"/{preferences,devices,mimetypes}/32
    for cat in apps categories devices emblems emotes mimetypes places preferences status; do cp -r "$UP/$cat" "$THEME/scalable/$cat"; done
    shopt -s nullglob; for pat in "go-*.svg" "folder-*.svg" "user-*.svg" "edit-find*.svg" "system-search*.svg"; do for f in "$UP/actions/"$pat; do cp -P "$f" "$THEME/scalable/actions/"; done; done; shopt -u nullglob
    chmod -R u+w "$THEME"
    python3 - "$UP" "$THEME/scalable" <<'PYEOF'
import fnmatch, os, re, shutil, sys
mp_re, svg_re, up, root = re.compile(r"<a:midPointStop\b[^>]*/>", re.DOTALL), re.compile(r"<svg\b"), os.path.realpath(sys.argv[1]), os.path.realpath(sys.argv[2])
banned = ("list-add*","list-remove*","zoom-in*","zoom-out*","zoom-original*","zoom-fit*","window-close*","window-maximize*","window-minimize*","window-restore*","pan-*","view-list*","view-grid*","view-more*","view-refresh*","view-fullscreen*","view-sort*","application-menu*","application-exit*","open-menu*","value-*","edit-*","object-*","format-*","dialog-*","media-*","document-*","configure*","process-stop*")
for dp, _, files in os.walk(root):
    rel = os.path.relpath(dp, root)
    for n in files:
        dst = os.path.join(dp, n)
        if not n.endswith(".svg") or "-symbolic" in n or any(fnmatch.fnmatch(n, p) for p in banned): os.unlink(dst); continue
        if os.path.islink(dst):
            if os.path.exists(dst): continue
            rsrc = os.path.realpath(os.path.join(up, rel, n)); os.unlink(dst)
            if os.path.isfile(rsrc) and rsrc.startswith(up + os.sep): shutil.copy2(rsrc, dst); os.chmod(dst, 0o644)
            else: continue
        if os.path.isfile(dst) and not os.path.islink(dst):
            try: txt = open(dst, encoding="utf-8").read()
            except UnicodeDecodeError: continue
            t2 = mp_re.sub("", txt) if "<a:midPointStop" in txt else txt
            if "<a:" in t2 and "xmlns:a=" not in t2: t2 = svg_re.sub('<svg xmlns:a="http://ns.adobe.com/AdobeSVGViewerExtensions/3.0/"', t2, count=1)
            if t2 != txt: open(dst, "w", encoding="utf-8").write(t2)
PYEOF
    cp "${../../assets/icons/win7-terminal.svg}" "$THEME/scalable/apps/utilities-terminal.svg"; chmod 644 "$THEME/scalable/apps/utilities-terminal.svg"
    for p in utilities-terminal:com.system76.CosmicTerm utilities-terminal:foot utilities-terminal:cmd system-file-manager:com.system76.CosmicFiles systemsettings:preferences-system systemsettings:com.system76.CosmicSettings notepad:accessories-text-editor notepad:com.system76.CosmicEdit system-software-install:com.system76.CosmicStore; do ln -sfn "''${p%%:*}.svg" "$THEME/scalable/apps/''${p#*:}.svg"; done
    if [ -f "$THEME/scalable/apps/ksnapshot.svg" ]; then ln -sfn ksnapshot.svg "$THEME/scalable/apps/com.system76.CosmicScreenshot.svg"; fi
    if [ -f "$THEME/scalable/devices/multimedia-player.svg" ]; then cp "$THEME/scalable/devices/multimedia-player.svg" "$THEME/scalable/apps/com.system76.CosmicPlayer.svg"; fi
    render_32() { if [ -f "$1" ]; then rsvg-convert -w 32 -h 32 -o "$2" "$1"; fi; }
    ${pref32Cmds}
    render_32 "$THEME/scalable/devices/audio-speakers.svg" "$THEME/devices/32/audio-speakers-symbolic.png"
    render_32 "$THEME/scalable/devices/audio-input-microphone.svg" "$THEME/devices/32/audio-input-microphone-symbolic.png"
    render_32 "$THEME/scalable/mimetypes/text-x-generic.svg" "$THEME/mimetypes/32/text-x-generic-symbolic.png"
    rm -f "$THEME"/scalable/status/{network-wireless-*,network-wired-*,network-offline*,network-vpn*,airplane-mode*,audio-volume-*,microphone-sensitivity-*,cosmic-applet-notification*,notification-*,bluetooth-*,cosmic-applet-bluetooth-*,display-brightness*,keyboard-brightness*,plugged-into-power*,battery-*,cosmic-applet-battery-*}-symbolic.svg
    python3 - "$THEME/status" <<'PYEOF'
import os, subprocess, sys, tempfile

# All tray status icons share one 24x24 optical grid:
#   safe optical glyph box: x in [1.0, 23.0], y in [1.0, 23.0] (1.0u margin on all 4 sides)
#   shared baseline: y = 22.6 (with outline) so every tray icon sits on one dead-straight line
#   matching 96 DPI rasterization at 16, 22, 24, 32, and 48 px
#   Win7 Aero tray contrast: crisp #ffffff glyph with #2a3138 dark halo (legible on both
#   translucent dark Superbar glass and light #F0F0F0 popups without SVG tinting).
OUT, SIZES = sys.argv[1], (16, 22, 24, 32, 48)

def svg_wrap(body):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">{body}</svg>'

def red_x_badge(cx=18.0, cy=17.4, r=4.0):
    d = r * 0.46
    return (
        f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="#d23b2a" stroke="#4a1510" stroke-width="0.9"/>'
        f'<path d="M{cx-d:.2f} {cy-d:.2f} L{cx+d:.2f} {cy+d:.2f} M{cx+d:.2f} {cy-d:.2f} L{cx-d:.2f} {cy+d:.2f}" '
        f'stroke="#ffffff" stroke-width="1.75" stroke-linecap="round"/>'
    )

def blue_dot_badge(cx=18.8, cy=5.2, r=3.3):
    return f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="#2e8ce6" stroke="#ffffff" stroke-width="1.2"/>'

def wifi_svg(active_bars, disconnected=False, acquiring=False):
    parts = []
    for i, (x, h) in enumerate(((1.4, 6.2), (5.8, 9.6), (10.2, 13.0), (14.6, 16.4), (19.0, 20.6))):
        y = 22.6 - h
        op = "" if i < active_bars else ' fill-opacity="0.28"'
        parts.append(
            f'<rect x="{x:.1f}" y="{y:.1f}" width="3.6" height="{h:.1f}" rx="0.55" fill="#2a3138"/>'
            f'<rect x="{x+0.85:.2f}" y="{y+0.85:.2f}" width="1.9" height="{h-1.7:.2f}" fill="#ffffff"{op}/>'
        )
    if disconnected:
        parts.append(red_x_badge(18.0, 17.6, 3.9))
    elif acquiring:
        parts.append(blue_dot_badge(5.6, 5.6, 3.0))
    return svg_wrap("".join(parts))

def wired_svg(disconnected=False, acquiring=False):
    body = (
        '<path d="M4.6 14.0 L4.6 10.2 C4.6 8.0 5.8 6.8 7.6 6.8 L8.4 6.8" fill="none" stroke="#2a3138" stroke-width="2.8" stroke-linecap="round"/>'
        '<path d="M4.6 14.0 L4.6 10.2 C4.6 8.0 5.8 6.8 7.6 6.8 L8.4 6.8" fill="none" stroke="#ffffff" stroke-width="1.35" stroke-linecap="round"/>'
        '<rect x="2.0" y="13.8" width="5.2" height="8.0" rx="1.0" fill="#ffffff" stroke="#2a3138" stroke-width="1.3"/>'
        '<rect x="3.6" y="15.6" width="2.0" height="2.8" fill="#2a3138"/>'
        '<rect x="7.6" y="2.0" width="14.4" height="11.8" rx="1.5" fill="#ffffff" stroke="#2a3138" stroke-width="1.4"/>'
        '<rect x="9.4" y="3.8" width="10.8" height="8.2" rx="0.6" fill="#4f8cc9" stroke="#2a3138" stroke-width="0.75"/>'
        '<rect x="13.4" y="13.8" width="2.8" height="4.4" fill="#ffffff" stroke="#2a3138" stroke-width="1.2"/>'
        '<rect x="10.0" y="18.0" width="9.6" height="3.8" rx="1.0" fill="#ffffff" stroke="#2a3138" stroke-width="1.3"/>'
    )
    if disconnected:
        body += red_x_badge(18.0, 17.6, 3.9)
    elif acquiring:
        body += blue_dot_badge(18.8, 5.2, 3.0)
    return svg_wrap(body)

def vpn_svg():
    return svg_wrap(
        '<rect x="2.0" y="2.2" width="13.8" height="11.4" rx="1.5" fill="#ffffff" stroke="#2a3138" stroke-width="1.4"/>'
        '<rect x="3.8" y="4.0" width="10.2" height="7.8" rx="0.6" fill="#4f8cc9" stroke="#2a3138" stroke-width="0.75"/>'
        '<rect x="7.5" y="13.6" width="2.8" height="4.4" fill="#ffffff" stroke="#2a3138" stroke-width="1.2"/>'
        '<rect x="4.2" y="17.8" width="9.4" height="3.8" rx="1.0" fill="#ffffff" stroke="#2a3138" stroke-width="1.3"/>'
        '<path d="M14.6 12.6 L14.6 10.2 A2.6 2.6 0 0 1 19.8 10.2 L19.8 12.6" fill="none" stroke="#2a3138" stroke-width="2.8" stroke-linecap="round"/>'
        '<path d="M14.6 12.6 L14.6 10.2 A2.6 2.6 0 0 1 19.8 10.2 L19.8 12.6" fill="none" stroke="#ffffff" stroke-width="1.4" stroke-linecap="round"/>'
        '<rect x="13.0" y="12.4" width="8.6" height="9.4" rx="1.3" fill="#f7d147" stroke="#2a3138" stroke-width="1.3"/>'
        '<circle cx="17.3" cy="17.0" r="1.2" fill="#2a3138"/>'
    )

def airplane_svg():
    return svg_wrap(
        '<path d="M12.0 1.8 C13.0 1.8 13.7 2.5 13.7 3.5 L13.7 8.4 L21.8 13.2 L21.8 15.4 L13.7 13.0 L13.7 18.2 L16.7 20.3 L16.7 21.8 L12.0 20.5 L7.3 21.8 L7.3 20.3 L10.3 18.2 L10.3 13.0 L2.2 15.4 L2.2 13.2 L10.3 8.4 L10.3 3.5 C10.3 2.5 11.0 1.8 12.0 1.8 Z" '
        'fill="#ffffff" stroke="#2a3138" stroke-width="1.5" stroke-linejoin="round"/>'
    )

def speaker_svg(waves, muted=False):
    body = '<path d="M1.9 7.8 L6.2 7.8 L11.4 2.4 L11.4 21.6 L6.2 16.2 L1.9 16.2 Z" fill="#ffffff" stroke="#2a3138" stroke-width="1.6" stroke-linejoin="round"/>'
    if muted:
        body += red_x_badge(17.8, 17.4, 4.1)
    else:
        # Concentric circular arcs centered at speaker mouth (11.4, 12.0), -48..+48 deg,
        # apex x = 11.4 + r <= 21.2 (+ 1.4 half-stroke = 22.6 <= 23.0).
        arcs = (
            (1, "M13.81 9.32 A3.6 3.6 0 0 1 13.81 14.68"),
            (2, "M15.88 7.02 A6.7 6.7 0 0 1 15.88 16.98"),
            (3, "M17.96 4.72 A9.8 9.8 0 0 1 17.96 19.28"),
        )
        for lvl, d in arcs:
            if waves >= lvl:
                body += (
                    f'<path d="{d}" fill="none" stroke="#2a3138" stroke-width="2.8" stroke-linecap="round"/>'
                    f'<path d="{d}" fill="none" stroke="#ffffff" stroke-width="1.55" stroke-linecap="round"/>'
                )
    return svg_wrap(body)

def mic_svg(muted=False):
    body = (
        '<rect x="8.4" y="2.0" width="7.2" height="11.6" rx="3.6" fill="#ffffff" stroke="#2a3138" stroke-width="1.5"/>'
        '<path d="M5.4 10.6 A6.6 6.6 0 0 0 18.6 10.6" fill="none" stroke="#2a3138" stroke-width="3.0" stroke-linecap="round"/>'
        '<path d="M5.4 10.6 A6.6 6.6 0 0 0 18.6 10.6" fill="none" stroke="#ffffff" stroke-width="1.6" stroke-linecap="round"/>'
        '<path d="M12.0 17.2 L12.0 21.1 M7.8 21.1 L16.2 21.1" fill="none" stroke="#2a3138" stroke-width="3.0" stroke-linecap="round"/>'
        '<path d="M12.0 17.2 L12.0 21.1 M7.8 21.1 L16.2 21.1" fill="none" stroke="#ffffff" stroke-width="1.6" stroke-linecap="round"/>'
    )
    if muted:
        body = (
            f'<g opacity="0.68">{body}</g>'
            '<path d="M3.2 3.2 L20.8 20.8" stroke="#ffffff" stroke-width="3.8" stroke-linecap="round"/>'
            '<path d="M3.2 3.2 L20.8 20.8" stroke="#d23b2a" stroke-width="2.1" stroke-linecap="round"/>'
        )
    return svg_wrap(body)

def notif_svg(state):
    bell = (
        "M12.0 1.8 C13.1 1.8 13.9 2.5 13.9 3.5 L13.9 4.2 "
        "C17.4 5.0 19.4 7.7 19.4 11.4 L19.4 15.0 L21.6 17.7 "
        "C22.0 18.2 21.6 18.9 21.0 18.9 L3.0 18.9 C2.4 18.9 2.0 18.2 2.4 17.7 "
        "L4.6 15.0 L4.6 11.4 C4.6 7.7 6.6 5.0 10.1 4.2 L10.1 3.5 "
        "C10.1 2.5 10.9 1.8 12.0 1.8 Z"
    )
    body = (
        f'<circle cx="12.0" cy="19.8" r="2.15" fill="#ffffff" stroke="#2a3138" stroke-width="1.3"/>'
        f'<path d="{bell}" fill="#ffffff" stroke="#2a3138" stroke-width="1.5" stroke-linejoin="round"/>'
        '<path d="M7.3 11.4 C7.3 8.6 8.5 6.8 10.4 5.9" fill="none" stroke="#c8dff5" stroke-width="1.3" stroke-linecap="round"/>'
    )
    if state == "disabled":
        body = (
            f'<g opacity="0.68">{body}</g>'
            '<path d="M3.2 3.2 L20.8 20.8" stroke="#ffffff" stroke-width="3.8" stroke-linecap="round"/>'
            '<path d="M3.2 3.2 L20.8 20.8" stroke="#d23b2a" stroke-width="2.1" stroke-linecap="round"/>'
        )
    elif state == "new":
        body += blue_dot_badge(18.8, 5.2, 3.3)
    return svg_wrap(body)

def bluetooth_svg(active=True):
    rune = "M11.5 3.1 L11.5 20.7 L18.4 15.8 L5.8 7.8 M5.8 16.0 L18.4 8.0 L11.5 3.1"
    body = (
        f'<path d="{rune}" fill="none" stroke="#2a3138" stroke-width="3.8" stroke-linecap="round" stroke-linejoin="round"/>'
        f'<path d="{rune}" fill="none" stroke="#ffffff" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"/>'
    )
    if not active:
        body = (
            f'<g opacity="0.60">{body}</g>'
            '<path d="M3.4 3.4 L20.6 20.6" stroke="#ffffff" stroke-width="3.6" stroke-linecap="round"/>'
            '<path d="M3.4 3.4 L20.6 20.6" stroke="#d23b2a" stroke-width="2.0" stroke-linecap="round"/>'
        )
    return svg_wrap(body)

def battery_svg(level, charging=False, limited=False):
    fill_h = round(13.6 * max(0, min(100, level)) / 100.0, 2)
    fill_y = round(19.8 - fill_h, 2)
    fill_col = "#e04333" if (level <= 10 and not charging) else "#ffffff"
    parts = [
        '<rect x="8.8" y="1.8" width="6.4" height="2.6" rx="0.8" fill="#ffffff" stroke="#2a3138" stroke-width="1.3"/>',
        '<rect x="5.4" y="4.2" width="13.2" height="17.6" rx="1.6" fill="#2a3138" fill-opacity="0.55" stroke="#2a3138" stroke-width="1.5"/>',
        '<rect x="6.2" y="5.0" width="11.6" height="16.0" rx="1.0" fill="none" stroke="#ffffff" stroke-width="1.3"/>',
    ]
    if fill_h >= 0.8:
        parts.append(f'<rect x="7.7" y="{fill_y}" width="8.6" height="{fill_h}" rx="0.5" fill="{fill_col}"/>')
    if charging:
        parts.append(
            '<path d="M13.4 6.8 L8.6 13.6 L11.8 13.6 L10.6 19.6 L15.6 12.4 L12.3 12.4 Z" '
            'fill="#f7d147" stroke="#2a3138" stroke-width="1.15" stroke-linejoin="round"/>'
        )
    if limited:
        parts.append(blue_dot_badge(18.6, 5.8, 2.9))
    return svg_wrap("".join(parts))

def plugged_svg():
    return svg_wrap(
        '<path d="M8.6 2.6 L8.6 7.0 M15.4 2.6 L15.4 7.0" stroke="#2a3138" stroke-width="3.0" stroke-linecap="round"/>'
        '<path d="M8.6 2.6 L8.6 7.0 M15.4 2.6 L15.4 7.0" stroke="#ffffff" stroke-width="1.55" stroke-linecap="round"/>'
        '<path d="M5.6 7.0 L18.4 7.0 L18.4 11.4 C18.4 14.8 15.6 17.2 12.0 17.2 C8.4 17.2 5.6 14.8 5.6 11.4 Z" fill="#ffffff" stroke="#2a3138" stroke-width="1.5" stroke-linejoin="round"/>'
        '<path d="M12.0 17.2 L12.0 21.1" stroke="#2a3138" stroke-width="3.0" stroke-linecap="round"/>'
        '<path d="M12.0 17.2 L12.0 21.1" stroke="#ffffff" stroke-width="1.55" stroke-linecap="round"/>'
    )

def brightness_svg(mode):
    op = {"off": "0.35", "low": "0.58", "medium": "0.82", "high": "1.0"}[mode]
    rays = (
        "M12 2.6 L12 5.1 M12 18.9 L12 21.4 M2.6 12 L5.1 12 M18.9 12 L21.4 12 "
        "M5.35 5.35 L7.12 7.12 M16.88 16.88 L18.65 18.65 M18.65 5.35 L16.88 7.12 M7.12 16.88 L5.35 18.65"
    )
    fill = "#ffffff" if mode in ("medium", "high") else "#2a3138"
    return svg_wrap(
        f'<g opacity="{op}">'
        f'<path d="{rays}" stroke="#2a3138" stroke-width="2.8" stroke-linecap="round"/>'
        f'<path d="{rays}" stroke="#ffffff" stroke-width="1.45" stroke-linecap="round"/>'
        '</g>'
        f'<circle cx="12.0" cy="12.0" r="4.5" fill="{fill}" stroke="#2a3138" stroke-width="1.5"/>'
        '<circle cx="12.0" cy="12.0" r="3.5" fill="none" stroke="#ffffff" stroke-width="1.2"/>'
    )

def kbd_brightness_svg():
    return svg_wrap(
        '<path d="M12 3.6 L12 6.8 M6.0 6.0 L8.0 8.2 M18.0 6.0 L16.0 8.2 M2.8 11.2 L5.4 11.6 M21.2 11.2 L18.6 11.6" stroke="#2a3138" stroke-width="3.0" stroke-linecap="round"/>'
        '<path d="M12 3.6 L12 6.8 M6.0 6.0 L8.0 8.2 M18.0 6.0 L16.0 8.2 M2.8 11.2 L5.4 11.6 M21.2 11.2 L18.6 11.6" stroke="#ffffff" stroke-width="1.5" stroke-linecap="round"/>'
        '<rect x="2.2" y="15.0" width="19.6" height="6.4" rx="1.3" fill="#ffffff" stroke="#2a3138" stroke-width="1.4"/>'
        '<rect x="5.8" y="17.3" width="12.4" height="1.7" rx="0.55" fill="#2a3138"/>'
    )

def tiling_svg(on=True):
    # Windows 7 Aero tray contrast for the stock COSMIC tiling applet glyphs
    # (com.system76.CosmicAppletTiling.On / .Off / -symbolic): white tiles with the shared
    # #2a3138 halo, on the 24x24 tray grid.
    if on:
        tiles = [(2.6, 5.2, 9.2, 13.6), (13.4, 5.2, 8.0, 6.0), (13.4, 12.8, 8.0, 6.0)]
    else:
        tiles = [(2.6, 4.6, 11.0, 11.0), (10.4, 9.4, 11.0, 10.0)]
    halo = "".join(
        f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="1.4" fill="none" stroke="#2a3138" stroke-width="2.6" stroke-linejoin="round"/>'
        for (x, y, w, h) in tiles
    )
    body = "".join(
        f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="1.4" fill="#ffffff" stroke="#ffffff" stroke-width="0.6" stroke-linejoin="round"/>'
        for (x, y, w, h) in tiles
    )
    return svg_wrap(halo + body)

def chevron_svg(direction):
    paths = {
        "up": "M4.6 15.6 L12.0 8.2 L19.4 15.6",
        "down": "M4.6 8.4 L12.0 15.8 L19.4 8.4",
        "previous": "M15.6 4.6 L8.2 12.0 L15.6 19.4",
        "next": "M8.4 4.6 L15.8 12.0 L8.4 19.4",
    }
    d = paths[direction]
    return svg_wrap(
        f'<path d="{d}" fill="none" stroke="#2a3138" stroke-width="4.0" stroke-linecap="round" stroke-linejoin="round"/>'
        f'<path d="{d}" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/>'
    )

icons = {
    "network-wireless-signal-excellent-symbolic": wifi_svg(5),
    "network-wireless-signal-good-symbolic": wifi_svg(4),
    "network-wireless-signal-ok-symbolic": wifi_svg(3),
    "network-wireless-signal-weak-symbolic": wifi_svg(2),
    "network-wireless-signal-none-symbolic": wifi_svg(0, disconnected=True),
    "network-wireless-acquiring-symbolic": wifi_svg(2, acquiring=True),
    "network-wired-symbolic": wired_svg(),
    "network-wired-acquiring-symbolic": wired_svg(acquiring=True),
    "network-wired-disconnected-symbolic": wired_svg(disconnected=True),
    "network-vpn-symbolic": vpn_svg(),
    "airplane-mode-symbolic": airplane_svg(),
    "audio-volume-high-symbolic": speaker_svg(3),
    "audio-volume-medium-symbolic": speaker_svg(2),
    "audio-volume-low-symbolic": speaker_svg(1),
    "audio-volume-muted-symbolic": speaker_svg(0, muted=True),
    "microphone-sensitivity-high-symbolic": mic_svg(False),
    "microphone-sensitivity-muted-symbolic": mic_svg(True),
    "cosmic-applet-notification-symbolic": notif_svg("normal"),
    "cosmic-applet-notification-new-symbolic": notif_svg("new"),
    "cosmic-applet-notification-disabled-symbolic": notif_svg("disabled"),
    "cosmic-applet-bluetooth-active-symbolic": bluetooth_svg(True),
    "cosmic-applet-bluetooth-disabled-symbolic": bluetooth_svg(False),
    "plugged-into-power-symbolic": plugged_svg(),
    "cosmic-applet-battery-display-brightness-high-symbolic": brightness_svg("high"),
    "cosmic-applet-battery-display-brightness-medium-symbolic": brightness_svg("medium"),
    "cosmic-applet-battery-display-brightness-low-symbolic": brightness_svg("low"),
    "cosmic-applet-battery-display-brightness-off-symbolic": brightness_svg("off"),
    "keyboard-brightness-symbolic": kbd_brightness_svg(),
    "com.system76.CosmicAppletTiling.On": tiling_svg(True),
    "com.system76.CosmicAppletTiling.Off": tiling_svg(False),
    "com.system76.CosmicAppletTiling-symbolic": tiling_svg(True),
    "go-up-symbolic": chevron_svg("up"),
    "go-down-symbolic": chevron_svg("down"),
    "go-previous-symbolic": chevron_svg("previous"),
    "go-next-symbolic": chevron_svg("next"),
}

aliases = {
    "network-offline-symbolic": "network-wireless-signal-none-symbolic",
    "network-wireless-error-symbolic": "network-wireless-signal-none-symbolic",
    "network-wireless-disconnected-symbolic": "network-wireless-signal-none-symbolic",
    "network-wireless-offline-symbolic": "network-wireless-signal-none-symbolic",
    "audio-volume-overamplified-symbolic": "audio-volume-high-symbolic",
    "microphone-sensitivity-medium-symbolic": "microphone-sensitivity-high-symbolic",
    "microphone-sensitivity-low-symbolic": "microphone-sensitivity-high-symbolic",
    "notification-symbolic": "cosmic-applet-notification-symbolic",
    "notification-new-symbolic": "cosmic-applet-notification-new-symbolic",
    "notification-disabled-symbolic": "cosmic-applet-notification-disabled-symbolic",
    "bluetooth-active-symbolic": "cosmic-applet-bluetooth-active-symbolic",
    "bluetooth-disabled-symbolic": "cosmic-applet-bluetooth-disabled-symbolic",
    "bluetooth-symbolic": "cosmic-applet-bluetooth-active-symbolic",
    "display-brightness-symbolic": "cosmic-applet-battery-display-brightness-high-symbolic",
}

for lvl in (0, 5, 10, 20, 30, 35, 40, 50, 60, 65, 70, 80, 90, 100):
    for limited in (False, True):
        for charging in (False, True):
            lim_s = "limited-" if limited else ""
            chg_s = "charging-" if charging else ""
            icons[f"cosmic-applet-battery-level-{lvl}-{lim_s}{chg_s}symbolic"] = battery_svg(lvl, charging=charging, limited=limited)
    pad = f"{lvl:03d}"
    aliases[f"battery-{pad}"] = f"cosmic-applet-battery-level-{lvl}-symbolic"
    aliases[f"battery-{pad}-charging"] = f"cosmic-applet-battery-level-{lvl}-charging-symbolic"
aliases.update({
    "battery-symbolic": "cosmic-applet-battery-level-80-symbolic",
    "battery-low": "cosmic-applet-battery-level-20-symbolic",
    "battery-low-symbolic": "cosmic-applet-battery-level-20-symbolic",
    "battery-caution": "cosmic-applet-battery-level-10-symbolic",
    "battery-caution-symbolic": "cosmic-applet-battery-level-10-symbolic",
})

with tempfile.TemporaryDirectory() as tmp:
    for name, svg in icons.items():
        src = os.path.join(tmp, f"{name}.svg")
        with open(src, "w", encoding="utf-8") as f:
            f.write(svg)
        for sz in SIZES:
            dst = os.path.join(OUT, str(sz), f"{name}.png")
            subprocess.run(["rsvg-convert", "-d", "96", "-p", "96", "-w", str(sz), "-h", str(sz), "-o", dst, src], check=True)
    for dst_name, src_name in aliases.items():
        for sz in SIZES:
            link = os.path.join(OUT, str(sz), f"{dst_name}.png")
            if os.path.lexists(link):
                os.unlink(link)
            os.symlink(f"{src_name}.png", link)
PYEOF
    # Restore Windows 7 SVG device media-* art and archive actions dropped by the curation
    # step above (its media-*/document-* bans target monochrome playback/menu actions).
    for rel in ${lib.escapeShellArgs iconAliases.restore}; do
      src="${win7SvgRepo}/Source/''${rel%%/*}/svg/''${rel#*/}.svg"; dst="$THEME/scalable/$rel.svg"
      if [ ! -e "$dst" ]; then
        if [ -e "$src" ]; then cp -L "$src" "$dst"; chmod 644 "$dst"; else echo "missing Windows 7 source icon $rel" >&2; exit 1; fi
      fi
    done
    AERO_LIBRSVG="${lib.getLib librsvg}/lib/librsvg-2.so.2" AERO_CAIRO="${lib.getLib cairo}/lib/libcairo.so.2" AERO_GIO="${lib.getLib glib}/lib/libgio-2.0.so.0" AERO_GOBJECT="${lib.getLib glib}/lib/libgobject-2.0.so.0" python3 "${renderIconPngs}" "$THEME"
    # OpenXplorer ox-* colour icons (folders, places, mimetypes) -> Windows 7 Aero art.
    # OpenXplorer adds its bundled ox-* icons as an icon-theme resource path, which GTK
    # searches after the active theme, so a theme entry of the same name wins.
    # Monochrome ox-*-symbolic command-bar/menu glyphs are deliberately not mapped.
    ox_link() { # ox_link <context> <ox-name> <relative target>
      if [ -e "$THEME/scalable/$1/$3" ]; then ln -sfn "$3" "$THEME/scalable/$1/$2.svg"; else echo "missing Aero icon $1/$3 for $2" >&2; exit 1; fi
    }
    ox_link places ox-file-folder-flat folder.svg
    ox_link places ox-home-20-color user-home.svg
    ox_link places ox-desktop-20-color user-desktop.svg
    ox_link places ox-downloads-20-color folder-downloads.svg
    ox_link places ox-music-20-color folder-music.svg
    ox_link places ox-network-20-color network-workgroup.svg
    ox_link places ox-laptop-20-color ../devices/computer.svg
    ox_link actions ox-mail-20-color ../apps/mail.svg
    for z in 20 32 48; do
      ox_link mimetypes "ox-document-$z-color" text-x-generic.svg
      ox_link mimetypes "ox-document-text-$z-color" text-plain.svg
      ox_link mimetypes "ox-headphones-$z-color" audio-x-generic.svg
      ox_link mimetypes "ox-image-$z-color" image-x-generic.svg
      ox_link mimetypes "ox-table-$z-color" libreoffice-oasis-spreadsheet.svg
      ox_link mimetypes "ox-video-$z-color" video-x-generic.svg
    done
    for z in 20 24; do ox_link mimetypes "ox-code-$z-color" text-x-script.svg; done
    # Cross-framework aliases (nix/lib/icon-aliases.nix): Freedesktop standard names,
    # GNOME 2 / MATE / KDE / Xfce legacy names and toolkit-specific names -> Windows 7 Aero art.
    # Linked in scalable/ and in every fixed-size PNG directory so GTK 3, GTK 4, Qt 5/6 and COSMIC
    # resolve them inside this theme instead of falling through Inherits to Adwaita/Breeze/hicolor.
    aero_alias() { # aero_alias <context> <alias> <target context/file.svg>
      local ctx="$1" name="$2" tctx="''${3%%/*}" tfile="''${3#*/}" tb="''${3#*/}"
      case "$name" in *-symbolic*) echo "refusing symbolic alias $name" >&2; exit 1 ;; esac
      tb="''${tb%.svg}"
      # A dangling source symlink (e.g. inode-symlink) does not count as present; replace it.
      if [ -e "$THEME/scalable/$ctx/$name.svg" ]; then return 0; fi
      if [ -L "$THEME/scalable/$ctx/$name.svg" ]; then rm "$THEME/scalable/$ctx/$name.svg"; fi
      if [ ! -e "$THEME/scalable/$tctx/$tfile" ]; then echo "missing Aero icon $3 for $name" >&2; exit 1; fi
      mkdir -p "$THEME/scalable/$ctx"
      if [ "$ctx" = "$tctx" ]; then ln -s "$tfile" "$THEME/scalable/$ctx/$name.svg"; else ln -s "../../scalable/$tctx/$tfile" "$THEME/scalable/$ctx/$name.svg"; fi
      for z in 16 22 24 32 48; do
        if [ -e "$THEME/$tctx/$z/$tb.png" ] && [ ! -e "$THEME/$ctx/$z/$name.png" ]; then
          mkdir -p "$THEME/$ctx/$z"
          if [ "$ctx" = "$tctx" ]; then ln -s "$tb.png" "$THEME/$ctx/$z/$name.png"; else ln -s "../../$tctx/$z/$tb.png" "$THEME/$ctx/$z/$name.png"; fi
        fi
      done
    }
    while read -r ctx name target; do aero_alias "$ctx" "$name" "$target"; done <<'ALIASES'
${iconAliasLines}
ALIASES
    # OpenXplorer aliases also get fixed-size PNG links (ox_link above only writes scalable/).
    for f in "$THEME"/scalable/{places,actions,mimetypes}/ox-*.svg; do
      n="$(basename "$f" .svg)"; ctx="$(basename "$(dirname "$f")")"; t="$(readlink "$f")"
      tctx="$ctx"; case "$t" in ../*) tctx="$(basename "$(dirname "$t")")" ;; esac; tb="$(basename "$t" .svg)"
      for z in 16 22 24 32 48; do
        if [ -e "$THEME/$tctx/$z/$tb.png" ] && [ ! -e "$THEME/$ctx/$z/$n.png" ]; then
          if [ "$ctx" = "$tctx" ]; then ln -s "$tb.png" "$THEME/$ctx/$z/$n.png"; else ln -s "../../$tctx/$z/$tb.png" "$THEME/$ctx/$z/$n.png"; fi
        fi
      done
    done
    printf '%s' ${lib.escapeShellArg indexThemeText} > "$THEME/index.theme"; find -L "$THEME" -type l -delete; gtk-update-icon-cache --force "$THEME"
    runHook postInstall
  '';
  meta = { description = "Windows 7 SVG icon theme (blackcrack/windows-7-svg-with-extras), Win7OS-cursors, Windows 7 sounds, and Segoe UI fonts"; license = lib.licenses.agpl3Only; platforms = lib.platforms.linux; };
}
