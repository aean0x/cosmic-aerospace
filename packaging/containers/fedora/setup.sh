#!/usr/bin/env bash
# Build the Fedora 45 ABI builder image.
set -euo pipefail
# Single-ID userns cannot chown package files to the lp group. Register
# cups-filesystem in the RPM DB only; its empty /etc/cups directories are not needed to build.
mkdir -p /tmp/cups-db
dnf -y download --destdir=/tmp/cups-db cups-filesystem >/dev/null
rpm -i --justdb --nodeps --noscripts /tmp/cups-db/*.rpm
rm -rf /tmp/cups-db
dnf -y install --setopt=install_weak_deps=False \
  gcc gcc-c++ make git patch just rust cargo pkgconf-pkg-config file python3 \
  openssl-devel wayland-devel wayland-protocols-devel libxkbcommon-devel \
  libxkbcommon-x11-devel systemd-devel libinput-devel libseat-devel \
  mesa-libgbm-devel mesa-libEGL-devel mesa-libGLES-devel libdisplay-info-devel \
  pixman-devel libxcb-devel dbus-devel pipewire-devel alsa-lib-devel \
  pulseaudio-libs-devel fontconfig-devel freetype-devel gtk3-devel gtk4-devel \
  libadwaita-devel glib2-devel sqlite-devel libsoup3-devel gstreamer1-devel \
  gstreamer1-plugins-base-devel gdk-pixbuf2-devel pango-devel graphene-devel \
  cairo-devel libdav1d-devel pciutils-devel libacl-devel libcap-devel \
  zlib-ng-devel xz-devel bzip2-devel libzstd-devel
dnf clean all
