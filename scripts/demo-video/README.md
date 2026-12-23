# COSMIC Aerospace demo video pipeline

Scripts used to film and master the 1080p60 COSMIC Aerospace product demo. Everything runs on
`nix-pc` inside an isolated nested session, so the live desktop session is never touched.

## Pipeline

1. **Isolated nested session.** `run_film.sh` creates a temporary `XDG_RUNTIME_DIR`/`XDG_CONFIG_HOME`
   (copied from the user's COSMIC config), starts a private Xvfb display at 1920x1080, launches
   `cosmic-comp` with the winit/X11 backend inside it, then `cosmic-bg` and `cosmic-panel`. The
   taskbar is forced to a full-width 40px bar with `AlwaysCombine`. All child processes are killed
   on exit.
2. **Filming with 60 Hz cursor choreography.** `film_demo.py` (full sequence) and
   `film_beats2345.py` / `film_beat5_perfect.py` (re-shoots of individual beats) drive the pointer
   with `xdotool` along eased paths sampled at 60 Hz and record the Xvfb display with
   `ffmpeg -f x11grab -framerate 60 -draw_mouse 0`, drawing the Win7 cursor in post via the
   recorded pointer track. Raw beat clips land in `/tmp/aero-film-out/`.
   `run_beat5_clean.sh` is the standalone nested session for re-shooting beat 5 (Start menu).
3. **Motion graphics.** `render_gfx.mjs` renders the intro/outro cards and callout overlays from
   HTML with headless Chrome over the DevTools protocol, capturing frames and encoding them with
   FFmpeg at 60 fps into `/workspace/aero-demo/gfx/`.
4. **Mastering.** `master_edit.sh` trims each beat, composites the callouts, concatenates
   intro + beats + outro with FFmpeg (H.264, yuv420p, 1080p60) and writes
   `/workspace/cosmic-aerospace-demo.mp4` plus a contact sheet in `/workspace/aero-demo-frames/`.
   `stitch_final.sh` re-stitches the segments (padding the end of beat 5) without re-rendering.

## Running

```bash
# On nix-pc, from the repository root. Copy the Python film scripts where the runners expect them:
cp scripts/demo-video/film_demo.py /tmp/film_demo.py
bash scripts/demo-video/run_film.sh            # films beats into /tmp/aero-film-out
cp /tmp/aero-film-out/*.mp4 /workspace/aero-demo/raw/   # (create dirs as needed)
node scripts/demo-video/render_gfx.mjs         # intro/outro/callouts (needs google-chrome)
bash scripts/demo-video/master_edit.sh         # final 1080p60 master + contact sheet
```

Notes:
- The scripts reference absolute `/nix/store` paths for Xvfb, xdotool, Python and FFmpeg from the
  machine they were recorded on; update them if those store paths change.
- `run_beat5_clean.sh` expects `/tmp/film_beat5.py`; copy `film_beat5_perfect.py` there.
- Asset and config identifiers use the post-rename names (`share/aerospace`,
  `com.aerospace.AeroTasks`).
