#!/usr/bin/env bash
set -euo pipefail
SEG="/workspace/aero-demo/seg"
FRAMES="/workspace/aero-demo-frames"
OUT="/workspace/cosmic-aerospace-demo.mp4"

# Extend beat5.mp4 by cloning its final cosmic-term frame for 1.8s cleanly
ffmpeg -y -i "$SEG/beat5.mp4" -vf "tpad=stop_mode=clone:stop_duration=1.80,format=yuv420p" -c:v libx264 -preset fast -crf 15 -pix_fmt yuv420p "$SEG/beat5_pad.mp4" >/dev/null 2>&1
mv "$SEG/beat5_pad.mp4" "$SEG/beat5.mp4"

D0=$(ffprobe -v error -show_entries format=duration -of default=nw=1:nk=1 "$SEG/s0_intro.mp4")
D1=$(ffprobe -v error -show_entries format=duration -of default=nw=1:nk=1 "$SEG/beat1.mp4")
D2=$(ffprobe -v error -show_entries format=duration -of default=nw=1:nk=1 "$SEG/beat2.mp4")
D3=$(ffprobe -v error -show_entries format=duration -of default=nw=1:nk=1 "$SEG/beat3.mp4")
D4=$(ffprobe -v error -show_entries format=duration -of default=nw=1:nk=1 "$SEG/beat4.mp4")
D5=$(ffprobe -v error -show_entries format=duration -of default=nw=1:nk=1 "$SEG/beat5.mp4")
D6=$(ffprobe -v error -show_entries format=duration -of default=nw=1:nk=1 "$SEG/s6_outro.mp4")
echo "Durs: $D0 $D1 $D2 $D3 $D4 $D5 $D6"

F=0.45
O1=$(awk -v a="$D0" -v f="$F" 'BEGIN{printf "%.3f", a-f}')
O2=$(awk -v o="$O1" -v a="$D1" -v f="$F" 'BEGIN{printf "%.3f", o+a-f}')
O3=$(awk -v o="$O2" -v a="$D2" -v f="$F" 'BEGIN{printf "%.3f", o+a-f}')
O4=$(awk -v o="$O3" -v a="$D3" -v f="$F" 'BEGIN{printf "%.3f", o+a-f}')
O5=$(awk -v o="$O4" -v a="$D4" -v f="$F" 'BEGIN{printf "%.3f", o+a-f}')
O6=$(awk -v o="$O5" -v a="$D5" -v f="$F" 'BEGIN{printf "%.3f", o+a-f}')
echo "Offsets: $O1 $O2 $O3 $O4 $O5 $O6"

ffmpeg -y   -i "$SEG/s0_intro.mp4"   -i "$SEG/beat1.mp4"   -i "$SEG/beat2.mp4"   -i "$SEG/beat3.mp4"   -i "$SEG/beat4.mp4"   -i "$SEG/beat5.mp4"   -i "$SEG/s6_outro.mp4"   -filter_complex "
    [0:v][1:v]xfade=transition=fade:duration=$F:offset=$O1[x1];
    [x1][2:v]xfade=transition=fade:duration=$F:offset=$O2[x2];
    [x2][3:v]xfade=transition=fade:duration=$F:offset=$O3[x3];
    [x3][4:v]xfade=transition=fade:duration=$F:offset=$O4[x4];
    [x4][5:v]xfade=transition=fade:duration=$F:offset=$O5[x5];
    [x5][6:v]xfade=transition=fade:duration=$F:offset=$O6,format=yuv420p[vout]
  "   -map "[vout]"   -c:v libx264 -profile:v high -level 4.2 -preset medium -crf 18 -pix_fmt yuv420p   -movflags +faststart   "$OUT" >/dev/null 2>&1

echo "=== MASTER VIDEO SPECS ==="
ls -lh "$OUT"
ffprobe -v error -select_streams v:0 -show_entries stream=width,height,r_frame_rate,avg_frame_rate,pix_fmt,codec_name -show_entries format=duration,size,bit_rate -of default=nw=1 "$OUT"

T_TERM=$(awk -v o="$O6" 'BEGIN{printf "%.2f", o - 0.8}')
T_END=$(awk -v o="$O6" 'BEGIN{printf "%.2f", o + 2.4}')

ffmpeg -y -i "$OUT" -ss 2.4    -frames:v 1 "$FRAMES/01_title_card.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 5.2    -frames:v 1 "$FRAMES/02_beat1_taskbar_sweep.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 17.5   -frames:v 1 "$FRAMES/03_beat2_grouped_previews.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 31.0   -frames:v 1 "$FRAMES/04_beat3_aero_glass_shimmer.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 41.2   -frames:v 1 "$FRAMES/05_beat4_jumplist_tray.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss 58.5   -frames:v 1 "$FRAMES/06_beat5_start_menu_v2.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss "$T_TERM" -frames:v 1 "$FRAMES/07_beat5_terminal_launch.png" 2>/dev/null
ffmpeg -y -i "$OUT" -ss "$T_END"  -frames:v 1 "$FRAMES/08_end_card.png" 2>/dev/null

ffmpeg -y   -i "$FRAMES/01_title_card.png"   -i "$FRAMES/02_beat1_taskbar_sweep.png"   -i "$FRAMES/03_beat2_grouped_previews.png"   -i "$FRAMES/04_beat3_aero_glass_shimmer.png"   -i "$FRAMES/05_beat4_jumplist_tray.png"   -i "$FRAMES/06_beat5_start_menu_v2.png"   -i "$FRAMES/07_beat5_terminal_launch.png"   -i "$FRAMES/08_end_card.png"   -filter_complex "
    [0:v]scale=640:360[a0];[1:v]scale=640:360[a1];[2:v]scale=640:360[a2];[3:v]scale=640:360[a3];
    [4:v]scale=640:360[a4];[5:v]scale=640:360[a5];[6:v]scale=640:360[a6];[7:v]scale=640:360[a7];
    [a0][a1][a2][a3]hstack=inputs=4[top];
    [a4][a5][a6][a7]hstack=inputs=4[bot];
    [top][bot]vstack=inputs=2[grid]
  "   -map "[grid]" "$FRAMES/contact_sheet.png" 2>/dev/null
ls -lh "$FRAMES/"
