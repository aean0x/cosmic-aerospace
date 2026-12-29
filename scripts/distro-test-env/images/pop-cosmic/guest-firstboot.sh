#!/usr/bin/env bash
# First boot of the installed Pop!_OS disk. Installs the headless test harness.
set -euxo pipefail
exec > >(tee -a /var/log/distro-test-firstboot.log) 2>&1
export DEBIAN_FRONTEND=noninteractive

ln -sf /usr/share/zoneinfo/America/New_York /etc/localtime
printf '%s\n' America/New_York >/etc/timezone

for attempt in $(seq 1 60); do
  if apt-get update; then
    break
  fi
  if [ "$attempt" = 60 ]; then
    echo "apt-get update failed after retries" >&2
    exit 1
  fi
  sleep 2
done
apt-get install -y openssh-server

install -d -m 700 -o tester -g tester /home/tester/.ssh
install -m 600 -o tester -g tester \
  /usr/local/share/distro-test-env/authorized_keys \
  /home/tester/.ssh/authorized_keys

# Suppress the COSMIC first-login setup wizard so automated screenshots start clean.
install -d -m 0755 -o tester -g tester /home/tester/.config
touch /home/tester/.config/cosmic-initial-setup-done
chown tester:tester /home/tester/.config/cosmic-initial-setup-done
chmod 0644 /home/tester/.config/cosmic-initial-setup-done

printf '%s\n' 'tester ALL=(ALL) NOPASSWD:ALL' >/etc/sudoers.d/90-distro-test-env
chmod 440 /etc/sudoers.d/90-distro-test-env

install -d -m 0755 /etc/ssh/sshd_config.d
cat >/etc/ssh/sshd_config.d/10-distro-test-env.conf <<'SSH'
PermitRootLogin no
PasswordAuthentication no
PubkeyAuthentication yes
SSH

systemctl enable ssh.service
systemctl --no-block start ssh.service || true

if command -v start-cosmic >/dev/null 2>&1; then
  session_cmd=start-cosmic
else
  session_cmd=cosmic-session
fi
install -d -m 0755 /etc/greetd
cat >/etc/greetd/cosmic-greeter.toml <<GREETD
[terminal]
vt = "1"

[general]
service = "login"

[default_session]
command = "cosmic-greeter-start"
user = "cosmic-greeter"

[initial_session]
command = "$session_cmd"
user = "tester"
GREETD

if command -v bootctl >/dev/null 2>&1; then
  bootctl install >/dev/null 2>&1 || true
fi

install -d -m 0755 /var/lib/distro-test-env
: >/var/lib/distro-test-env/ready

systemctl disable distro-test-firstboot.service >/dev/null 2>&1 || true
rm -f /etc/systemd/system/multi-user.target.wants/distro-test-firstboot.service
rm -f /etc/systemd/system/distro-test-firstboot.service
rm -f /usr/local/share/distro-test-env/guest-firstboot.sh
echo "=== distro-test-env firstboot complete ==="
