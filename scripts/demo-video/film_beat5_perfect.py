#!/usr/bin/env python3
import math
import os
import signal
import subprocess
import sys
import time

XDOTOOL = "/nix/store/1bqs4wgpcxr0xm632w3j2bv9xflsf7gq-xdotool-3.20211022.1/bin/xdotool"
FFMPEG = "/nix/store/yvh0rlis4cjgx14d6g0rkrxmg4q5gj8q-ffmpeg-full-8.1.3-bin/bin/ffmpeg"
DISPLAY = os.environ["DISPLAY"]
OUT_FILE = sys.argv[1]
WIDTH = 1920
HEIGHT = 1080


class Pointer:
    def __init__(self):
        self.proc = subprocess.Popen(
            [XDOTOOL, "-"],
            stdin=subprocess.PIPE,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            text=True,
            bufsize=1,
        )
        self.x = 320.0
        self.y = 880.0
        self.send(f"mousemove {int(self.x)} {int(self.y)}")

    def send(self, cmd: str):
        self.proc.stdin.write(cmd + "\n")
        self.proc.stdin.flush()

    @staticmethod
    def ease_in_out(t: float) -> float:
        return t * t * (3.0 - 2.0 * t)

    def move_to(self, tx: float, ty: float, duration: float = 0.7, arc: float = 0.0):
        sx, sy = self.x, self.y
        steps = max(2, int(duration * 60))
        t0 = time.monotonic()
        dx, dy = tx - sx, ty - sy
        dist = math.hypot(dx, dy) or 1.0
        nx, ny = -dy / dist, dx / dist
        for i in range(1, steps + 1):
            frac = i / steps
            e = self.ease_in_out(frac)
            bend = math.sin(math.pi * frac) * arc
            cx = max(1, min(WIDTH - 2, sx + dx * e + nx * bend))
            cy = max(1, min(HEIGHT - 2, sy + dy * e + ny * bend))
            self.send(f"mousemove {int(round(cx))} {int(round(cy))}")
            dt = (t0 + duration * frac) - time.monotonic()
            if dt > 0:
                time.sleep(dt)
        self.x, self.y = tx, ty

    def click(self, button: int = 1):
        self.send(f"click {button}")

    def mousedown(self, button: int = 1):
        self.send(f"mousedown {button}")

    def mouseup(self, button: int = 1):
        self.send(f"mouseup {button}")

    def type_keys(self, keys: str, delay: float = 0.095):
        for ch in keys:
            self.send(f"key {ch}")
            time.sleep(delay)

    def key(self, k: str):
        self.send(f"key {k}")

    def close(self):
        try:
            self.proc.stdin.close()
            self.proc.wait(timeout=3)
        except Exception:
            self.proc.kill()


def main():
    ptr = Pointer()
    time.sleep(0.4)
    term_proc = None

    rec = subprocess.Popen(
        [
            FFMPEG, "-y", "-f", "x11grab", "-framerate", "60", "-draw_mouse", "0",
            "-video_size", f"{WIDTH}x{HEIGHT}", "-i", f"{DISPLAY}.0",
            "-c:v", "libx264", "-preset", "ultrafast", "-crf", "14", "-pix_fmt", "yuv420p",
            OUT_FILE,
        ],
        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    time.sleep(0.35)

    try:
        # 1. Click Start orb -> Start Menu v2 opens and paints cleanly
        ptr.move_to(28, 1060, duration=0.65, arc=-20)
        time.sleep(0.25)
        ptr.click(1)
        time.sleep(1.20)
        ptr.move_to(300, 780, duration=0.70, arc=-20)
        time.sleep(1.20)

        # 2. Top-right corner resize grip (690, 557) -> smooth inward then outward live window resize!
        ptr.move_to(690, 557, duration=0.75, arc=-15)
        time.sleep(0.35)
        ptr.mousedown(1)
        time.sleep(0.10)
        ptr.move_to(565, 645, duration=1.15)
        time.sleep(0.45)
        ptr.move_to(685, 560, duration=1.15)
        time.sleep(0.10)
        ptr.mouseup(1)
        time.sleep(0.55)

        # 3. Left sidebar divider (197, 750) -> highlight & live left-pane resize!
        ptr.move_to(197, 750, duration=0.75, arc=18)
        time.sleep(0.35)
        ptr.mousedown(1)
        time.sleep(0.10)
        ptr.move_to(272, 750, duration=1.05)
        time.sleep(0.40)
        ptr.move_to(215, 750, duration=0.80)
        time.sleep(0.10)
        ptr.mouseup(1)
        time.sleep(0.50)

        # 4. Search box (420, 1005) -> type "terminal" -> Return -> launches cosmic-term!
        ptr.move_to(420, 1005, duration=0.60, arc=-15)
        time.sleep(0.20)
        ptr.click(1)
        time.sleep(0.25)
        ptr.type_keys("fksmljau", delay=0.095)
        time.sleep(1.15)
        ptr.key("Return")
        time.sleep(0.15)
        term_proc = subprocess.Popen(
            ["/run/current-system/sw/bin/cosmic-term"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True,
        )
        time.sleep(4.60)
    finally:
        rec.send_signal(signal.SIGINT)
        try:
            rec.wait(timeout=10)
        except subprocess.TimeoutExpired:
            rec.kill()
        if term_proc:
            try:
                os.killpg(os.getpgid(term_proc.pid), signal.SIGTERM)
            except Exception:
                pass
        ptr.close()


if __name__ == "__main__":
    main()
