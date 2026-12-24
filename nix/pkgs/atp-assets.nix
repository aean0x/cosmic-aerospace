{ lib, stdenvNoCC, fetchFromGitLab, fetchFromGitHub, fetchurl, gtk3, librsvg, gzip, python3 }:

let
  common = import ../lib/common.nix;
  atpRepo = common.aerothemeplasmaSrc fetchFromGitLab;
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
    [ "status/16" 16 "Status" 8 16 "Fixed" ] [ "status/22" 22 "Status" 17 24 "Fixed" ] [ "status/32" 32 "Status" 25 48 "Fixed" ]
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
  nativeBuildInputs = [ gtk3 librsvg gzip (python3.withPackages (ps: [ ps.pillow ])) ];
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
    mkdir -p "$THEME/scalable/actions" "$THEME"/status/{16,22,32} "$THEME"/{preferences,devices,mimetypes}/32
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
    rm -f "$THEME"/scalable/status/{network-wireless-*,network-wired-*,network-offline,audio-volume-*,cosmic-applet-notification*,display-brightness,battery-*}-symbolic.svg
    tmp="$(mktemp -d)"; gzip -cd "${atpRepo}/plasma/desktoptheme/Seven-Black/icons/network.svgz" > "$tmp/network.svg"
    draw_svg() { printf '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">%s</svg>' "$3" > "$tmp/$2.svg"; rsvg-convert -w "$1" -h "$1" -o "$THEME/status/$1/$2" "$tmp/$2.svg"; }
    draw_wifi() {
      local sz="$1" out="$2" act="$3" rx="$4" b="" i=0 x h t op
      for sp in "0 4" "3 6" "6 8" "9 10" "12 12"; do read -r x h <<< "$sp"; t=$((14 - h)); op=""; if [ "$i" -ge "$act" ]; then op=' fill-opacity="0.28"'; fi; b+="<rect x=\"$x\" y=\"$t\" width=\"3\" height=\"$h\" fill=\"#52565a\"/><rect x=\"$((x+1))\" y=\"$((t+1))\" width=\"1\" height=\"$(($h-2))\" fill=\"#ffffff\"$op/>"; i=$((i+1)); done
      if [ "$rx" = 1 ]; then b+='<path d="M10 10 L15 15 M15 10 L10 15" stroke="#d23b2a" stroke-width="1.6" stroke-linecap="square"/>'; fi
      draw_svg "$sz" "$out" "$b"
    }
    draw_spk() {
      local sz="$1" out="$2" w="$3" m="$4" b='<path d="M1.5 6 L4.6 6 L8.2 2.8 L8.2 13.2 L4.6 10 L1.5 10 Z" fill="#ffffff" stroke="#2a3138" stroke-width="1.1" stroke-linejoin="round"/>'
      if [ "$m" = 1 ]; then b+='<circle cx="12.5" cy="11.5" r="3.1" fill="#d23b2a" stroke="#4a1510" stroke-width="0.7"/><path d="M11.1 10.1 L13.9 12.9 M13.9 10.1 L11.1 12.9" stroke="#ffffff" stroke-width="1.2" stroke-linecap="round"/>'
      else
        if [ "$w" -ge 1 ]; then b+='<path d="M10.1 6.0 A2.7 2.7 0 0 1 10.1 10.0" fill="none" stroke="#3c4248" stroke-width="2.1" stroke-linecap="round"/><path d="M10.1 6.0 A2.7 2.7 0 0 1 10.1 10.0" fill="none" stroke="#ffffff" stroke-width="1.15" stroke-linecap="round"/>'; fi
        if [ "$w" -ge 2 ]; then b+='<path d="M11.9 4.3 A4.8 4.8 0 0 1 11.9 11.7" fill="none" stroke="#3c4248" stroke-width="2.1" stroke-linecap="round"/><path d="M11.9 4.3 A4.8 4.8 0 0 1 11.9 11.7" fill="none" stroke="#ffffff" stroke-width="1.15" stroke-linecap="round"/>'; fi
        if [ "$w" -ge 3 ]; then b+='<path d="M13.6 2.6 A7.0 7.0 0 0 1 13.6 13.4" fill="none" stroke="#3c4248" stroke-width="2.1" stroke-linecap="round"/><path d="M13.6 2.6 A7.0 7.0 0 0 1 13.6 13.4" fill="none" stroke="#ffffff" stroke-width="1.15" stroke-linecap="round"/>'; fi
      fi; draw_svg "$sz" "$out" "$b"
    }
    draw_notif() {
      local bell='M8 1.1 C8.75 1.1 9.25 1.6 9.25 2.25 L9.25 2.75 C11.55 3.35 12.75 5.15 12.75 7.7 L12.75 10.25 L14.35 12.35 C14.6 12.7 14.4 13.2 13.95 13.2 L2.05 13.2 C1.6 13.2 1.4 12.7 1.65 12.35 L3.25 10.25 L3.25 7.7 C3.25 5.15 4.45 3.35 6.75 2.75 L6.75 2.25 C6.75 1.6 7.25 1.1 8 1.1 Z'
      local b="<path d=\"$bell\" fill=\"#2a3138\" stroke=\"#2a3138\" stroke-width=\"1.3\" stroke-linejoin=\"round\"/><circle cx=\"8\" cy=\"14.35\" r=\"1.55\" fill=\"#ffffff\" stroke=\"#2a3138\" stroke-width=\"0.9\"/><path d=\"$bell\" fill=\"#ffffff\" stroke=\"#ffffff\" stroke-width=\"0.2\" stroke-linejoin=\"round\"/><path d=\"M5.0 7.9 C5.0 6.0 5.7 4.75 6.9 4.25\" fill=\"none\" stroke=\"#d6e6f5\" stroke-width=\"0.9\" stroke-linecap=\"round\"/>"
      if [ "$3" = disabled ]; then b="<g opacity=\"0.72\">$b</g><path d=\"M2.2 2.0 L13.8 14.4\" stroke=\"#ffffff\" stroke-width=\"3.0\" stroke-linecap=\"round\"/><path d=\"M2.2 2.0 L13.8 14.4\" stroke=\"#d23b2a\" stroke-width=\"1.7\" stroke-linecap=\"round\"/>"
      elif [ "$3" = new ]; then b+='<circle cx="12.9" cy="3.6" r="2.7" fill="#2e8ce6" stroke="#ffffff" stroke-width="1.0"/>'; fi
      draw_svg "$1" "$2" "$b"
    }
    for sz in 16 22 32; do
      for p in excellent:5:0 good:4:0 ok:3:0 weak:2:0 none:0:1; do IFS=: read -r n a x <<< "$p"; draw_wifi "$sz" "network-wireless-signal-$n-symbolic.png" "$a" "$x"; done
      for n in network-offline network-wireless-error network-wireless-disconnected network-wireless-offline; do draw_wifi "$sz" "$n-symbolic.png" 0 1; done
      draw_wifi "$sz" network-wireless-acquiring-symbolic.png 2 0
      for p in network-wired-activated:network-wired-symbolic.png network-wired-activated:network-wired-acquiring-symbolic.png network-wired:network-wired-disconnected-symbolic.png; do rsvg-convert -w "$sz" -h "$sz" -i "''${p%%:*}" -o "$THEME/status/$sz/''${p#*:}" "$tmp/network.svg"; done
      for p in overamplified:3:0 high:3:0 medium:2:0 low:1:0 muted:0:1; do IFS=: read -r n w m <<< "$p"; draw_spk "$sz" "audio-volume-$n-symbolic.png" "$w" "$m"; done
      for pref in notification cosmic-applet-notification; do draw_notif "$sz" "$pref-symbolic.png" normal; draw_notif "$sz" "$pref-new-symbolic.png" new; draw_notif "$sz" "$pref-disabled-symbolic.png" disabled; done
      for p in activated:active inactive:disabled; do s="$THEME/scalable/preferences/preferences-system-bluetooth-''${p%%:*}.svg"; if [ -f "$s" ]; then rsvg-convert -w "$sz" -h "$sz" -o "$THEME/status/$sz/bluetooth-''${p#*:}-symbolic.png" "$s"; fi; done
      rsvg-convert -w "$sz" -h "$sz" -o "$tmp/disp-$sz.png" "$THEME/scalable/devices/video-display.svg"
      for n in display-brightness plugged-into-power cosmic-applet-battery-display-brightness-{low,medium,high,off}; do cp "$tmp/disp-$sz.png" "$THEME/status/$sz/$n-symbolic.png"; done
    done
    for lvl in 0 10 20 30 40 50 60 70 80 90 100; do
      pad=$(printf '%03d' "$lvl")
      for sz in 16 22; do for suf in "" "-charging"; do s="$THEME/scalable/status/battery-$pad$suf.svg"; if [ -f "$s" ]; then rsvg-convert -w "$sz" -h "$sz" -o "$THEME/status/$sz/battery-$pad$suf.png" "$s"; ln -sfn "battery-$pad$suf.png" "$THEME/status/$sz/cosmic-applet-battery-level-$lvl$suf-symbolic.png"; fi; done; done
    done
    for p in 5:0 35:30 65:60; do pad=$(printf '%03d' "''${p#*:}"); for sz in 16 22; do for suf in "" "-charging"; do if [ -f "$THEME/status/$sz/battery-$pad$suf.png" ]; then ln -sfn "battery-$pad$suf.png" "$THEME/status/$sz/cosmic-applet-battery-level-''${p%%:*}$suf-symbolic.png"; fi; done; done; done
    rm -rf "$tmp"; printf '%s' ${lib.escapeShellArg indexThemeText} > "$THEME/index.theme"; find -L "$THEME" -type l -delete; gtk-update-icon-cache --force "$THEME"
    runHook postInstall
  '';
  meta = { description = "Windows 7 SVG icon theme (blackcrack/windows-7-svg-with-extras), Win7OS-cursors, Windows 7 sounds, and Segoe UI fonts"; license = lib.licenses.agpl3Only; platforms = lib.platforms.linux; };
}
