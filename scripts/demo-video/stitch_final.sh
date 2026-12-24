#!/usr/bin/env bash
set -euo pipefail
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/_edit.sh"
ffmpeg -y -i "$SEG/beat5.mp4" -vf "tpad=stop_mode=clone:stop_duration=1.80,format=yuv420p" -c:v libx264 -preset fast -crf 15 -pix_fmt yuv420p "$SEG/beat5_pad.mp4" >/dev/null 2>&1
mv "$SEG/beat5_pad.mp4" "$SEG/beat5.mp4"
durs=(); for f in s0_intro beat1 beat2 beat3 beat4 beat5 s6_outro; do
  durs+=("$(ffprobe -v error -show_entries format=duration -of default=nw=1:nk=1 "$SEG/$f.mp4")")
done
echo "Durs: ${durs[*]}"
read -r O1 O2 O3 O4 O5 O6 T_TERM T_END < <(awk -v d0="${durs[0]}" -v d1="${durs[1]}" -v d2="${durs[2]}" -v d3="${durs[3]}" -v d4="${durs[4]}" -v d5="${durs[5]}" 'BEGIN{f=0.45;o1=d0-f;o2=o1+d1-f;o3=o2+d2-f;o4=o3+d3-f;o5=o4+d4-f;o6=o5+d5-f;printf "%.3f %.3f %.3f %.3f %.3f %.3f %.2f %.2f\n",o1,o2,o3,o4,o5,o6,o6-0.8,o6+2.4}')
echo "Offsets: $O1 $O2 $O3 $O4 $O5 $O6"
stitch_and_sheet 18 "$O1" "$O2" "$O3" "$O4" "$O5" "$O6" "$T_TERM" "$T_END"
ls -lh "$FRAMES/"
