#!/usr/bin/env bash
# Build the openSUSE Tumbleweed ABI builder image.
set -euo pipefail
zypper --non-interactive --gpg-auto-import-keys refresh
# Single-ID userns cannot chown /var/spool/lpd to the lp user; register the
# user-creation helper in the RPM DB only, then install the build packages.
mkdir -p /tmp/users-db
zypper --non-interactive --gpg-auto-import-keys --pkg-cache-dir /tmp/users-db download system-user-lp dbus-1-daemon >/dev/null
rpm -i --justdb --nodeps --noscripts /tmp/users-db/*/*/*.rpm
rm -rf /tmp/users-db
zypper --non-interactive --gpg-auto-import-keys install --no-recommends -y \
  gcc gcc-c++ make git patch just rust cargo pkgconf-pkg-config file python313 libseat1 \
  libopenssl-devel wayland-devel wayland-protocols-devel libxkbcommon-devel \
  libxkbcommon-x11-devel systemd-devel libinput-devel \
  libgbm-devel Mesa-libEGL-devel Mesa-libGLESv2-devel libdisplay-info-devel \
  libxcb-devel dbus-1-devel pipewire-devel alsa-devel \
  fontconfig-devel freetype2-devel gtk3-devel gtk4-devel \
  libadwaita-devel glib2-devel sqlite3-devel libsoup-devel \
  gstreamer-devel gstreamer-plugins-base-devel gdk-pixbuf-devel pango-devel \
  libgraphene-devel cairo-devel dav1d-devel pciutils-devel libacl-devel \
  libcap-devel zlib-devel xz-devel libbz2-devel libzstd-devel \
  libpulse-devel libpixman-1-0-devel
# libseat1 ships the runtime library without a -devel package on Tumbleweed.
mkdir -p /usr/lib64/pkgconfig
ln -sf /usr/lib64/libseat.so.1 /usr/lib64/libseat.so
cat > /usr/lib64/pkgconfig/libseat.pc <<'PC'
prefix=/usr
exec_prefix=${prefix}
libdir=/usr/lib64
includedir=${prefix}/include

Name: libseat
Description: seat management library
Version: 0.9.3
Libs: -L${libdir} -lseat
Cflags:
PC
zypper clean --all
