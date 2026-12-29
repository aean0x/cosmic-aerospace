#!/usr/bin/env bash
# Build an Arch Linux COSMIC baseline from the official cloud image.
set -euo pipefail
STAGING="${1:?usage: build.sh <staging-dir>}"
# shellcheck source=../../lib.sh
source "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/lib.sh"
load_image "${IMAGE:?IMAGE must be exported by the worker}"
require_dev_env
ensure_dirs
need_cmd xorriso
need_cmd qemu-img
need_cmd qemu-system-x86_64
[ -f "${VM_MEDIA:-}" ] || die "build.sh: VM_MEDIA missing"
[ -r "$VM_SSH_PUBKEY" ] || die "build.sh: VM_SSH_PUBKEY missing"
WORK="$VM_HOME/build/$IMAGE-work"
rm -rf "$WORK"
mkdir -p "$WORK" "$STAGING"
STAGING="$(cd "$STAGING" && pwd)"
qpid=""
cleanup() {
  local rc=$?
  trap - EXIT
  if [ -n "$qpid" ] && [ -r "/proc/$qpid/cmdline" ] && tr '\0' ' ' <"/proc/$qpid/cmdline" 2>/dev/null | grep -Fq -- "distro-test-build-$IMAGE"; then
    kill "$qpid" 2>/dev/null || true
    sleep 1
    kill -9 "$qpid" 2>/dev/null || true
  fi
  if [ "$rc" -ne 0 ]; then
    echo "build.sh: failed (rc=$rc); workdir kept: $WORK" >&2
    [ -f "$WORK/serial.log" ] && tail -n 40 "$WORK/serial.log" >&2 || true
    [ -f "$WORK/qemu.log" ] && tail -n 40 "$WORK/qemu.log" >&2 || true
  fi
  exit "$rc"
}
trap cleanup EXIT

echo "=== preparing Arch cloud disk and NoCloud seed ==="
qemu-img convert -O qcow2 "$VM_MEDIA" "$STAGING/disk.qcow2"
qemu-img resize "$STAGING/disk.qcow2" "${DISK_GB}G" >/dev/null
cp "$OVMF_VARS" "$STAGING/efivars.fd"
chmod u+w "$STAGING/efivars.fd"

mkdir -p "$WORK/seed"
cat >"$WORK/seed/meta-data" <<META
instance-id: dte-arch-1
local-hostname: arch-test
META
cat >"$WORK/seed/user-data" <<USERDATA
#cloud-config
users:
  - default
  - name: $GUEST_USER
    groups: wheel
    sudo: "ALL=(ALL) NOPASSWD:ALL"
    shell: /bin/bash
    lock_passwd: true
    ssh_authorized_keys:
      - $(cat "$VM_SSH_PUBKEY")
ssh_pwauth: false
disable_root: true
growpart:
  mode: auto
  devices: ["/"]
resize_rootfs: true
runcmd:
  - systemctl enable --now sshd
USERDATA
xorriso -as mkisofs -quiet -R -J -volid cidata -o "$WORK/seed.iso" "$WORK/seed"

PORT=$(free_port)
mkdir -p "$WORK/run"
SSH_KEY_SAVED="$SSH_KEY"
INSTANCE_DIR="$WORK/run"
SSH_PORT="$PORT"
rm -f "$INSTANCE_DIR/known_hosts" "$WORK/qmp.sock" "$WORK/qemu.pid"
qemu-system-x86_64 -name "distro-test-build-$IMAGE" \
  -machine q35,accel=kvm -cpu host -smp "$VCPUS" -m "$MEMORY_MB" -rtc base=utc \
  -drive "if=pflash,format=raw,readonly=on,file=$OVMF_CODE" \
  -drive "if=pflash,format=raw,file=$STAGING/efivars.fd" \
  -drive "if=none,id=disk,format=qcow2,file=$STAGING/disk.qcow2" -device virtio-blk-pci,drive=disk \
  -drive "if=none,id=seed,format=raw,readonly=on,file=$WORK/seed.iso" -device virtio-blk-pci,drive=seed \
  -netdev "user,id=net0,hostfwd=tcp:127.0.0.1:$PORT-:22" -device virtio-net-pci,netdev=net0 \
  -device virtio-rng-pci -vga qxl -display none \
  -qmp "unix:$WORK/qmp.sock,server=on,wait=off" \
  -serial "file:$WORK/serial.log" \
  -pidfile "$WORK/qemu.pid" -daemonize >>"$WORK/qemu.log" 2>&1 9>&- \
  || die "Arch base VM failed to start"
qpid=$(cat "$WORK/qemu.pid" 2>/dev/null || true)

echo "=== waiting for cloud image boot and cloud-init ==="
if ! wait_ssh 600 'test -f /var/lib/cloud/instance/boot-finished'; then
  die "Arch cloud image did not boot/SSH in 600s"
fi
echo "=== installing Arch COSMIC packages ==="
cat >"$WORK/guest-install.sh" <<'GUEST'
#!/usr/bin/env bash
set -euxo pipefail
sudo pacman -Syu --noconfirm --needed
sudo pacman -S --noconfirm --needed \
  cosmic-session cosmic-comp cosmic-panel cosmic-workspaces cosmic-applets \
  cosmic-settings cosmic-files cosmic-greeter greetd cosmic-settings-daemon \
  cosmic-launcher cosmic-notifications cosmic-osd cosmic-screenshot cosmic-bg \
  cosmic-icon-theme cosmic-app-library cosmic-wallpapers xdg-desktop-portal-cosmic \
  cosmic-sound-theme cosmic-theme-bundles cosmic-initial-setup cosmic-terminal \
  cosmic-text-editor cosmic-store cosmic-player cosmic-monitor cosmic-idle \
  pipewire pipewire-pulse wireplumber ttf-dejavu
sudo systemctl enable sshd
sudo systemctl start sshd
install -d -m 0755 -o tester -g tester /home/tester/.config
touch /home/tester/.config/cosmic-initial-setup-done
chown tester:tester /home/tester/.config/cosmic-initial-setup-done
chmod 0644 /home/tester/.config/cosmic-initial-setup-done
sudo install -d -m 0755 /etc/greetd /var/lib/distro-test-env
sudo tee /etc/greetd/cosmic-greeter.toml >/dev/null <<'TOML'
[terminal]
vt = "1"

[general]
service = "login"

[default_session]
command = "cosmic-greeter-start"
user = "cosmic-greeter"

[initial_session]
command = "start-cosmic"
user = "tester"
TOML
printf '%s\n' start-cosmic | sudo tee /var/lib/distro-test-env/session-command >/dev/null
sudo systemctl disable greetd.service >/dev/null 2>&1 || true
sudo systemctl enable cosmic-greeter.service >/dev/null 2>&1 || true
sudo systemctl disable getty@tty1.service >/dev/null 2>&1 || true
sudo systemctl set-default graphical.target >/dev/null 2>&1 || true
sudo systemctl enable cosmic-greeter-daemon.service >/dev/null 2>&1 || true
GUEST
scp_to "$WORK/guest-install.sh" /tmp/guest-install.sh
ssh_shell 'bash /tmp/guest-install.sh'
echo "=== installed; powering off ==="
ssh_shell 'sudo systemctl poweroff' </dev/null >/dev/null 2>&1 || true
start=$SECONDS
while [ -n "$qpid" ] && [ -r "/proc/$qpid/cmdline" ] && [ $((SECONDS - start)) -lt 90 ]; do sleep 1; done
if [ -n "$qpid" ] && [ -r "/proc/$qpid/cmdline" ]; then
  python3 "$DTE_LIB_DIR/vmqmp.py" quit "$WORK/qmp.sock" >/dev/null 2>&1 || true
  sleep 2
fi
if [ -n "$qpid" ] && [ -r "/proc/$qpid/cmdline" ]; then
  kill "$qpid" 2>/dev/null || true
  sleep 1
  kill -9 "$qpid" 2>/dev/null || true
fi
qpid=""
rm -rf "$WORK"
echo "=== Arch baseline build complete ==="
