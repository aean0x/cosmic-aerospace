#!/usr/bin/env bash
# Build the single pinned Ubuntu 26.04 (glibc 2.43) release compiler image.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
cp /keys/pop-archive-keyring.gpg /usr/share/keyrings/pop-archive-keyring.gpg
cat >/etc/apt/sources.list.d/pop-os.list <<'LIST'
deb [signed-by=/usr/share/keyrings/pop-archive-keyring.gpg] http://apt.pop-os.org/release resolute main
LIST
echo 'APT::Sandbox::User "root";' >/etc/apt/apt.conf.d/99sandbox
printf '#!/bin/sh\nexit 101\n' >/usr/sbin/policy-rc.d
chmod +x /usr/sbin/policy-rc.d
# A single-id user namespace cannot chown to arbitrary service UIDs; the build
# image only needs root-owned files, so keep postinst ownership changes harmless.
mkdir -p /usr/local/bin
for c in chown chgrp dpkg-statoverride; do
  printf '#!/bin/sh\nexit 0\n' >"/usr/local/bin/$c"
  chmod +x "/usr/local/bin/$c"
done
apt-get update -qq
apt-get install -y --no-install-recommends \
  build-essential pkg-config git curl ca-certificates xz-utils patch just rustc cargo file patchelf \
  libssl-dev libwayland-dev libwayland-cursor0 libwayland-egl-backend-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libudev-dev libinput-dev libseat-dev \
  libgbm-dev libegl1-mesa-dev libgles2-mesa-dev libdisplay-info-dev \
  libpixman-1-dev libdbus-1-dev libpipewire-0.3-dev libasound2-dev libpulse-dev \
  libfontconfig1-dev libfreetype-dev libgtk-3-dev libgtk-4-dev libadwaita-1-dev \
  libglib2.0-dev libsqlite3-dev libsoup-3.0-dev libgstreamer1.0-dev \
  libgstreamer-plugins-base1.0-dev libgdk-pixbuf-2.0-dev libpango1.0-dev \
  libgraphene-1.0-dev libx11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxcb-xkb-dev libxcursor-dev libxrandr-dev libxi-dev \
  libxinerama-dev libxext-dev libdrm-dev libexpat1-dev libxml2-dev libjpeg-dev \
  libpng-dev libtiff-dev zlib1g-dev libzstd-dev liblzma-dev libbz2-dev \
  libcairo2-dev librsvg2-bin gettext desktop-file-utils libsystemd-dev \
  libdav1d-dev libpci-dev libacl1-dev libcap-dev libflatpak-dev python3
dpkg --configure -a || apt-get -f install -y
rustc --version | grep -q '^rustc 1\.95\.0' || { echo "release-builder: expected rustc 1.95.0" >&2; exit 1; }
rm -f /usr/local/bin/chown /usr/local/bin/chgrp /usr/local/bin/dpkg-statoverride
rm -f /usr/sbin/policy-rc.d
apt-get clean
rm -rf /var/lib/apt/lists/*
