#!/usr/bin/env bash
# One-command install/session/stock/uninstall proof for a distro package in the test VM.
# usage: smoke-aerospace.sh <image> <package-file> [output-dir]
set -euo pipefail
SELF="$(readlink -f "${BASH_SOURCE[0]}")"
D="$(dirname "$SELF")/distro-vm"
IMAGE="${1:?usage: smoke-aerospace.sh <image> <package-file> [output-dir]}"
PKG="${2:?usage: smoke-aerospace.sh <image> <package-file> [output-dir]}"
OUT="${3:-$HOME/vm/aerospace-test/results/smoke-$IMAGE}"
case "$IMAGE" in
  pop-*) PKG_MANAGER=deb ;;
  arch*) PKG_MANAGER=arch ;;
  fedora*) PKG_MANAGER=rpm; RPM_TOOL=dnf ;;
  opensuse*) PKG_MANAGER=rpm; RPM_TOOL=zypper ;;
  *) echo "smoke-aerospace: unsupported image family $IMAGE" >&2; exit 2 ;;
esac
[ -f "$PKG" ] || { echo "smoke-aerospace: missing package $PKG" >&2; exit 1; }
rm -rf "$OUT"
mkdir -p "$OUT"

baseline_paths_cmd='for p in /usr/lib/aerospace /usr/share/aerospace /usr/share/themes/Win7Aero /usr/share/icons/Windows\ 7\ Aero /usr/share/icons/Win7OS-cursors /usr/share/sounds/Windows\ 7 /usr/share/fonts/truetype/aerospace /etc/xdg/aerospace /usr/share/wayland-sessions/cosmic-aerospace.desktop; do [ -e "$p" ] && echo "$p"; done; find /usr/lib/systemd/user -maxdepth 1 -name "aerospace-*" 2>/dev/null | sort'

echo "[smoke] reset $IMAGE"
"$D" "$IMAGE" reset >/dev/null
if [ "$PKG_MANAGER" = deb ]; then
  "$D" "$IMAGE" run 'dpkg-query -W -f="\${Package}\t\${Version}\n" | sort' >"$OUT/baseline-packages.txt"
elif [ "$PKG_MANAGER" = arch ]; then
  "$D" "$IMAGE" run 'pacman -Q | sort' >"$OUT/baseline-packages.txt"
else
  "$D" "$IMAGE" run 'rpm -qa --qf "%{NAME}\t%{EVR}.%{ARCH}\n" | sort' >"$OUT/baseline-packages.txt"
fi
"$D" "$IMAGE" run "$baseline_paths_cmd" >"$OUT/baseline-paths.txt"

echo "[smoke] install $PKG"
if [ "$PKG_MANAGER" = deb ]; then
  REMOTE_PKG=/tmp/cosmic-aerospace.deb
elif [ "$PKG_MANAGER" = arch ]; then
  REMOTE_PKG=/tmp/cosmic-aerospace.pkg.tar.zst
else
  REMOTE_PKG=/tmp/cosmic-aerospace.rpm
fi
"$D" "$IMAGE" push "$PKG" "$REMOTE_PKG"
if [ "$PKG_MANAGER" = deb ]; then
  "$D" "$IMAGE" run "sudo apt-get install -y --no-install-recommends $REMOTE_PKG" >"$OUT/install.log" 2>&1
  "$D" "$IMAGE" run 'dpkg-query -W -f="\${Package}\t\${Version}\n" cosmic-aerospace' | tee "$OUT/installed-version.txt"
elif [ "$PKG_MANAGER" = arch ]; then
  "$D" "$IMAGE" run "sudo pacman -U --noconfirm $REMOTE_PKG" >"$OUT/install.log" 2>&1
  "$D" "$IMAGE" run 'pacman -Q cosmic-aerospace' | tee "$OUT/installed-version.txt"
elif [ "$RPM_TOOL" = dnf ]; then
  "$D" "$IMAGE" run "sudo dnf install -y $REMOTE_PKG" >"$OUT/install.log" 2>&1
  "$D" "$IMAGE" run 'rpm -q cosmic-aerospace' | tee "$OUT/installed-version.txt"
else
  "$D" "$IMAGE" run "sudo zypper --non-interactive --allow-unsigned-rpm install $REMOTE_PKG" >"$OUT/install.log" 2>&1
  "$D" "$IMAGE" run 'rpm -q cosmic-aerospace' | tee "$OUT/installed-version.txt"
fi

echo "[smoke] launch COSMIC Aerospace session"
"$D" "$IMAGE" session set '/usr/lib/aerospace/bin/cosmic-aerospace-session' \
  'test "$(readlink -f /proc/$(pgrep -n -x cosmic-comp)/exe)" = /usr/lib/aerospace/bin/cosmic-comp && test "$(readlink -f /proc/$(pgrep -n -x cosmic-panel)/exe)" = /usr/lib/aerospace/bin/cosmic-panel && pgrep -u tester -x aero-start >/dev/null && pgrep -u tester -x aero-tasks >/dev/null' \
  >"$OUT/aerospace-session.txt" 2>&1
sleep 4
"$D" "$IMAGE" shot "$OUT/aerospace-session.png" >/dev/null
python3 "$(dirname "$SELF")/check-aerospace-shot.py" "$OUT/aerospace-session.png" | tee "$OUT/aerospace-visual.txt"
grep -q '^visual: PASS' "$OUT/aerospace-visual.txt"
launch_env='p=$(pgrep -n -x cosmic-comp); for v in $(tr "\0" "\n" </proc/$p/environ | grep -E "^(XDG_RUNTIME_DIR|DBUS_SESSION_BUS_ADDRESS|XDG_CONFIG_HOME|XDG_DATA_DIRS)="); do export "$v"; done; export WAYLAND_DISPLAY=$(basename $(ls /run/user/1000/wayland-* | grep -v lock | head -1))'
"$D" "$IMAGE" run "$launch_env"'; nohup /usr/lib/aerospace/bin/cosmic-files /home/tester >/tmp/smoke-files.log 2>&1 & sleep 4; echo files=$(readlink -f /proc/$(pgrep -n -x cosmic-files)/exe)' | tee "$OUT/activation-files.txt"
grep -q 'files=/usr/lib/aerospace/bin/cosmic-files' "$OUT/activation-files.txt"
sleep 2
"$D" "$IMAGE" shot "$OUT/aerospace-files.png" >/dev/null
"$D" "$IMAGE" run "$launch_env"'; nohup /usr/lib/aerospace/bin/cosmic-settings >/tmp/smoke-settings.log 2>&1 & sleep 4; echo settings=$(readlink -f /proc/$(pgrep -n -x cosmic-settings)/exe)' | tee "$OUT/activation-settings.txt"
grep -q 'settings=/usr/lib/aerospace/bin/cosmic-settings' "$OUT/activation-settings.txt"
sleep 2
"$D" "$IMAGE" shot "$OUT/aerospace-settings.png" >/dev/null
"$D" "$IMAGE" run 'echo "comp=$(readlink -f /proc/$(pgrep -n -x cosmic-comp)/exe)"; echo "panel=$(readlink -f /proc/$(pgrep -n -x cosmic-panel)/exe)"; pgrep -af "aero-|cosmic-applet|cosmic-comp|cosmic-panel|cosmic-files|cosmic-settings" | head -60; echo ---; ls -l ~/.config/aerospace/cosmic/com.aerospace.AeroGlass/v1/enabled; test ! -e ~/.config/cosmic/com.aerospace.AeroGlass/v1/enabled && echo isolated-config-ok; echo ---; ls -l ~/.local/share/themes/Win7Aero ~/.local/share/icons/Windows\ 7\ Aero 2>&1 | head -10' >"$OUT/aerospace-session.txt" 2>&1
grep -q 'comp=/usr/lib/aerospace/bin/cosmic-comp' "$OUT/aerospace-session.txt"
grep -q 'panel=/usr/lib/aerospace/bin/cosmic-panel' "$OUT/aerospace-session.txt"
grep -q 'isolated-config-ok' "$OUT/aerospace-session.txt"
"$D" "$IMAGE" collect "$OUT/logs-aerospace" >/dev/null

echo "[smoke] switch to stock COSMIC session"
"$D" "$IMAGE" session set 'start-cosmic' \
  'test "$(readlink -f /proc/$(pgrep -n -x cosmic-comp)/exe)" = /usr/bin/cosmic-comp && test "$(readlink -f /proc/$(pgrep -n -x cosmic-panel)/exe)" = /usr/bin/cosmic-panel' \
  >"$OUT/stock-session.txt" 2>&1
sleep 4
"$D" "$IMAGE" shot "$OUT/stock-clean.png" >/dev/null
"$D" "$IMAGE" run 'echo "comp=$(readlink -f /proc/$(pgrep -n -x cosmic-comp)/exe)"; echo "panel=$(readlink -f /proc/$(pgrep -n -x cosmic-panel)/exe)"; pgrep -af "/usr/lib/aerospace|aero-alttab" || echo no-aerospace-processes; echo ---; ls -la ~/.config/cosmic 2>/dev/null | head -12 || echo no-stock-config; echo ---; grep -R "aero" ~/.config/cosmic 2>/dev/null | head -5 || true' >"$OUT/stock-session.txt" 2>&1
grep -q 'comp=/usr/bin/cosmic-comp' "$OUT/stock-session.txt"
grep -q 'panel=/usr/bin/cosmic-panel' "$OUT/stock-session.txt"
grep -q 'no-aerospace-processes' "$OUT/stock-session.txt"
"$D" "$IMAGE" collect "$OUT/logs-stock" >/dev/null

echo "[smoke] restore user state and uninstall"
"$D" "$IMAGE" run '/usr/lib/aerospace/bin/aerospace-user-restore; test ! -e ~/.config/aerospace && test ! -e ~/.local/share/themes/Win7Aero && test ! -e ~/.local/share/icons/Windows\ 7\ Aero && echo user-restore-ok' | tee "$OUT/user-restore.txt"
grep -q 'user-restore-ok' "$OUT/user-restore.txt"
if [ "$PKG_MANAGER" = deb ]; then
  "$D" "$IMAGE" run 'sudo apt-get remove -y cosmic-aerospace' >"$OUT/uninstall.log" 2>&1
  "$D" "$IMAGE" run 'dpkg-query -W -f="\${Package}\t\${Version}\n" | sort' >"$OUT/after-packages.txt"
elif [ "$PKG_MANAGER" = arch ]; then
  "$D" "$IMAGE" run 'sudo pacman -R --noconfirm cosmic-aerospace' >"$OUT/uninstall.log" 2>&1
  "$D" "$IMAGE" run 'pacman -Q | sort' >"$OUT/after-packages.txt"
  # Remove only dependency packages that were absent before install; keep baseline packages.
  comm -13 <(awk '{print $1}' "$OUT/baseline-packages.txt" | sort) <(awk '{print $1}' "$OUT/after-packages.txt" | sort) >"$OUT/added-deps.txt"
  if [ -s "$OUT/added-deps.txt" ]; then
    extra=$(tr '\n' ' ' <"$OUT/added-deps.txt")
    "$D" "$IMAGE" run "sudo pacman -R --noconfirm $extra" >>"$OUT/uninstall.log" 2>&1 || true
    "$D" "$IMAGE" run 'pacman -Q | sort' >"$OUT/after-packages.txt"
  fi
else
  if [ "$RPM_TOOL" = dnf ]; then
    "$D" "$IMAGE" run 'sudo dnf remove -y cosmic-aerospace' >"$OUT/uninstall.log" 2>&1
  else
    "$D" "$IMAGE" run 'sudo zypper --non-interactive remove cosmic-aerospace' >"$OUT/uninstall.log" 2>&1
  fi
  "$D" "$IMAGE" run 'rpm -qa --qf "%{NAME}\t%{EVR}.%{ARCH}\n" | sort' >"$OUT/after-packages.txt"
  comm -13 <(awk '{print $1}' "$OUT/baseline-packages.txt" | sort) <(awk '{print $1}' "$OUT/after-packages.txt" | sort) >"$OUT/added-deps.txt"
  if [ -s "$OUT/added-deps.txt" ]; then
    extra=$(tr '\n' ' ' <"$OUT/added-deps.txt")
    if [ "$RPM_TOOL" = dnf ]; then
      "$D" "$IMAGE" run "sudo dnf remove -y $extra" >>"$OUT/uninstall.log" 2>&1 || true
    else
      "$D" "$IMAGE" run "sudo zypper --non-interactive remove $extra" >>"$OUT/uninstall.log" 2>&1 || true
    fi
    "$D" "$IMAGE" run 'rpm -qa --qf "%{NAME}\t%{EVR}.%{ARCH}\n" | sort' >"$OUT/after-packages.txt"
  fi
fi
diff -u "$OUT/baseline-packages.txt" "$OUT/after-packages.txt" >"$OUT/packages.diff" || true
if [ -s "$OUT/packages.diff" ]; then
  echo "smoke-aerospace: package list changed after uninstall" >&2
  cat "$OUT/packages.diff" >&2
  exit 1
fi
"$D" "$IMAGE" run "$baseline_paths_cmd" >"$OUT/after-paths.txt"
diff -u "$OUT/baseline-paths.txt" "$OUT/after-paths.txt" >"$OUT/paths.diff" || true
if [ -s "$OUT/paths.diff" ]; then
  echo "smoke-aerospace: residual system paths after uninstall" >&2
  cat "$OUT/paths.diff" >&2
  exit 1
fi
"$D" "$IMAGE" down >/dev/null
echo "smoke-aerospace: PASS ($OUT)"
