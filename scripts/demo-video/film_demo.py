#!/usr/bin/env python3
import os, subprocess, sys, time
from _common import DISPLAY, FFMPEG, HEIGHT, WIDTH, Pointer, Recorder, kill_procs, launch_brave_windows, run_beat234, run_beat5

def main():
    out_dir, work_dir = sys.argv[1], os.environ["WORK_DIR"]
    ptr = Pointer(960.0, 540.0)
    ptr.move_to(380, 920, 0.2); time.sleep(0.3)
    with Recorder(os.path.join(out_dir, "beat1_taskbar.mp4")):
        time.sleep(0.45); ptr.move_to(28, 1060, 0.85, -35); time.sleep(0.85)
        for x, d, w in [(88, 0.45, 0.30), (150, 0.42, 0.30), (212, 0.42, 0.30), (274, 0.42, 0.35), (1785, 1.85, 0.35), (1811, 0.35, 0.35), (1865, 0.45, 0.45), (1912, 0.40, 0.45)]:
            ptr.move_to(x, 1060, d); time.sleep(w)
        ptr.move_to(1680, 920, 0.65, 25); time.sleep(0.35)
    print("DONE BEAT 1", flush=True)
    brave = launch_brave_windows(work_dir)
    print("LAUNCHED 3 BRAVE WINDOWS", flush=True)
    subprocess.run([FFMPEG, "-y", "-f", "x11grab", "-draw_mouse", "0", "-video_size", f"{WIDTH}x{HEIGHT}", "-i", f"{DISPLAY}.0", "-frames:v", "1", os.path.join(out_dir, "debug_brave3.png")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    run_beat234(ptr, out_dir)
    kill_procs(brave); time.sleep(1.8)
    ptr.move_to(280, 900, 0.25); time.sleep(0.3)
    run_beat5(ptr, os.path.join(out_dir, "beat5_start_menu.mp4"))
    ptr.close()

if __name__ == "__main__":
    main()
