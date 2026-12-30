# Shared helpers for the throwaway package check containers.
set -euo pipefail

is_single_id_userns() {
  if touch /tmp/.aerospace-id-test 2>/dev/null && chown 65534:65534 /tmp/.aerospace-id-test 2>/dev/null; then
    rm -f /tmp/.aerospace-id-test
    return 1
  fi
  rm -f /tmp/.aerospace-id-test
  return 0
}

shim_chown_for_userns() {
  if ! is_single_id_userns; then
    return 0
  fi
  mkdir -p /usr/local/bin
  for c in chown chgrp dpkg-statoverride; do
    if [ ! -e "/usr/local/bin/$c" ]; then
      printf '#!/bin/sh\nexit 0\n' >"/usr/local/bin/$c"
      chmod +x "/usr/local/bin/$c"
    fi
  done
  export PATH="/usr/local/bin:$PATH"
}

check_ldd() {
  local root=/usr/lib/aerospace count=0 fail=0 magic out
  while IFS= read -r -d '' f; do
    magic="$(od -An -tx1 -N4 "$f" 2>/dev/null | tr -d ' \n' || true)"
    [ "$magic" = "7f454c46" ] || continue
    count=$((count + 1))
    if ! out="$(ldd "$f" 2>&1)"; then
      echo "ldd: FAIL $f"
      printf '%s\n' "$out"
      fail=1
      continue
    fi
    if printf '%s\n' "$out" | grep -q 'not found'; then
      echo "ldd: MISSING LIBRARY for $f"
      printf '%s\n' "$out"
      fail=1
    fi
  done < <(find "$root" -type f -print0)
  echo "ldd: $count ELF files checked under $root"
  if [ "$count" -eq 0 ] || [ "$fail" -ne 0 ]; then
    return 1
  fi
}
