{ lib, stdenvNoCC, fetchFromGitLab, fetchFromGitHub, fetchurl, gtk3, librsvg, python3 }:

let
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
  indexDirs = [
    [ "status/16" 16 "Status" 8 18 "Fixed" ] [ "status/22" 22 "Status" 19 22 "Fixed" ] [ "status/24" 24 "Status" 23 28 "Fixed" ] [ "status/32" 32 "Status" 29 40 "Fixed" ] [ "status/48" 48 "Status" 41 64 "Fixed" ]
    [ "preferences/32" 32 "Categories" 16 64 "Scalable" ] [ "devices/32" 32 "Devices" 16 64 "Scalable" ] [ "mimetypes/32" 32 "MimeTypes" 16 64 "Scalable" ]
    [ "scalable/apps" 128 "Applications" 8 256 "Scalable" ] [ "scalable/places" 128 "Places" 8 256 "Scalable" ] [ "scalable/categories" 128 "Categories" 8 256 "Scalable" ]
    [ "scalable/preferences" 128 "Categories" 8 256 "Scalable" ] [ "scalable/devices" 128 "Devices" 8 256 "Scalable" ] [ "scalable/mimetypes" 128 "MimeTypes" 8 256 "Scalable" ]
    [ "scalable/emblems" 128 "Emblems" 8 256 "Scalable" ] [ "scalable/emotes" 128 "Emotes" 8 256 "Scalable" ] [ "scalable/status" 128 "Status" 8 256 "Scalable" ] [ "scalable/actions" 128 "Actions" 8 256 "Scalable" ]
  ];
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
#   safe optical glyph box: x in [2.0, 22.0], y in [2.0, 22.0] (2.0u margin on all 4 sides)
#   shared baseline: y = 21.6 (with outline) so every tray icon sits on one dead-straight line
#   matching 96 DPI rasterization at 16, 22, 24, 32, and 48 px
#   Win7 Aero tray contrast: crisp #ffffff glyph with #2a3138 dark halo (legible on both
#   translucent dark Superbar glass and light #F0F0F0 popups without SVG tinting).
OUT, SIZES = sys.argv[1], (16, 22, 24, 32, 48)

def svg_wrap(body):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">{body}</svg>'

def red_x_badge(cx=17.8, cy=16.8, r=3.7):
    d = r * 0.46
    return (
        f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="#d23b2a" stroke="#4a1510" stroke-width="0.9"/>'
        f'<path d="M{cx-d:.2f} {cy-d:.2f} L{cx+d:.2f} {cy+d:.2f} M{cx+d:.2f} {cy-d:.2f} L{cx-d:.2f} {cy+d:.2f}" '
        f'stroke="#ffffff" stroke-width="1.65" stroke-linecap="round"/>'
    )

def blue_dot_badge(cx=18.2, cy=5.8, r=3.1):
    return f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="#2e8ce6" stroke="#ffffff" stroke-width="1.2"/>'

def wifi_svg(active_bars, disconnected=False, acquiring=False):
    parts = []
    for i, (x, h) in enumerate(((2.4, 5.6), (6.4, 8.6), (10.4, 11.6), (14.4, 14.6), (18.4, 18.2))):
        y = 21.2 - h
        op = "" if i < active_bars else ' fill-opacity="0.28"'
        parts.append(
            f'<rect x="{x:.1f}" y="{y:.1f}" width="3.2" height="{h:.1f}" rx="0.5" fill="#2a3138"/>'
            f'<rect x="{x+0.8:.1f}" y="{y+0.8:.1f}" width="1.6" height="{h-1.6:.1f}" fill="#ffffff"{op}/>'
        )
    if disconnected:
        parts.append(red_x_badge(17.8, 17.2, 3.6))
    elif acquiring:
        parts.append(blue_dot_badge(6.2, 6.2, 2.8))
    return svg_wrap("".join(parts))

def wired_svg(disconnected=False, acquiring=False):
    body = (
        '<path d="M5.0 13.8 L5.0 10.6 C5.0 8.6 6.0 7.6 7.8 7.6 L9.0 7.6" fill="none" stroke="#2a3138" stroke-width="2.6" stroke-linecap="round"/>'
        '<path d="M5.0 13.8 L5.0 10.6 C5.0 8.6 6.0 7.6 7.8 7.6 L9.0 7.6" fill="none" stroke="#ffffff" stroke-width="1.2" stroke-linecap="round"/>'
        '<rect x="2.6" y="13.4" width="4.8" height="7.4" rx="1.0" fill="#ffffff" stroke="#2a3138" stroke-width="1.2"/>'
        '<rect x="4.0" y="15.0" width="2.0" height="2.6" fill="#2a3138"/>'
        '<rect x="8.2" y="3.2" width="13.0" height="10.8" rx="1.4" fill="#ffffff" stroke="#2a3138" stroke-width="1.3"/>'
        '<rect x="9.9" y="4.9" width="9.6" height="7.4" rx="0.6" fill="#4f8cc9" stroke="#2a3138" stroke-width="0.7"/>'
        '<rect x="13.4" y="14.0" width="2.6" height="3.8" fill="#ffffff" stroke="#2a3138" stroke-width="1.1"/>'
        '<rect x="10.4" y="17.6" width="8.6" height="3.0" rx="0.9" fill="#ffffff" stroke="#2a3138" stroke-width="1.2"/>'
    )
    if disconnected:
        body += red_x_badge(17.8, 17.2, 3.6)
    elif acquiring:
        body += blue_dot_badge(18.2, 5.8, 2.8)
    return svg_wrap(body)

def vpn_svg():
    return svg_wrap(
        '<rect x="2.8" y="3.4" width="12.4" height="10.4" rx="1.4" fill="#ffffff" stroke="#2a3138" stroke-width="1.3"/>'
        '<rect x="4.5" y="5.1" width="9.0" height="7.0" rx="0.6" fill="#4f8cc9" stroke="#2a3138" stroke-width="0.7"/>'
        '<rect x="7.7" y="13.8" width="2.6" height="3.8" fill="#ffffff" stroke="#2a3138" stroke-width="1.1"/>'
        '<rect x="4.8" y="17.4" width="8.4" height="3.0" rx="0.9" fill="#ffffff" stroke="#2a3138" stroke-width="1.2"/>'
        '<path d="M14.7 12.6 L14.7 10.6 A2.4 2.4 0 0 1 19.5 10.6 L19.5 12.6" fill="none" stroke="#2a3138" stroke-width="2.6" stroke-linecap="round"/>'
        '<path d="M14.7 12.6 L14.7 10.6 A2.4 2.4 0 0 1 19.5 10.6 L19.5 12.6" fill="none" stroke="#ffffff" stroke-width="1.3" stroke-linecap="round"/>'
        '<rect x="13.2" y="12.4" width="7.8" height="8.4" rx="1.2" fill="#f7d147" stroke="#2a3138" stroke-width="1.2"/>'
        '<circle cx="17.1" cy="16.4" r="1.1" fill="#2a3138"/>'
    )

def airplane_svg():
    return svg_wrap(
        '<path d="M12.0 2.8 C12.9 2.8 13.5 3.4 13.5 4.3 L13.5 8.8 L20.8 13.2 L20.8 15.2 L13.5 13.0 L13.5 17.6 L16.2 19.6 L16.2 21.0 L12.0 19.8 L7.8 21.0 L7.8 19.6 L10.5 17.6 L10.5 13.0 L3.2 15.2 L3.2 13.2 L10.5 8.8 L10.5 4.3 C10.5 3.4 11.1 2.8 12.0 2.8 Z" '
        'fill="#ffffff" stroke="#2a3138" stroke-width="1.4" stroke-linejoin="round"/>'
    )

def speaker_svg(waves, muted=False):
    body = '<path d="M2.8 8.8 L6.6 8.8 L11.0 4.2 L11.0 19.8 L6.6 15.2 L2.8 15.2 Z" fill="#ffffff" stroke="#2a3138" stroke-width="1.5" stroke-linejoin="round"/>'
    if muted:
        body += red_x_badge(17.6, 17.0, 3.8)
    else:
        # Concentric circular arcs centered at speaker mouth (11.0, 12.0), -45..+45 deg,
        # apex x = 11.0 + r <= 20.4 (+ 1.3 half-stroke = 21.7 <= 22.0).
        arcs = (
            (1, "M13.55 9.45 A3.6 3.6 0 0 1 13.55 14.55"),
            (2, "M15.60 7.40 A6.5 6.5 0 0 1 15.60 16.60"),
            (3, "M17.65 5.35 A9.4 9.4 0 0 1 17.65 18.65"),
        )
        for lvl, d in arcs:
            if waves >= lvl:
                body += (
                    f'<path d="{d}" fill="none" stroke="#2a3138" stroke-width="2.6" stroke-linecap="round"/>'
                    f'<path d="{d}" fill="none" stroke="#ffffff" stroke-width="1.4" stroke-linecap="round"/>'
                )
    return svg_wrap(body)

def mic_svg(muted=False):
    body = (
        '<rect x="9.0" y="3.0" width="6.0" height="10.4" rx="3.0" fill="#ffffff" stroke="#2a3138" stroke-width="1.4"/>'
        '<path d="M6.4 10.6 A5.6 5.6 0 0 0 17.6 10.6" fill="none" stroke="#2a3138" stroke-width="2.8" stroke-linecap="round"/>'
        '<path d="M6.4 10.6 A5.6 5.6 0 0 0 17.6 10.6" fill="none" stroke="#ffffff" stroke-width="1.4" stroke-linecap="round"/>'
        '<path d="M12.0 16.4 L12.0 20.4 M8.4 20.4 L15.6 20.4" fill="none" stroke="#2a3138" stroke-width="2.8" stroke-linecap="round"/>'
        '<path d="M12.0 16.4 L12.0 20.4 M8.4 20.4 L15.6 20.4" fill="none" stroke="#ffffff" stroke-width="1.4" stroke-linecap="round"/>'
    )
    if muted:
        body = (
            f'<g opacity="0.68">{body}</g>'
            '<path d="M4.0 4.0 L20.0 20.0" stroke="#ffffff" stroke-width="3.6" stroke-linecap="round"/>'
            '<path d="M4.0 4.0 L20.0 20.0" stroke="#d23b2a" stroke-width="2.0" stroke-linecap="round"/>'
        )
    return svg_wrap(body)

def notif_svg(state):
    bell = (
        "M12.0 2.8 C12.9 2.8 13.5 3.4 13.5 4.2 L13.5 4.8 "
        "C16.3 5.5 17.8 7.8 17.8 11.0 L17.8 14.3 L19.8 16.8 "
        "C20.1 17.2 19.8 17.8 19.3 17.8 L4.7 17.8 C4.2 17.8 3.9 17.2 4.2 16.8 "
        "L6.2 14.3 L6.2 11.0 C6.2 7.8 7.7 5.5 10.5 4.8 L10.5 4.2 "
        "C10.5 3.4 11.1 2.8 12.0 2.8 Z"
    )
    body = (
        f'<circle cx="12.0" cy="19.1" r="1.9" fill="#ffffff" stroke="#2a3138" stroke-width="1.2"/>'
        f'<path d="{bell}" fill="#ffffff" stroke="#2a3138" stroke-width="1.4" stroke-linejoin="round"/>'
        '<path d="M8.3 11.2 C8.3 8.8 9.2 7.2 10.7 6.5" fill="none" stroke="#c8dff5" stroke-width="1.15" stroke-linecap="round"/>'
    )
    if state == "disabled":
        body = (
            f'<g opacity="0.68">{body}</g>'
            '<path d="M4.0 4.0 L20.0 20.0" stroke="#ffffff" stroke-width="3.6" stroke-linecap="round"/>'
            '<path d="M4.0 4.0 L20.0 20.0" stroke="#d23b2a" stroke-width="2.0" stroke-linecap="round"/>'
        )
    elif state == "new":
        body += blue_dot_badge(18.2, 5.8, 3.1)
    return svg_wrap(body)

def bluetooth_svg(active=True):
    rune = "M11.6 4.0 L11.6 20.0 L17.6 15.6 L6.6 8.2 M6.6 15.8 L17.6 8.4 L11.6 4.0"
    body = (
        f'<path d="{rune}" fill="none" stroke="#2a3138" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"/>'
        f'<path d="{rune}" fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>'
    )
    if not active:
        body = (
            f'<g opacity="0.60">{body}</g>'
            '<path d="M4.2 4.2 L19.8 19.8" stroke="#ffffff" stroke-width="3.4" stroke-linecap="round"/>'
            '<path d="M4.2 4.2 L19.8 19.8" stroke="#d23b2a" stroke-width="1.9" stroke-linecap="round"/>'
        )
    return svg_wrap(body)

def battery_svg(level, charging=False, limited=False):
    fill_h = round(12.4 * max(0, min(100, level)) / 100.0, 2)
    fill_y = round(19.2 - fill_h, 2)
    fill_col = "#e04333" if (level <= 10 and not charging) else "#ffffff"
    parts = [
        '<rect x="9.2" y="2.6" width="5.6" height="2.4" rx="0.7" fill="#ffffff" stroke="#2a3138" stroke-width="1.2"/>',
        '<rect x="6.2" y="4.8" width="11.6" height="16.2" rx="1.5" fill="#2a3138" fill-opacity="0.55" stroke="#2a3138" stroke-width="1.4"/>',
        '<rect x="6.9" y="5.5" width="10.2" height="14.8" rx="1.0" fill="none" stroke="#ffffff" stroke-width="1.2"/>',
    ]
    if fill_h >= 0.8:
        parts.append(f'<rect x="8.3" y="{fill_y}" width="7.4" height="{fill_h}" rx="0.5" fill="{fill_col}"/>')
    if charging:
        parts.append(
            '<path d="M13.2 7.2 L9.0 13.4 L11.9 13.4 L10.8 18.8 L15.2 12.2 L12.2 12.2 Z" '
            'fill="#f7d147" stroke="#2a3138" stroke-width="1.1" stroke-linejoin="round"/>'
        )
    if limited:
        parts.append(blue_dot_badge(18.2, 6.2, 2.7))
    return svg_wrap("".join(parts))

def plugged_svg():
    return svg_wrap(
        '<path d="M9.0 3.6 L9.0 7.6 M15.0 3.6 L15.0 7.6" stroke="#2a3138" stroke-width="2.8" stroke-linecap="round"/>'
        '<path d="M9.0 3.6 L9.0 7.6 M15.0 3.6 L15.0 7.6" stroke="#ffffff" stroke-width="1.4" stroke-linecap="round"/>'
        '<path d="M6.4 7.6 L17.6 7.6 L17.6 11.4 C17.6 14.4 15.2 16.6 12.0 16.6 C8.8 16.6 6.4 14.4 6.4 11.4 Z" fill="#ffffff" stroke="#2a3138" stroke-width="1.4" stroke-linejoin="round"/>'
        '<path d="M12.0 16.6 L12.0 20.4" stroke="#2a3138" stroke-width="2.8" stroke-linecap="round"/>'
        '<path d="M12.0 16.6 L12.0 20.4" stroke="#ffffff" stroke-width="1.4" stroke-linecap="round"/>'
    )

def brightness_svg(mode):
    op = {"off": "0.35", "low": "0.58", "medium": "0.82", "high": "1.0"}[mode]
    rays = (
        "M12 3.6 L12 5.8 M12 18.2 L12 20.4 M3.6 12 L5.8 12 M18.2 12 L20.4 12 "
        "M6.06 6.06 L7.62 7.62 M16.38 16.38 L17.94 17.94 M17.94 6.06 L16.38 7.62 M7.62 16.38 L6.06 17.94"
    )
    fill = "#ffffff" if mode in ("medium", "high") else "#2a3138"
    return svg_wrap(
        f'<g opacity="{op}">'
        f'<path d="{rays}" stroke="#2a3138" stroke-width="2.6" stroke-linecap="round"/>'
        f'<path d="{rays}" stroke="#ffffff" stroke-width="1.35" stroke-linecap="round"/>'
        '</g>'
        f'<circle cx="12.0" cy="12.0" r="4.1" fill="{fill}" stroke="#2a3138" stroke-width="1.4"/>'
        '<circle cx="12.0" cy="12.0" r="3.2" fill="none" stroke="#ffffff" stroke-width="1.15"/>'
    )

def kbd_brightness_svg():
    return svg_wrap(
        '<path d="M12 4.6 L12 7.4 M6.6 6.8 L8.4 8.8 M17.4 6.8 L15.6 8.8 M3.6 11.4 L6.0 11.8 M20.4 11.4 L18.0 11.8" stroke="#2a3138" stroke-width="2.8" stroke-linecap="round"/>'
        '<path d="M12 4.6 L12 7.4 M6.6 6.8 L8.4 8.8 M17.4 6.8 L15.6 8.8 M3.6 11.4 L6.0 11.8 M20.4 11.4 L18.0 11.8" stroke="#ffffff" stroke-width="1.4" stroke-linecap="round"/>'
        '<rect x="3.2" y="14.6" width="17.6" height="5.4" rx="1.2" fill="#ffffff" stroke="#2a3138" stroke-width="1.3"/>'
        '<rect x="6.4" y="16.6" width="11.2" height="1.5" rx="0.5" fill="#2a3138"/>'
    )

def chevron_svg(direction):
    paths = {
        "up": "M5.4 15.2 L12.0 8.6 L18.6 15.2",
        "down": "M5.4 8.8 L12.0 15.4 L18.6 8.8",
        "previous": "M15.2 5.4 L8.6 12.0 L15.2 18.6",
        "next": "M8.8 5.4 L15.4 12.0 L8.8 18.6",
    }
    d = paths[direction]
    return svg_wrap(
        f'<path d="{d}" fill="none" stroke="#2a3138" stroke-width="3.8" stroke-linecap="round" stroke-linejoin="round"/>'
        f'<path d="{d}" fill="none" stroke="#ffffff" stroke-width="2.0" stroke-linecap="round" stroke-linejoin="round"/>'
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
    printf '%s' ${lib.escapeShellArg indexThemeText} > "$THEME/index.theme"; find -L "$THEME" -type l -delete; gtk-update-icon-cache --force "$THEME"
    runHook postInstall
  '';
  meta = { description = "Windows 7 SVG icon theme (blackcrack/windows-7-svg-with-extras), Win7OS-cursors, Windows 7 sounds, and Segoe UI fonts"; license = lib.licenses.agpl3Only; platforms = lib.platforms.linux; };
}
