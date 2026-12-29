# Shared host-side helpers for distro-test-env. Source, do not execute.
# The caller sets DISTRO_TEST_ENV (via the dev shell) and image variables through load_image.

set -o pipefail

DTE_LIB_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DTE_REPO_ROOT="$(cd "$DTE_LIB_DIR/../.." && pwd)"
DTE_IMAGES_DIR="$DTE_LIB_DIR/images"
VM_HOME="${VM_HOME:-$HOME/vm/aerospace-test}"
export VM_HOME

die() {
  printf 'distro-test-env: %s\n' "$*" >&2
  exit 1
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || die "missing command: $1 (enter with: nix develop .#distro-test-env)"
}

require_dev_env() {
  [ -n "${OVMF_CODE:-}" ] || die "OVMF_CODE is unset (use the distro-test-env dev shell)"
  [ -n "${OVMF_VARS:-}" ] || die "OVMF_VARS is unset (use the distro-test-env dev shell)"
  [ -r "$OVMF_CODE" ] || die "missing OVMF code: $OVMF_CODE"
  [ -r "$OVMF_VARS" ] || die "missing OVMF vars: $OVMF_VARS"
  need_cmd qemu-system-x86_64
  need_cmd qemu-img
  need_cmd ssh
  need_cmd scp
  need_cmd python3
}

load_image() {
  IMAGE="${1:-}"
  [[ "$IMAGE" =~ ^[a-zA-Z0-9._-]+$ ]] || die "invalid or missing image name"
  IMAGE_DIR="$DTE_IMAGES_DIR/$IMAGE"
  [ -d "$IMAGE_DIR" ] || die "unknown image: $IMAGE"
  IMAGE_LABEL="$IMAGE"
  DISK_GB=32
  MEMORY_MB=4096
  VCPUS=4
  GUEST_USER=tester
  READY_CMD=""
  # shellcheck disable=SC1090
  set -a
  source "$IMAGE_DIR/image.conf"
  set +a
  [ -n "$IMAGE_LABEL" ] || die "IMAGE_LABEL empty in $IMAGE_DIR/image.conf"
  [[ "$GUEST_USER" =~ ^[a-z_][a-z0-9_-]*$ ]] || die "invalid GUEST_USER: $GUEST_USER"
  VM_CACHE_DIR="$VM_HOME/cache/$IMAGE"
  IMAGE_STATE_DIR="$VM_HOME/images/$IMAGE"
  INSTANCE_DIR="$VM_HOME/instances/$IMAGE"
  BASE_DISK="$IMAGE_STATE_DIR/base.qcow2"
  BASE_EFIVARS="$IMAGE_STATE_DIR/base-efivars.fd"
  LOCK_DIR="$VM_HOME/locks"
  LOCK_FILE="$LOCK_DIR/$IMAGE.lock"
  SSH_KEY="$VM_HOME/ssh/id_ed25519"
  SSH_PUBKEY="$VM_HOME/ssh/id_ed25519.pub"
  SSH_PORT=""
  export IMAGE VM_CACHE_DIR IMAGE_STATE_DIR BASE_DISK BASE_EFIVARS IMAGE_DIR IMAGE_LABEL DISK_GB MEMORY_MB VCPUS GUEST_USER READY_CMD
}

ready_cmd_for_instance() {
  if [ -r "$INSTANCE_DIR/ready.cmd" ]; then
    cat "$INSTANCE_DIR/ready.cmd"
  else
    printf '%s' "$READY_CMD"
  fi
}

session_report_cmd() {
  cat <<'SH'
echo "selected-session-command: $(sudo cat /var/lib/distro-test-env/session-command 2>/dev/null || echo baseline)"
echo "--- sessions ---"
loginctl list-sessions --no-pager
echo "--- session details ---"
for s in $(loginctl list-sessions --no-legend | awk '{print $1}'); do
  loginctl show-session "$s" -p Id -p User -p Name -p Type -p Active -p State -p Desktop -p Service -p Leader
  echo ---
done
echo "--- cosmic processes ---"
ps -eo pid,user,args | grep -E 'cosmic-(comp|panel|session|greeter)|start-cosmic' | grep -v grep || true
SH
}

ensure_dirs() {
  mkdir -p "$VM_HOME/cache" "$VM_HOME/images" "$VM_HOME/instances" "$VM_HOME/results" \
    "$VM_HOME/shots" "$VM_HOME/ssh" "$VM_HOME/locks" "$VM_HOME/build"
  chmod 700 "$VM_HOME" "$VM_HOME/ssh"
}

ensure_key() {
  ensure_dirs
  if [ ! -f "$SSH_KEY" ]; then
    umask 077
    ssh-keygen -q -t ed25519 -N '' -C distro-test-env -f "$SSH_KEY"
  fi
  [ -r "$SSH_PUBKEY" ] || die "missing public key: $SSH_PUBKEY"
}

check_kvm() {
  [ -r /dev/kvm ] && [ -w /dev/kvm ] || die "Blocked: /dev/kvm is not read-write for $(id -un)"
}

check_space() {
  mkdir -p "$VM_HOME"
  local avail_kb need_kb=$((25 * 1024 * 1024))
  avail_kb=$(df -Pk "$VM_HOME" | awk 'NR==2 {print $4}')
  [ -n "$avail_kb" ] || die "cannot determine free space for $VM_HOME"
  if [ "$avail_kb" -lt "$need_kb" ]; then
    die "Blocked: less than 25 GiB free under $VM_HOME ($((avail_kb / 1024)) MiB available)"
  fi
}

acquire_lock() {
  ensure_dirs
  exec 9>"$LOCK_FILE"
  if ! flock -w "${1:-1}" 9; then
    die "image '$IMAGE' is busy (another lifecycle command holds $LOCK_FILE)"
  fi
}

free_port() {
  python3 - <<'PY'
import socket
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.bind(("127.0.0.1", 0))
print(s.getsockname()[1])
s.close()
PY
}

qemu_running() {
  local pidfile="$INSTANCE_DIR/qemu.pid" pid
  [ -r "$pidfile" ] || return 1
  pid=$(cat "$pidfile" 2>/dev/null) || return 1
  [[ "$pid" =~ ^[0-9]+$ ]] || return 1
  [ -r "/proc/$pid/cmdline" ] || return 1
  tr '\0' ' ' <"/proc/$pid/cmdline" 2>/dev/null | grep -Fq -- "distro-test-env-$IMAGE"
}

qemu_pid() {
  cat "$INSTANCE_DIR/qemu.pid" 2>/dev/null
}

ssh_options() {
  SSH_OPTS=(
    -i "$SSH_KEY"
    -p "$SSH_PORT"
    -o IdentitiesOnly=yes
    -o BatchMode=yes
    -o StrictHostKeyChecking=accept-new
    -o UserKnownHostsFile="$INSTANCE_DIR/known_hosts"
    -o ConnectTimeout=5
    -o LogLevel=ERROR
  )
}

ssh_exec() {
  [ -n "$SSH_PORT" ] || die "SSH_PORT is unset"
  ssh_options
  if [ -n "${SSH_EXEC_TIMEOUT:-}" ]; then
    timeout "$SSH_EXEC_TIMEOUT" ssh "${SSH_OPTS[@]}" "$GUEST_USER@127.0.0.1" -- "$@"
  else
    ssh "${SSH_OPTS[@]}" "$GUEST_USER@127.0.0.1" -- "$@"
  fi
}

ssh_shell() {
  local remote command
  command="$1"
  remote=$(printf '%q' "$command")
  ssh_exec /bin/bash -lc "$remote"
}

scp_to() {
  ssh_options
  scp -q -r -P "$SSH_PORT" -i "$SSH_KEY" \
    -o IdentitiesOnly=yes -o BatchMode=yes -o StrictHostKeyChecking=accept-new \
    -o UserKnownHostsFile="$INSTANCE_DIR/known_hosts" -o ConnectTimeout=5 -o LogLevel=ERROR \
    "$1" "$GUEST_USER@127.0.0.1:$2"
}

scp_from() {
  ssh_options
  scp -q -r -P "$SSH_PORT" -i "$SSH_KEY" \
    -o IdentitiesOnly=yes -o BatchMode=yes -o StrictHostKeyChecking=accept-new \
    -o UserKnownHostsFile="$INSTANCE_DIR/known_hosts" -o ConnectTimeout=5 -o LogLevel=ERROR \
    "$GUEST_USER@127.0.0.1:$1" "$2"
}

wait_ssh() {
  local timeout="${1:-180}" ready="${2:-}" start=$SECONDS
  while [ $((SECONDS - start)) -lt "$timeout" ]; do
    if [ -n "$SSH_PORT" ] && SSH_EXEC_TIMEOUT=8 ssh_exec true >/dev/null 2>&1; then
      if [ -z "$ready" ] || ssh_shell "$ready" >/dev/null 2>&1; then
        return 0
      fi
    fi
    sleep 2
  done
  return 1
}

runtime_qemu_args() {
  local -n _args=$1
  _args=(
    qemu-system-x86_64
    -name "distro-test-env-$IMAGE"
    -machine q35,accel=kvm
    -cpu host
    -smp "$VCPUS"
    -m "$MEMORY_MB"
    -rtc base=utc
    -drive "if=pflash,format=raw,readonly=on,file=$OVMF_CODE"
    -drive "if=pflash,format=raw,file=$INSTANCE_DIR/efivars.fd"
    -drive "file=$INSTANCE_DIR/overlay.qcow2,if=virtio,format=qcow2"
    -netdev "user,id=net0,hostfwd=tcp:127.0.0.1:$SSH_PORT-:22"
    -device virtio-net-pci,netdev=net0
    -device virtio-rng-pci
    -vga qxl
    -display none
    -qmp "unix:$INSTANCE_DIR/qmp.sock,server=on,wait=off"
    -serial "file:$INSTANCE_DIR/serial.log"
    -pidfile "$INSTANCE_DIR/qemu.pid"
    -daemonize
  )
}
