#!/usr/bin/env bash
set -euo pipefail

RAW="/workspace/aero-demo/raw"
GFX="/workspace/aero-demo/gfx"
SEG="/workspace/aero-demo/seg"
FRAMES="/workspace/aero-demo-frames"
OUT="/workspace/cosmic-aerospace-demo.mp4"

rm -rf "$SEG" "$FRAMES"
mkdir -p "$SEG" "$FRAMES"

render_beat() {
  local idx="$1" in_mp4="$2" ss="$3" dur="$4" extra_pad="${5:-0}"
  local callout="$GFX/callout_${idx}.png"
  local out_mp4="$SEG/beat${idx}.mp4"
  local total_dur fade_out_start pad_filter=""
  total_dur=$(awk -v d="$dur" -v p="$extra_pad" 'BEGIN { printf "%.2f", d + p }')
  fade_out_start=$(awk -v d="$total_dur" 'BEGIN { printf "%.2f", d - 0.85 }')
  if [ "$extra_pad" != "0" ]; then
    pad_filter=",tpad=stop_mode=clone:stop_duration=${extra_pad}"
  fi

  ffmpeg -y -ss "$ss" -i "$in_mp4"     -loop 1 -t "$total_dur" -i "$callout"     -filter_complex "
      [0:v]fps=60,scale=1920:1080,setsar=1,setpts=PTS-STARTPTS${pad_filter}[base];
      [1:v]fps=60,format=rgba,fade=t=in:st=0.35:d=0.45:alpha=1,fade=t=out:st=${fade_out_start}:d=0.45:alpha=1[ov];
      [base][ov]overlay=x=0:y='if(lt(t,0.35),-24,if(lt(t,0.85),-24*pow(1-(t-0.35)/0.50,3),0))':shortest=1,format=yuv420p[v]
    "     -map "[v]" -t "$total_dur" -c:v libx264 -preset fast -crf 15 -pix_fmt yuv420p "$out_mp4" >/dev/null 2>&1
  echo "Prepared $out_mp4 (dur=${total_dur}s)"
}

ffmpeg -y -i "$GFX/intro.mp4" -vf "fps=60,scale=1920:1080,setsar=1,format=yuv420p" -c:v libx264 -preset fast -crf 15 -pix_fmt yuv420p "$SEG/s0_intro.mp4" >/dev/null 2>&1
ffmpeg -y -i "$GFX/outro.mp4" -vf "fps=60,scale=1920:1080,setsar=1,format=yuv420p" -c:v libx264 -preset fast -crf 15 -pix_fmt yuv420p "$SEG/s6_outro.mp4" >/dev/null 2>&1

render_beat 1 "$RAW/beat1_taskbar.mp4"          0.20 10.40 0
render_beat 2 "$RAW/beat2_grouped_browsers.mp4" 0.20 13.20 0
render_beat 3 "$RAW/beat3_aero_shimmer.mp4"     0.20 11.80 0
render_beat 4 "$RAW/beat4_jumplist_tray.mp4"    0.20 12.20 0
render_beat 5 "$RAW/beat5_start_menu.mp4"       0.20 20.30 1.80

# Offsets (d=0.45):
# s0=3.60 -> o1=3.15
# b1=10.40 -> o2=13.10
# b2=13.20 -> o3=25.85
# b3=11.80 -> o4=37.20
# b4=12.20 -> o5=48.95
# b5=22.10 -> o6=70.60
# total = 70.60 + 3.60 = 74.20s

ffmpeg -y   -i "$SEG/s0_intro.mp4"   -i "$SEG/beat1.mp4"   -i "$SEG/beat2.mp4"   -i "$SEG/beat3.mp4"   -i "$SEG/beat4.mp4"   -i "$SEG/beat5.mp4"   -i "$SEG/s6_outro.mp4"   -filter_complex "
    [0:v][1:v]xfade=transition=fade:duration=0.45:offset=3.15[x1];
    [x1][2:v]xfade=transition=fade:duration=0.45:offset=13.10[x2];
    [x2][3:v]xfade=transition=fade:duration=0.45:offset=25.85[x3];
    [x3][4:v]xfade=transition=fade:duration=0.45:offset=37.20[x4];
    [x4][5:v]xfade=transition=fade:duration=0.45:offset=48.95[x5];
    [x5][6:v]xfade=transition=fade:duration=0.45:offset=70.60,format=yuv420p[vout]
  "   -map "[vout]"   -c:v libx264 -profile:v high -level 4.2 -preset medium -crf 19 -pix_fmt yuv420p   -movflags +faststart   "$OUT" >/dev/null 2>&1

echo "=== MASTER VIDEO SPECS ==="
ls -lh "$OUT"
ffprobe -v error -select_streams v:0 -show_entries stream=width,height,r_frame_rate,avg_frame_rate,pix_fmt,codec_name -show_entries format=duration,size,bit_rate -of default=nw=1 "$OUT"

ffmpeg -y -i "$OUT" -ss 2.4  -frames:v 1 "$FRAMES/01_title_card.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 5.2  -frames:v 1 "$FRAMES/02_beat1_taskbar_sweep.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 17.5 -frames:v 1 "$FRAMES/03_beat2_grouped_previews.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 31.0 -frames:v 1 "$FRAMES/04_beat3_aero_glass_shimmer.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 41.2 -frames:v 1 "$FRAMES/05_beat4_jumplist_tray.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 58.5 -frames:v 1 "$FRAMES/06_beat5_start_menu_v2.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 69.8 -frames:v 1 "$FRAMES/07_beat5_terminal_launch.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 73.0 -frames:v 1 "$FRAMES/08_end_card.png" 2>/dev/null

ffmpeg -y   -i "$FRAMES/01_title_card.png"   -i "$FRAMES/02_beat1_taskbar_sweep.png"   -i "$FRAMES/03_beat2_grouped_previews.png"   -i "$FRAMES/04_beat3_aero_glass_shimmer.png"   -i "$FRAMES/05_beat4_jumplist_tray.png"   -i "$FRAMES/06_beat5_start_menu_v2.png"   -i "$FRAMES/07_beat5_terminal_launch.png"   -i "$FRAMES/08_end_card.png"   -filter_complex "
    [0:v]scale=640:360[a0];[1:v]scale=640:360[a1];[2:v]scale=640:360[a2];[3:v]scale=640:360[a3];
    [4:v]scale=640:360[a4];[5:v]scale=640:360[a5];[6:v]scale=640:360[a6];[7:v]scale=640:360[a7];
    [a0][a1][a2][a3]hstack=inputs=4[top];
    [a4][a5][a6][a7]hstack=inputs=4[bot];
    [top][bot]vstack=inputs=2[grid]
  "   -map "[grid]" "$FRAMES/contact_sheet.png" 2>/dev/null
