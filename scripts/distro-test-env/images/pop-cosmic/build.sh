#!/usr/bin/env bash
# Build a Pop!_OS 26.04 COSMIC baseline with the distinst CLI from the live ISO.
set -euo pipefail

STAGING="${1:?usage: build.sh <staging-dir>}"
# shellcheck source=../../lib.sh
source "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/lib.sh"
load_image "${IMAGE:?IMAGE must be exported by the worker}"
require_dev_env
ensure_dirs
need_cmd xorriso
need_cmd mkfs.vfat
need_cmd mcopy
need_cmd mmd
need_cmd truncate
need_cmd qemu-img

[ -f "${VM_MEDIA:-}" ] || die "build.sh: VM_MEDIA is unset or missing"
[ -r "$VM_SSH_PUBKEY" ] || die "build.sh: VM_SSH_PUBKEY missing"
[ -r "$SYSTEMD_BOOT_EFI" ] || die "build.sh: SYSTEMD_BOOT_EFI missing"

WORK="$VM_HOME/build/$IMAGE-work"
rm -rf "$WORK"
mkdir -p "$WORK" "$STAGING"
STAGING="$(cd "$STAGING" && pwd)"

qemu1_pid=""
qemu2_pid=""
cleanup() {
  local rc=$?
  trap - EXIT
  for pid in "$qemu1_pid" "$qemu2_pid"; do
    [ -n "$pid" ] || continue
    if [ -r "/proc/$pid/cmdline" ] && tr '\0' ' ' <"/proc/$pid/cmdline" 2>/dev/null | grep -Fq -- "distro-test-build-$IMAGE"; then
      kill "$pid" 2>/dev/null || true
      sleep 1
      kill -9 "$pid" 2>/dev/null || true
    fi
  done
  if [ "$rc" -ne 0 ]; then
    echo "build.sh: failed (rc=$rc); workdir kept: $WORK" >&2
    [ -f "$WORK/serial-install.log" ] && tail -n 40 "$WORK/serial-install.log" >&2 || true
    [ -f "$WORK/qemu2.log" ] && tail -n 40 "$WORK/qemu2.log" >&2 || true
  fi
  exit "$rc"
}
trap cleanup EXIT

iso_find_any() {
  local pattern out
  for pattern in "$@"; do
    out=$(xorriso -indev "$VM_MEDIA" -find / -type f -name "$pattern" 2>/dev/null \
      | tr -d "'" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' | grep -m1 '^/')
    if [ -n "$out" ]; then
      printf '%s\n' "$out"
      return 0
    fi
  done
  return 1
}

echo "=== inspecting ISO ==="
kernel_path=$(iso_find_any 'vmlinuz*' || true)
[ -n "$kernel_path" ] || die "build.sh: cannot find vmlinuz in ISO"
initrd_path=$(iso_find_any 'initrd*' || true)
[ -n "$initrd_path" ] || die "build.sh: cannot find initrd in ISO"
squash_path=$(iso_find_any 'filesystem.squashfs' || true)
[ -n "$squash_path" ] || die "build.sh: cannot find filesystem.squashfs in ISO"
manifest_path=$(iso_find_any 'filesystem.manifest-remove' || true)
[ -n "$manifest_path" ] || die "build.sh: cannot find filesystem.manifest-remove in ISO"
squash_rel=${squash_path#/}
manifest_rel=${manifest_path#/}
live_dir="/$(dirname "$squash_rel")"
squash_name=$(basename "$squash_rel")
label=$(blkid -p -s LABEL -o value "$VM_MEDIA" 2>/dev/null | head -n1 || true)
if [ -z "$label" ]; then
  label=$(xorriso -indev "$VM_MEDIA" -ls / 2>/dev/null | awk -F"'" '/Volume id/{print $2; exit}')
fi
[ -n "$label" ] || die "build.sh: cannot determine Pop ISO volume label"
echo "kernel=$kernel_path initrd=$initrd_path squashfs=$squash_rel label=$label live_dir=$live_dir"

echo "=== extracting kernel and initrd ==="
xorriso -osirrox on -indev "$VM_MEDIA" \
  -extract "$kernel_path" "$WORK/vmlinuz" \
  -extract "$initrd_path" "$WORK/initrd" >/dev/null 2>&1 || die "xorriso extraction failed"
[ -s "$WORK/vmlinuz" ] && [ -s "$WORK/initrd" ] || die "kernel or initrd missing after extraction"

echo "=== creating boot FAT disk ==="
BOOT_FAT="$WORK/boot.fat"
truncate -s 512M "$BOOT_FAT"
mkfs.vfat -F 32 -n POPBOOT "$BOOT_FAT" >/dev/null
export MTOOLS_SKIP_CHECK=1
mmd -i "$BOOT_FAT" ::/EFI ::/EFI/BOOT ::/loader ::/loader/entries
mcopy -i "$BOOT_FAT" "$SYSTEMD_BOOT_EFI" ::/EFI/BOOT/BOOTX64.EFI
mcopy -i "$BOOT_FAT" "$WORK/vmlinuz" ::/vmlinuz
mcopy -i "$BOOT_FAT" "$WORK/initrd" ::/initrd
cat >"$WORK/loader.conf" <<'EOF'
default pop.conf
timeout 1
editor 0
EOF
cat >"$WORK/pop.conf" <<EOF
title Pop!_OS live autoinstall
linux /vmlinuz
initrd /initrd
options root=live:CDLABEL=$label rd.live.image rd.live.dir=$live_dir rd.live.squashimg=$squash_name rd.shell rd.break=pre-pivot rd.timeout=30 console=ttyS0,115200n8 loglevel=7
EOF
mcopy -i "$BOOT_FAT" "$WORK/loader.conf" ::/loader/loader.conf
mcopy -i "$BOOT_FAT" "$WORK/pop.conf" ::/loader/entries/pop.conf

echo "=== creating seed ISO ==="
mkdir -p "$WORK/seed"
sed -e "s|__SQUASHFS_REL__|$squash_rel|g" -e "s|__MANIFEST_REL__|$manifest_rel|g" \
  "$IMAGE_DIR/guest-install.sh" >"$WORK/seed/guest-install.sh"
cp "$IMAGE_DIR/guest-firstboot.sh" "$WORK/seed/guest-firstboot.sh"
cp "$VM_SSH_PUBKEY" "$WORK/seed/authorized_keys"
chmod 0644 "$WORK/seed/"*
xorriso -as mkisofs -quiet -R -J -volid DTE_SEED -o "$WORK/seed.iso" "$WORK/seed"

echo "=== creating target disk and firmware vars ==="
qemu-img create -q -f qcow2 "$STAGING/disk.qcow2" "${DISK_GB}G"
cp "$OVMF_VARS" "$STAGING/efivars.fd"
chmod u+w "$STAGING/efivars.fd"

echo "=== booting live ISO kernel for distinst ==="
SERIAL_SOCK="$WORK/serial.sock"
rm -f "$SERIAL_SOCK" "$WORK/qmp.sock" "$WORK/qemu.pid"
qemu-system-x86_64 -name "distro-test-build-$IMAGE" \
  -machine q35,accel=kvm -cpu host -smp "$VCPUS" -m "$MEMORY_MB" -rtc base=utc \
  -drive "if=pflash,format=raw,readonly=on,file=$OVMF_CODE" \
  -drive "if=pflash,format=raw,file=$STAGING/efivars.fd" \
  -drive "if=none,id=boot,format=raw,file=$BOOT_FAT" -device virtio-blk-pci,drive=boot \
  -drive "if=none,id=target,format=qcow2,file=$STAGING/disk.qcow2" -device virtio-blk-pci,drive=target \
  -drive "if=none,id=seed,format=raw,readonly=on,file=$WORK/seed.iso" -device virtio-blk-pci,drive=seed \
  -drive "if=none,id=media,format=raw,readonly=on,file=$VM_MEDIA" -device virtio-blk-pci,drive=media \
  -netdev user,id=net0 -device virtio-net-pci,netdev=net0 -device virtio-rng-pci \
  -vga qxl -display none \
  -chardev "socket,id=ser0,path=$SERIAL_SOCK,server=on,wait=off" -serial chardev:ser0 \
  -qmp "unix:$WORK/qmp.sock,server=on,wait=off" \
  -pidfile "$WORK/qemu.pid" -daemonize >>"$WORK/qemu1.log" 2>&1 9>&- \
  || die "installer QEMU failed to start"
qemu1_pid=$(cat "$WORK/qemu.pid" 2>/dev/null || true)

cat >"$WORK/install.cmd" <<EOF
set -x
mkdir -p /mnt/seed /sysroot/mnt/seed /sysroot/mnt/iso
mount -o ro -t iso9660 /dev/vdc /mnt/seed
mount --rbind /dev /sysroot/dev
mount --rbind /proc /sysroot/proc
mount --rbind /sys /sysroot/sys
mount --rbind /run /sysroot/run
mount -t tmpfs tmpfs /sysroot/tmp
mount --bind /mnt/seed /sysroot/mnt/seed
mount --bind /run/initramfs/live /sysroot/mnt/iso
mount -t efivarfs efivarfs /sysroot/sys/firmware/efi/efivars || true
chroot /sysroot /bin/bash /mnt/seed/guest-install.sh
EOF

python3 "$DTE_LIB_DIR/serial_exec.py" \
  --sock "$SERIAL_SOCK" --transcript "$WORK/serial-install.log" \
  --ready-timeout 240 --timeout 1800 --command-file "$WORK/install.cmd" \
  || die "serial install script failed"

echo "=== installer finished; stopping installer VM ==="
if [ -S "$WORK/qmp.sock" ]; then
  python3 "$DTE_LIB_DIR/vmqmp.py" quit "$WORK/qmp.sock" >/dev/null 2>&1 || true
fi
start=$SECONDS
while [ -n "$qemu1_pid" ] && [ -r "/proc/$qemu1_pid/cmdline" ] && [ $((SECONDS - start)) -lt 30 ]; do
  sleep 1
done
if [ -n "$qemu1_pid" ] && [ -r "/proc/$qemu1_pid/cmdline" ]; then
  kill "$qemu1_pid" 2>/dev/null || true
  sleep 1
  kill -9 "$qemu1_pid" 2>/dev/null || true
fi
qemu1_pid=""

echo "=== booting installed disk for firstboot harness setup ==="
PORT=$(free_port)
SSH_PORT="$PORT"
INSTANCE_DIR="$WORK/run2"
mkdir -p "$INSTANCE_DIR"
rm -f "$WORK/qmp2.sock" "$WORK/qemu2.pid"
qemu-system-x86_64 -name "distro-test-build-$IMAGE" \
  -machine q35,accel=kvm -cpu host -smp "$VCPUS" -m "$MEMORY_MB" -rtc base=utc \
  -drive "if=pflash,format=raw,readonly=on,file=$OVMF_CODE" \
  -drive "if=pflash,format=raw,file=$STAGING/efivars.fd" \
  -drive "if=none,id=target,format=qcow2,file=$STAGING/disk.qcow2" -device virtio-blk-pci,drive=target \
  -netdev "user,id=net0,hostfwd=tcp:127.0.0.1:$PORT-:22" -device virtio-net-pci,netdev=net0 \
  -device virtio-rng-pci -vga qxl -display none \
  -qmp "unix:$WORK/qmp2.sock,server=on,wait=off" \
  -serial "file:$WORK/serial-installed.log" \
  -pidfile "$WORK/qemu2.pid" -daemonize >"$WORK/qemu2.log" 2>&1 9>&- \
  || die "installed-disk QEMU failed to start"
qemu2_pid=$(cat "$WORK/qemu2.pid" 2>/dev/null || true)

if ! wait_ssh 300 'test -f /var/lib/distro-test-env/ready'; then
  die "firstboot harness did not become ready within 300s"
fi
echo "=== firstboot ready; powering off installed disk ==="
ssh_shell 'sudo systemctl poweroff' </dev/null >/dev/null 2>&1 || true
start=$SECONDS
while [ -n "$qemu2_pid" ] && [ -r "/proc/$qemu2_pid/cmdline" ] && [ $((SECONDS - start)) -lt 60 ]; do
  sleep 1
done
if [ -n "$qemu2_pid" ] && [ -r "/proc/$qemu2_pid/cmdline" ]; then
  python3 "$DTE_LIB_DIR/vmqmp.py" quit "$WORK/qmp2.sock" >/dev/null 2>&1 || true
  sleep 2
fi
if [ -n "$qemu2_pid" ] && [ -r "/proc/$qemu2_pid/cmdline" ]; then
  kill "$qemu2_pid" 2>/dev/null || true
  sleep 1
  kill -9 "$qemu2_pid" 2>/dev/null || true
fi
qemu2_pid=""
sync
rm -rf "$WORK"
echo "=== Pop baseline build complete ==="
