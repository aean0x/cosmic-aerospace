#!/usr/bin/env bash
set -euo pipefail
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/_edit.sh"
RAW="/workspace/aero-demo/raw"; GFX="/workspace/aero-demo/gfx"
rm -rf "$SEG" "$FRAMES"; mkdir -p "$SEG" "$FRAMES"

render_beat() {
  local idx="$1" in_mp4="$2" ss="$3" dur="$4" pad="${5:-0}" pf=""
  local td fo; td=$(awk -v d="$dur" -v p="$pad" 'BEGIN{printf "%.2f",d+p}'); fo=$(awk -v d="$td" 'BEGIN{printf "%.2f",d-0.85}')
  [ "$pad" != "0" ] && pf=",tpad=stop_mode=clone:stop_duration=${pad}"
  ffmpeg -y -ss "$ss" -i "$in_mp4" -loop 1 -t "$td" -i "$GFX/callout_${idx}.png" \
    -filter_complex "[0:v]fps=60,scale=1920:1080,setsar=1,setpts=PTS-STARTPTS${pf}[base];[1:v]fps=60,format=rgba,fade=t=in:st=0.35:d=0.45:alpha=1,fade=t=out:st=${fo}:d=0.45:alpha=1[ov];[base][ov]overlay=x=0:y='if(lt(t,0.35),-24,if(lt(t,0.85),-24*pow(1-(t-0.35)/0.50,3),0))':shortest=1,format=yuv420p[v]" \
    -map "[v]" -t "$td" -c:v libx264 -preset fast -crf 15 -pix_fmt yuv420p "$SEG/beat${idx}.mp4" >/dev/null 2>&1
  echo "Prepared $SEG/beat${idx}.mp4 (dur=${td}s)"
}
for p in intro:s0_intro outro:s6_outro; do
  ffmpeg -y -i "$GFX/${p%%:*}.mp4" -vf "fps=60,scale=1920:1080,setsar=1,format=yuv420p" -c:v libx264 -preset fast -crf 15 -pix_fmt yuv420p "$SEG/${p#*:}.mp4" >/dev/null 2>&1
done
while read -r i f ss dur pad; do render_beat "$i" "$RAW/$f" "$ss" "$dur" "$pad"; done <<'EOF'
1 beat1_taskbar.mp4          0.20 10.40 0
2 beat2_grouped_browsers.mp4 0.20 13.20 0
3 beat3_aero_shimmer.mp4     0.20 11.80 0
4 beat4_jumplist_tray.mp4    0.20 12.20 0
5 beat5_start_menu.mp4       0.20 20.30 1.80
EOF
stitch_and_sheet 19 3.15 13.10 25.85 37.20 48.95 70.60 69.8 73.0
