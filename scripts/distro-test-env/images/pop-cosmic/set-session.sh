#!/usr/bin/env bash
# Select the Pop!_OS greetd autologin session command inside a running guest.
set -euo pipefail
# shellcheck source=../../lib.sh
source "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/lib.sh"

SESSION_CMD="${1:?usage: set-session.sh <session-command>}"
[ -n "${SSH_PORT:-}" ] || die "set-session.sh: SSH_PORT is unset"

escaped=${SESSION_CMD//\\/\\\\}
escaped=${escaped//\"/\\\"}
remote=$(cat <<EOF
set -euo pipefail
sudo install -d -m 0755 /etc/greetd /var/lib/distro-test-env
sudo tee /etc/greetd/cosmic-greeter.toml >/dev/null <<'DTE_TOML'
[terminal]
vt = "1"

[general]
service = "login"

[default_session]
command = "cosmic-greeter-start"
user = "cosmic-greeter"

[initial_session]
command = "$escaped"
user = "$GUEST_USER"
DTE_TOML
printf '%s\n' "$escaped" | sudo tee /var/lib/distro-test-env/session-command >/dev/null
sudo chmod 0644 /var/lib/distro-test-env/session-command
EOF
)
ssh_shell "$remote"
