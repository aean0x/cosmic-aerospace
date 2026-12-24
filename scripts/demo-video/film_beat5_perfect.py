#!/usr/bin/env python3
import subprocess, sys, time
from _common import Pointer, Recorder, kill_procs

def main():
    ptr, term = Pointer(320.0, 880.0), None
    time.sleep(0.4)
    try:
        with Recorder(sys.argv[1]):
            ptr.move_to(28, 1060, 0.65, -20); time.sleep(0.25); ptr.click(1); time.sleep(1.20)
            ptr.move_to(300, 780, 0.70, -20); time.sleep(1.20)
            ptr.move_to(690, 557, 0.75, -15); time.sleep(0.35)
            ptr.mousedown(1); time.sleep(0.10); ptr.move_to(565, 645, 1.15); time.sleep(0.45); ptr.move_to(685, 560, 1.15); time.sleep(0.10); ptr.mouseup(1); time.sleep(0.55)
            ptr.move_to(197, 750, 0.75, 18); time.sleep(0.35)
            ptr.mousedown(1); time.sleep(0.10); ptr.move_to(272, 750, 1.05); time.sleep(0.40); ptr.move_to(215, 750, 0.80); time.sleep(0.10); ptr.mouseup(1); time.sleep(0.50)
            ptr.move_to(420, 1005, 0.60, -15); time.sleep(0.20); ptr.click(1); time.sleep(0.25)
            ptr.type_text("fksmljau", 0.095); time.sleep(1.15); ptr.key("Return"); time.sleep(0.15)
            term = subprocess.Popen(["/run/current-system/sw/bin/cosmic-term"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
            time.sleep(4.60)
    finally:
        if term: kill_procs([term])
        ptr.close()

if __name__ == "__main__":
    main()
