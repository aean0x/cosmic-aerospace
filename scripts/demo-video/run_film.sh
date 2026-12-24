#!/usr/bin/env bash
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$DIR/_run.sh"
OUT_DIR="/tmp/aero-film-out"; rm -rf "$OUT_DIR"; mkdir -p "$OUT_DIR"
for d in gtk-3.0 gtk-4.0 dconf; do [ -d "$HOME/.config/$d" ] && cp -r "$HOME/.config/$d" "$XDG_CONFIG_HOME/$d" 2>/dev/null || true; done
mkdir -p "$XDG_CONFIG_HOME/cosmic/com.aerospace.AeroTasks/v1"
printf "AlwaysCombine\n" > "$XDG_CONFIG_HOME/cosmic/com.aerospace.AeroTasks/v1/combine_mode"
boot_demo_desktop 3.5
SCRIPT="${FILM_SCRIPT:-$DIR/film_demo.py}"; [ -f /tmp/film_demo.py ] && SCRIPT=/tmp/film_demo.py
PYTHONPATH="$DIR${PYTHONPATH:+:$PYTHONPATH}" "$PY_BIN" "$SCRIPT" "$OUT_DIR"
ls -lh "$OUT_DIR"
