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
OUT_DIR = sys.argv[1]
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

    def drag_to(self, tx: float, ty: float, duration: float = 1.0, button: int = 1, arc: float = 0.0):
        self.mousedown(button)
        time.sleep(0.08)
        self.move_to(tx, ty, duration=duration, arc=arc)
        time.sleep(0.08)
        self.mouseup(button)

    def type_text(self, text: str, delay: float = 0.095):
        for ch in text:
            self.send("key space" if ch == " " else f"key {ch}")
            time.sleep(delay)

    def key(self, k: str):
        self.send(f"key {k}")

    def close(self):
        try:
            self.proc.stdin.close()
            self.proc.wait(timeout=3)
        except Exception:
            self.proc.kill()


class Recorder:
    def __init__(self, path: str):
        self.path = path
        self.proc = None

    def __enter__(self):
        self.proc = subprocess.Popen(
            [
                FFMPEG, "-y", "-f", "x11grab", "-framerate", "60", "-draw_mouse", "0",
                "-video_size", f"{WIDTH}x{HEIGHT}", "-i", f"{DISPLAY}.0",
                "-c:v", "libx264", "-preset", "ultrafast", "-crf", "14", "-pix_fmt", "yuv420p",
                self.path,
            ],
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        time.sleep(0.35)
        return self

    def __exit__(self, *args):
        if self.proc:
            self.proc.send_signal(signal.SIGINT)
            try:
                self.proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
        time.sleep(0.2)


def launch_brave_windows(work_dir: str):
    pages_dir = os.path.join(work_dir, "pages")
    os.makedirs(pages_dir, exist_ok=True)

    p1 = os.path.join(pages_dir, "overview.html")
    p2 = os.path.join(pages_dir, "shaders.html")
    p3 = os.path.join(pages_dir, "benchmarks.html")
    p4 = os.path.join(pages_dir, "design.html")
    p5 = os.path.join(pages_dir, "release.html")

    base_css = """
    * { box-sizing: border-box; margin: 0; padding: 0; }
    body {
      font-family: 'Segoe UI', 'Inter', system-ui, sans-serif;
      min-height: 100vh;
      padding: 44px 52px;
      color: #162235;
      background: linear-gradient(145deg, #eef5fc 0%, #f8fbff 55%, #e6f0fb 100%);
    }
    .badge {
      display: inline-block; padding: 6px 14px; border-radius: 999px;
      font-size: 12px; font-weight: 700; letter-spacing: 0.1em; text-transform: uppercase;
      background: rgba(24, 118, 210, 0.12); color: #125ea8; margin-bottom: 16px;
    }
    h1 { font-size: 38px; font-weight: 700; letter-spacing: -0.02em; margin-bottom: 12px; }
    p.lead { font-size: 17px; color: #435772; max-width: 680px; line-height: 1.55; margin-bottom: 30px; }
    .grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 18px; }
    .card {
      background: rgba(255,255,255,0.82); border: 1px solid rgba(110,162,218,0.32);
      border-radius: 12px; padding: 20px; box-shadow: 0 8px 24px rgba(18,52,96,0.06);
    }
    .card h3 { font-size: 15px; margin-bottom: 6px; color: #0e4a84; }
    .card p { font-size: 13.5px; color: #526782; line-height: 1.45; }
    """

    with open(p1, "w") as f:
        f.write(f"<!doctype html><html><head><title>COSMIC Aerospace — Evolved Aero</title><style>{base_css}</style></head><body>"
                "<span class='badge'>Alternate-Universe Windows 8</span>"
                "<h1>COSMIC Aerospace</h1>"
                "<p class='lead'>Native Wayland Aero Glass compositor shaders, full-width 40px glass taskbar, grouped live previews, and Win7-faithful chrome for COSMIC Desktop.</p>"
                "<div class='grid'>"
                "<div class='card'><h3>Real-Time Glass Shaders</h3><p>Dual-pass Kawase blur with live reflection translation, specular borders, and active corner glow.</p></div>"
                "<div class='card'><h3>Full-Width 40px Taskbar</h3><p>300ms Start orb hover crossfade, grouped live previews, and native Jump Lists.</p></div>"
                "<div class='card'><h3>Start Menu v2</h3><p>Live Wayland xdg_popup resizing, draggable sidebar divider, and instant keyboard search.</p></div>"
                "</div></body></html>")

    with open(p2, "w") as f:
        f.write(f"<!doctype html><html><head><title>Glass Shaders — Architecture</title><style>{base_css}</style></head><body>"
                "<span class='badge'>Compositor Pipeline</span><h1>Live Aero Glass Architecture</h1>"
                "<p class='lead'>Hardware-accelerated blur, reflection parallax translation, and active/unfocused frame corner glow.</p></body></html>")

    with open(p3, "w") as f:
        f.write(f"<!doctype html><html><head><title>Wayland — 60fps Glass</title><style>{base_css}</style></head><body>"
                "<span class='badge'>Performance</span><h1>Zero-Copy Wayland Glass</h1>"
                "<p class='lead'>Smooth 60fps window dragging and live thumbnail previews directly on cosmic-comp.</p></body></html>")

    with open(p4, "w") as f:
        f.write(f"<!doctype html><html><head><title>Design System — Aerospace</title><style>{base_css}"
                "body{background:linear-gradient(145deg,#eaf4ff 0%,#ddeeff 100%);}</style></head><body>"
                "<span class='badge'>Visual Spec</span><h1>Aerospace Glass Tokens</h1>"
                "<p class='lead'>8px translucent L/R/B borders, flush-top PNG caption buttons, and subtle white tab underglow.</p>"
                "<div class='grid'>"
                "<div class='card'><h3>Active Tint</h3><p>Hue 210° · Sat 54% · Intensity 107</p></div>"
                "<div class='card'><h3>Specular Rim</h3><p>1px crisp inner highlight + outer hairline</p></div>"
                "<div class='card'><h3>Drop Shadows</h3><p>Authentic Win7 popup &amp; menu elevation</p></div>"
                "</div></body></html>")

    with open(p5, "w") as f:
        f.write(f"<!doctype html><html><head><title>Release Notes — Aerospace</title><style>{base_css}"
                "body{background:linear-gradient(145deg,#f2eefc 0%,#e7f1fd 100%);}</style></head><body>"
                "<span class='badge'>Release e146014</span><h1>What's New in COSMIC Aerospace</h1>"
                "<p class='lead'>Grouped taskbar previews, Win7 popup drop shadows, compact tray widgets, and Start Menu v2 live resizing.</p>"
                "<div class='grid'>"
                "<div class='card'><h3>Start Menu v2</h3><p>Cinnamon-style Aero Start with live corner &amp; pane resize.</p></div>"
                "<div class='card'><h3>Taskbar Previews</h3><p>Multi-window thumbnail strip with Aero Peek &amp; drop shadows.</p></div>"
                "<div class='card'><h3>Compact Tray</h3><p>20% tighter applet width matching Win7 tray density.</p></div>"
                "</div></body></html>")

    profile_dir = os.path.join(work_dir, "brave-profile")
    os.makedirs(os.path.join(profile_dir, "Default"), exist_ok=True)
    with open(os.path.join(profile_dir, "Default", "Preferences"), "w") as f:
        f.write('''{
  "browser": {
    "custom_chrome_frame": true,
    "theme": { "color_scheme2": 1 }
  },
  "extensions": {
    "theme": { "use_system": true, "system_theme": 1 }
  },
  "brave": {
    "new_tab_page": { "show_background_image": false }
  }
}''')

    brave_bin = "/etc/profiles/per-user/aean/bin/brave"
    common = [
        brave_bin,
        f"--user-data-dir={profile_dir}",
        "--ozone-platform=wayland",
        "--gtk-version=3",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-sync",
        "--new-window",
    ]
    procs = []
    procs.append(subprocess.Popen(
        common + ["--window-size=1040,660", f"file://{p1}", f"file://{p2}", f"file://{p3}"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True,
    ))
    time.sleep(3.5)
    procs.append(subprocess.Popen(
        common + ["--window-size=940,600", f"file://{p4}"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True,
    ))
    time.sleep(2.2)
    procs.append(subprocess.Popen(
        common + ["--window-size=940,600", f"file://{p5}"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True,
    ))
    time.sleep(3.5)
    return procs


def main():
    work_dir = os.environ["WORK_DIR"]
    ptr = Pointer()

    # ==========================================================
    # BEAT 5 FIRST (100% clean desktop!): Start Menu v2 Showcase
    # ==========================================================
    # Warm up Start menu once before recording so desktop entries & textures are cached
    ptr.move_to(28, 1060, duration=0.2)
    ptr.click(1)
    time.sleep(1.5)
    ptr.move_to(960, 500, duration=0.2)
    ptr.click(1)
    time.sleep(0.8)

    ptr.move_to(320, 880, duration=0.2)
    time.sleep(0.3)
    with Recorder(os.path.join(OUT_DIR, "beat5_start_menu.mp4")):
        time.sleep(0.35)
        # 1. Click Start orb -> Start Menu v2 opens crisply
        ptr.move_to(28, 1060, duration=0.65, arc=-20)
        time.sleep(0.25)
        ptr.click(1)
        time.sleep(1.10)
        # 2. Glide to top-right corner resize hitbox (693, 555) -> live window resize!
        ptr.move_to(693, 555, duration=0.80, arc=-25)
        time.sleep(0.35)
        ptr.mousedown(1)
        time.sleep(0.10)
        ptr.move_to(880, 390, duration=1.35)
        time.sleep(0.45)
        ptr.move_to(790, 460, duration=0.95)
        time.sleep(0.10)
        ptr.mouseup(1)
        time.sleep(0.55)
        # 3. Glide to left sidebar divider (196, 750) -> highlight & live left-pane resize!
        ptr.move_to(196, 750, duration=0.80, arc=20)
        time.sleep(0.40)
        ptr.mousedown(1)
        time.sleep(0.10)
        ptr.move_to(275, 750, duration=1.10)
        time.sleep(0.45)
        ptr.move_to(220, 750, duration=0.85)
        time.sleep(0.10)
        ptr.mouseup(1)
        time.sleep(0.50)
        # 4. Click search box (460, 1008) -> type "terminal" -> Return -> launches cosmic-term!
        ptr.move_to(460, 1008, duration=0.65, arc=-15)
        time.sleep(0.20)
        ptr.click(1)
        time.sleep(0.25)
        ptr.type_text("terminal", delay=0.095)
        time.sleep(1.15)
        ptr.key("Return")
        time.sleep(2.40)
    print("DONE BEAT 5", flush=True)

    # Close cosmic-term before launching Brave windows
    subprocess.run(["pkill", "-f", "cosmic-term"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.0)

    # ==========================================================
    # Launch 3 Brave windows (COSMIC Aerospace branding!)
    # ==========================================================
    brave_procs = launch_brave_windows(work_dir)
    print("LAUNCHED 3 BRAVE WINDOWS", flush=True)

    # ==========================================================
    # BEAT 2: Grouped 3-Browser Multi-Tasking (preview + Aero Peek + drag reorder)
    # ==========================================================
    ptr.move_to(480, 860, duration=0.25)
    time.sleep(0.3)
    with Recorder(os.path.join(OUT_DIR, "beat2_grouped_browsers.mp4")):
        time.sleep(0.40)
        ptr.move_to(274, 1060, duration=0.75, arc=-20)
        time.sleep(1.30)
        ptr.move_to(145, 950, duration=0.60, arc=-15)
        time.sleep(0.70)
        ptr.move_to(355, 950, duration=0.55)
        time.sleep(0.75)
        ptr.move_to(565, 950, duration=0.55)
        time.sleep(0.70)
        ptr.move_to(145, 950, duration=0.55)
        time.sleep(0.25)
        ptr.click(1)
        time.sleep(0.70)
        ptr.move_to(274, 1060, duration=0.55, arc=15)
        time.sleep(0.20)
        ptr.drag_to(125, 1060, duration=1.20, button=1)
        time.sleep(0.40)
        ptr.drag_to(274, 1060, duration=1.20, button=1)
        time.sleep(0.35)
        ptr.move_to(520, 860, duration=0.55, arc=-20)
        time.sleep(0.30)
    print("DONE BEAT 2", flush=True)

    # ==========================================================
    # BEAT 3: Browser Aero Theme & Live Glass Shimmer
    # ==========================================================
    ptr.move_to(720, 206, duration=0.25)
    time.sleep(0.3)
    with Recorder(os.path.join(OUT_DIR, "beat3_aero_shimmer.mp4")):
        time.sleep(0.40)
        ptr.move_to(560, 206, duration=0.50)
        time.sleep(0.28)
        ptr.move_to(780, 206, duration=0.50)
        time.sleep(0.28)
        ptr.move_to(980, 206, duration=0.50)
        time.sleep(0.30)
        ptr.move_to(1180, 206, duration=0.50)
        time.sleep(0.20)
        ptr.mousedown(1)
        time.sleep(0.08)
        ptr.move_to(1420, 140, duration=1.30, arc=-30)
        ptr.move_to(1460, 320, duration=1.20, arc=25)
        ptr.move_to(980, 360, duration=1.40, arc=35)
        ptr.move_to(920, 170, duration=1.30, arc=-25)
        ptr.move_to(1160, 200, duration=1.05, arc=15)
        time.sleep(0.10)
        ptr.mouseup(1)
        time.sleep(0.35)
        ptr.move_to(1410, 200, duration=0.60)
        time.sleep(0.50)
    print("DONE BEAT 3", flush=True)

    # ==========================================================
    # BEAT 4: Jump List & Tray Applet
    # ==========================================================
    ptr.move_to(450, 900, duration=0.25)
    time.sleep(0.3)
    with Recorder(os.path.join(OUT_DIR, "beat4_jumplist_tray.mp4")):
        time.sleep(0.35)
        ptr.move_to(274, 1060, duration=0.65, arc=-20)
        time.sleep(0.20)
        ptr.click(3)
        time.sleep(1.05)
        ptr.move_to(274, 985, duration=0.50)
        time.sleep(0.60)
        ptr.move_to(274, 955, duration=0.45)
        time.sleep(0.70)
        ptr.move_to(520, 900, duration=0.45, arc=-15)
        ptr.click(1)
        time.sleep(0.35)
        ptr.move_to(1865, 1060, duration=1.15, arc=-35)
        time.sleep(0.20)
        ptr.click(1)
        time.sleep(1.70)
        ptr.move_to(1811, 1060, duration=0.50)
        time.sleep(0.18)
        ptr.click(1)
        time.sleep(1.65)
        ptr.move_to(1500, 880, duration=0.50, arc=-20)
        ptr.click(1)
        time.sleep(0.30)
    print("DONE BEAT 4", flush=True)

    for p in brave_procs:
        try:
            os.killpg(os.getpgid(p.pid), signal.SIGTERM)
        except Exception:
            pass
    ptr.close()


if __name__ == "__main__":
    main()
