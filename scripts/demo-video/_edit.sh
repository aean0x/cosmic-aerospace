#!/usr/bin/env bash
set -euo pipefail
SEG="/workspace/aero-demo/seg"
FRAMES="/workspace/aero-demo-frames"
OUT="/workspace/cosmic-aerospace-demo.mp4"

stitch_and_sheet() {
  local crf="$1" o1="$2" o2="$3" o3="$4" o4="$5" o5="$6" o6="$7" t_term="$8" t_end="$9"
  ffmpeg -y -i "$SEG/s0_intro.mp4" -i "$SEG/beat1.mp4" -i "$SEG/beat2.mp4" -i "$SEG/beat3.mp4" -i "$SEG/beat4.mp4" -i "$SEG/beat5.mp4" -i "$SEG/s6_outro.mp4" \
    -filter_complex "[0:v][1:v]xfade=transition=fade:duration=0.45:offset=$o1[x1];[x1][2:v]xfade=transition=fade:duration=0.45:offset=$o2[x2];[x2][3:v]xfade=transition=fade:duration=0.45:offset=$o3[x3];[x3][4:v]xfade=transition=fade:duration=0.45:offset=$o4[x4];[x4][5:v]xfade=transition=fade:duration=0.45:offset=$o5[x5];[x5][6:v]xfade=transition=fade:duration=0.45:offset=$o6,format=yuv420p[vout]" \
    -map "[vout]" -c:v libx264 -profile:v high -level 4.2 -preset medium -crf "$crf" -pix_fmt yuv420p -movflags +faststart "$OUT" >/dev/null 2>&1
  echo "=== MASTER VIDEO SPECS ==="; ls -lh "$OUT"
  ffprobe -v error -select_streams v:0 -show_entries stream=width,height,r_frame_rate,avg_frame_rate,pix_fmt,codec_name -show_entries format=duration,size,bit_rate -of default=nw=1 "$OUT"
  local specs=( "2.4:01_title_card" "5.2:02_beat1_taskbar_sweep" "17.5:03_beat2_grouped_previews" "31.0:04_beat3_aero_glass_shimmer" "41.2:05_beat4_jumplist_tray" "58.5:06_beat5_start_menu_v2" "$t_term:07_beat5_terminal_launch" "$t_end:08_end_card" )
  local inputs=()
  for sp in "${specs[@]}"; do
    ffmpeg -y -i "$OUT" -ss "${sp%%:*}" -frames:v 1 "$FRAMES/${sp#*:}.png" 2>/dev/null
    inputs+=(-i "$FRAMES/${sp#*:}.png")
  done
  ffmpeg -y "${inputs[@]}" -filter_complex "[0:v]scale=640:360[a0];[1:v]scale=640:360[a1];[2:v]scale=640:360[a2];[3:v]scale=640:360[a3];[4:v]scale=640:360[a4];[5:v]scale=640:360[a5];[6:v]scale=640:360[a6];[7:v]scale=640:360[a7];[a0][a1][a2][a3]hstack=inputs=4[top];[a4][a5][a6][a7]hstack=inputs=4[bot];[top][bot]vstack=inputs=2[grid]" -map "[grid]" "$FRAMES/contact_sheet.png" 2>/dev/null
}
