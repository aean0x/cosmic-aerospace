#!/usr/bin/env python3
import os, subprocess, sys, time
from _common import Pointer, kill_procs, launch_brave_windows, run_beat234, run_beat5

def main():
    out_dir, work_dir = sys.argv[1], os.environ["WORK_DIR"]
    ptr = Pointer(320.0, 880.0)
    ptr.move_to(28, 1060, 0.2); ptr.click(1); time.sleep(1.5)
    ptr.move_to(960, 500, 0.2); ptr.click(1); time.sleep(0.8)
    ptr.move_to(320, 880, 0.2); time.sleep(0.3)
    run_beat5(ptr, os.path.join(out_dir, "beat5_start_menu.mp4"), (880, 390), (790, 460), 460)
    subprocess.run(["pkill", "-f", "cosmic-term"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.0)
    brave = launch_brave_windows(work_dir)
    print("LAUNCHED 3 BRAVE WINDOWS", flush=True)
    run_beat234(ptr, out_dir)
    kill_procs(brave); ptr.close()

if __name__ == "__main__":
    main()
