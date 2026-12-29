#!/usr/bin/env bash
# Build the Arch Linux rolling ABI builder image.
set -euo pipefail
sed -i 's/^DownloadUser/#DownloadUser/; s/^#DisableSandboxSyscalls/DisableSandboxSyscalls/' /etc/pacman.conf
pacman -Syu --noconfirm --needed
pacman -S --noconfirm --needed \
  base-devel rust cargo just git pkgconf file \
  openssl wayland wayland-protocols libxkbcommon libxkbcommon-x11 systemd-libs \
  libinput seatd mesa libdisplay-info pixman libxcb \
  dbus pipewire libpulse alsa-lib fontconfig freetype2 \
  gtk3 gtk4 libadwaita glib2 sqlite libsoup3 \
  gstreamer gst-plugins-base-libs gdk-pixbuf2 pango graphene cairo \
  dav1d pciutils acl libcap zlib xz bzip2 zstd \
  python3
pacman -Scc --noconfirm
