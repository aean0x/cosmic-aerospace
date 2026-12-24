#!/usr/bin/env bash
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "$DIR/_run.sh"
boot_demo_desktop 4.5
SCRIPT="${FILM_SCRIPT:-$DIR/film_beat5_perfect.py}"; [ -f /tmp/film_beat5.py ] && SCRIPT=/tmp/film_beat5.py
PYTHONPATH="$DIR${PYTHONPATH:+:$PYTHONPATH}" "$PY_BIN" "$SCRIPT" /tmp/beat5_start_menu.mp4
ls -lh /tmp/beat5_start_menu.mp4
