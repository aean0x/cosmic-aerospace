#!/usr/bin/env bash
# Runs as root inside the live Pop!_OS chroot during baseline build.
set -euxo pipefail

TARGET=/dev/vdb
WORK=/target
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

echo "=== distinst start ==="
distinst \
  -s /mnt/iso/__SQUASHFS_REL__ \
  -r /mnt/iso/__MANIFEST_REL__ \
  -h pop-cosmic \
  -k us \
  -l en_US.UTF-8 \
  -b "$TARGET" \
  -t "$TARGET:gpt" \
  -n "$TARGET:primary:start:1024M:fat32:mount=/boot/efi:flags=esp" \
  -n "$TARGET:primary:1024M:end:ext4:mount=/" \
  --username tester \
  --password tester \
  --realname "Test User" \
  --profile_icon /usr/share/pixmaps/faces/penguin.png \
  --force-efi
echo "=== distinst done ==="

mkdir -p "$WORK"
mount "${TARGET}2" "$WORK"
mount "${TARGET}1" "$WORK/boot/efi"

on_exit() {
  set +e
  umount "$WORK/boot/efi" 2>/dev/null
  umount "$WORK" 2>/dev/null
}
trap on_exit EXIT

install -d -m 0755 "$WORK/usr/local/share/distro-test-env"
install -m 0755 /mnt/seed/guest-firstboot.sh "$WORK/usr/local/share/distro-test-env/guest-firstboot.sh"
install -m 0600 /mnt/seed/authorized_keys "$WORK/usr/local/share/distro-test-env/authorized_keys"
install -d -m 0755 "$WORK/var/lib/distro-test-env"

cat >"$WORK/etc/systemd/system/distro-test-firstboot.service" <<'UNIT'
[Unit]
Description=Prepare distro-test-env harness
After=network-online.target NetworkManager.service
Wants=network-online.target
Before=display-manager.service greetd.service cosmic-greeter.service
ConditionPathExists=!/var/lib/distro-test-env/ready

[Service]
Type=oneshot
ExecStart=/bin/bash /usr/local/share/distro-test-env/guest-firstboot.sh
TimeoutStartSec=0

[Install]
WantedBy=multi-user.target
UNIT

install -d -m 0755 "$WORK/etc/systemd/system/multi-user.target.wants"
ln -sf /etc/systemd/system/distro-test-firstboot.service \
  "$WORK/etc/systemd/system/multi-user.target.wants/distro-test-firstboot.service"

sync
echo "=== guest install complete ==="
