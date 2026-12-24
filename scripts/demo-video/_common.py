#!/usr/bin/env python3
import math, os, shutil, signal, subprocess, time
XDOTOOL = shutil.which("xdotool") or "/nix/store/1bqs4wgpcxr0xm632w3j2bv9xflsf7gq-xdotool-3.20211022.1/bin/xdotool"
FFMPEG = shutil.which("ffmpeg") or "/nix/store/yvh0rlis4cjgx14d6g0rkrxmg4q5gj8q-ffmpeg-full-8.1.3-bin/bin/ffmpeg"
BRAVE = shutil.which("brave") or "/etc/profiles/per-user/aean/bin/brave"
DISPLAY, WIDTH, HEIGHT = os.environ["DISPLAY"], 1920, 1080

class Pointer:
    def __init__(self, x=960.0, y=540.0):
        self.proc = subprocess.Popen([XDOTOOL, "-"], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, text=True, bufsize=1)
        self.x, self.y = x, y; self.send(f"mousemove {int(x)} {int(y)}")
    def send(self, c: str): self.proc.stdin.write(c + "\n"); self.proc.stdin.flush()
    def move_to(self, tx: float, ty: float, dur: float = 0.7, arc: float = 0.0):
        sx, sy, steps, t0 = self.x, self.y, max(2, int(dur * 60)), time.monotonic()
        dx, dy = tx - sx, ty - sy; dist = math.hypot(dx, dy) or 1.0; nx, ny = -dy / dist, dx / dist
        for i in range(1, steps + 1):
            f = i / steps; e, bend = f * f * (3.0 - 2.0 * f), math.sin(math.pi * f) * arc
            self.send(f"mousemove {int(round(max(1, min(WIDTH - 2, sx + dx * e + nx * bend))))} {int(round(max(1, min(HEIGHT - 2, sy + dy * e + ny * bend))))}")
            dt = t0 + dur * f - time.monotonic()
            if dt > 0: time.sleep(dt)
        self.x, self.y = tx, ty
    def click(self, b=1): self.send(f"click {b}")
    def mousedown(self, b=1): self.send(f"mousedown {b}")
    def mouseup(self, b=1): self.send(f"mouseup {b}")
    def key(self, k): self.send(f"key {k}")
    def drag_to(self, tx, ty, dur=1.0, b=1, arc=0.0): self.mousedown(b); time.sleep(0.08); self.move_to(tx, ty, dur, arc); time.sleep(0.08); self.mouseup(b)
    def type_text(self, text, delay=0.09):
        for ch in text: self.send("key space" if ch == " " else f"key {ch}"); time.sleep(delay)
    def close(self):
        try: self.proc.stdin.close(); self.proc.wait(timeout=3)
        except Exception: self.proc.kill()

class Recorder:
    def __init__(self, path): self.path, self.proc = path, None
    def __enter__(self):
        self.proc = subprocess.Popen([FFMPEG, "-y", "-f", "x11grab", "-framerate", "60", "-draw_mouse", "0", "-video_size", f"{WIDTH}x{HEIGHT}", "-i", f"{DISPLAY}.0", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "14", "-pix_fmt", "yuv420p", self.path], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(0.35); return self
    def __exit__(self, *_):
        if self.proc:
            self.proc.send_signal(signal.SIGINT)
            try: self.proc.wait(timeout=10)
            except subprocess.TimeoutExpired: self.proc.kill()
        time.sleep(0.2)

def launch_brave_windows(work_dir: str):
    pages = os.path.join(work_dir, "pages"); os.makedirs(pages, exist_ok=True)
    css = "*{box-sizing:border-box;margin:0;padding:0}body{font-family:'Segoe UI','Inter',system-ui,sans-serif;min-height:100vh;padding:44px 52px;color:#162235;background:linear-gradient(145deg,#eef5fc 0%,#f8fbff 55%,#e6f0fb 100%)}.badge{display:inline-block;padding:6px 14px;border-radius:999px;font-size:12px;font-weight:700;letter-spacing:.1em;text-transform:uppercase;background:rgba(24,118,210,.12);color:#125ea8;margin-bottom:16px}h1{font-size:38px;font-weight:700;letter-spacing:-.02em;margin-bottom:12px}p.lead{font-size:17px;color:#435772;max-width:680px;line-height:1.55;margin-bottom:30px}.grid{display:grid;grid-template-columns:repeat(3,1fr);gap:18px}.card{background:rgba(255,255,255,.82);border:1px solid rgba(110,162,218,.32);border-radius:12px;padding:20px;box-shadow:0 8px 24px rgba(18,52,96,.06)}.card h3{font-size:15px;margin-bottom:6px;color:#0e4a84}.card p{font-size:13.5px;color:#526782;line-height:1.45}"
    specs = [
        ("overview.html", "", "COSMIC Aerospace — Evolved Aero", "Alternate-Universe Windows 8", "COSMIC Aerospace", "Native Wayland Aero Glass compositor shaders, full-width 40px glass taskbar, grouped live previews, and Win7-faithful chrome for COSMIC Desktop.", (("Real-Time Glass Shaders", "Dual-pass Kawase blur with live reflection translation, specular borders, and active corner glow."), ("Full-Width 40px Taskbar", "300ms Start orb hover crossfade, grouped live previews, and native Jump Lists."), ("Start Menu v2", "Live Wayland xdg_popup resizing, draggable sidebar divider, and instant keyboard search."))),
        ("shaders.html", "", "Glass Shaders — Architecture", "Compositor Pipeline", "Live Aero Glass Architecture", "Hardware-accelerated blur, reflection parallax translation, and active/unfocused frame corner glow.", ()),
        ("benchmarks.html", "", "Wayland — 60fps Glass", "Performance", "Zero-Copy Wayland Glass", "Smooth 60fps window dragging and live thumbnail previews directly on cosmic-comp.", ()),
        ("design.html", "body{background:linear-gradient(145deg,#eaf4ff 0%,#ddeeff 100%)}", "Design System — Aerospace", "Visual Spec", "Aerospace Glass Tokens", "8px translucent L/R/B borders, flush-top PNG caption buttons, and subtle white tab underglow.", (("Active Tint", "Hue 210° · Sat 54% · Intensity 107"), ("Specular Rim", "1px crisp inner highlight + outer hairline"), ("Drop Shadows", "Authentic Win7 popup &amp; menu elevation"))),
        ("release.html", "body{background:linear-gradient(145deg,#f2eefc 0%,#e7f1fd 100%)}", "Release Notes — Aerospace", "Release e146014", "What's New in COSMIC Aerospace", "Grouped taskbar previews, Win7 popup drop shadows, compact tray widgets, and Start Menu v2 live resizing.", (("Start Menu v2", "Cinnamon-style Aero Start with live corner &amp; pane resize."), ("Taskbar Previews", "Multi-window thumbnail strip with Aero Peek &amp; drop shadows."), ("Compact Tray", "20% tighter applet width matching Win7 tray density."))),
    ]
    paths = []
    for fn, ex, title, badge, h1, lead, cards in specs:
        p = os.path.join(pages, fn); g = "".join(f"<div class='card'><h3>{t}</h3><p>{d}</p></div>" for t, d in cards)
        open(p, "w").write(f"<!doctype html><html><head><title>{title}</title><style>{css}{ex}</style></head><body><span class='badge'>{badge}</span><h1>{h1}</h1><p class='lead'>{lead}</p>{f'<div class=grid>{g}</div>' if g else ''}</body></html>"); paths.append(p)
    prof = os.path.join(work_dir, "brave-profile"); os.makedirs(os.path.join(prof, "Default"), exist_ok=True)
    open(os.path.join(prof, "Default", "Preferences"), "w").write('{"browser":{"custom_chrome_frame":true,"theme":{"color_scheme2":1}},"extensions":{"theme":{"use_system":true,"system_theme":1}},"brave":{"new_tab_page":{"show_background_image":false}}}')
    base = [BRAVE, f"--user-data-dir={prof}", "--ozone-platform=wayland", "--gtk-version=3", "--no-first-run", "--no-default-browser-check", "--disable-sync", "--new-window"]
    procs = []
    for args, wait in [(["--window-size=1040,660", *(f"file://{p}" for p in paths[:3])], 3.5), (["--window-size=940,600", f"file://{paths[3]}"], 2.2), (["--window-size=940,600", f"file://{paths[4]}"], 3.5)]:
        procs.append(subprocess.Popen(base + args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)); time.sleep(wait)
    return procs

def kill_procs(procs):
    for p in procs:
        try: os.killpg(os.getpgid(p.pid), signal.SIGTERM)
        except Exception: pass

def run_beat234(ptr: Pointer, out_dir: str):
    ptr.move_to(480, 860, 0.25); time.sleep(0.3)
    with Recorder(os.path.join(out_dir, "beat2_grouped_browsers.mp4")):
        time.sleep(0.40); ptr.move_to(274, 1060, 0.75, -20); time.sleep(1.30)
        for x, d, arc in [(145, 0.60, -15), (355, 0.55, 0), (565, 0.55, 0)]: ptr.move_to(x, 950, d, arc); time.sleep(0.70)
        ptr.move_to(145, 950, 0.55); time.sleep(0.25); ptr.click(1); time.sleep(0.70); ptr.move_to(274, 1060, 0.55, 15); time.sleep(0.20)
        ptr.drag_to(125, 1060, 1.20); time.sleep(0.40); ptr.drag_to(274, 1060, 1.20); time.sleep(0.35); ptr.move_to(520, 860, 0.55, -20); time.sleep(0.30)
    print("DONE BEAT 2", flush=True)
    ptr.move_to(720, 206, 0.25); time.sleep(0.3)
    with Recorder(os.path.join(out_dir, "beat3_aero_shimmer.mp4")):
        time.sleep(0.40)
        for x in (560, 780, 980, 1180): ptr.move_to(x, 206, 0.50); time.sleep(0.28)
        ptr.mousedown(1); time.sleep(0.08)
        for x, y, d, arc in [(1420, 140, 1.30, -30), (1460, 320, 1.20, 25), (980, 360, 1.40, 35), (920, 170, 1.30, -25), (1160, 200, 1.05, 15)]: ptr.move_to(x, y, d, arc)
        time.sleep(0.10); ptr.mouseup(1); time.sleep(0.35); ptr.move_to(1410, 200, 0.60); time.sleep(0.50)
    print("DONE BEAT 3", flush=True)
    ptr.move_to(450, 900, 0.25); time.sleep(0.3)
    with Recorder(os.path.join(out_dir, "beat4_jumplist_tray.mp4")):
        time.sleep(0.35); ptr.move_to(274, 1060, 0.65, -20); time.sleep(0.20); ptr.click(3); time.sleep(1.05)
        ptr.move_to(274, 985, 0.50); time.sleep(0.60); ptr.move_to(274, 955, 0.45); time.sleep(0.70); ptr.move_to(520, 900, 0.45, -15); ptr.click(1); time.sleep(0.35)
        ptr.move_to(1865, 1060, 1.15, -35); time.sleep(0.20); ptr.click(1); time.sleep(1.75); ptr.move_to(1811, 1060, 0.50); time.sleep(0.18); ptr.click(1); time.sleep(1.65)
        ptr.move_to(1500, 880, 0.50, -20); ptr.click(1); time.sleep(0.30)
    print("DONE BEAT 4", flush=True)

def run_beat5(ptr: Pointer, out_file: str, grow_to=(860, 420), back_to=(785, 480), search_x=440):
    with Recorder(out_file):
        time.sleep(0.35); ptr.move_to(28, 1060, 0.65, -20); time.sleep(0.25); ptr.click(1); time.sleep(1.15)
        ptr.move_to(693, 555, 0.80, -25); time.sleep(0.35); ptr.mousedown(1); time.sleep(0.10); ptr.move_to(*grow_to, 1.35); time.sleep(0.45); ptr.move_to(*back_to, 0.95); time.sleep(0.10); ptr.mouseup(1); time.sleep(0.55)
        ptr.move_to(196, 750, 0.80, 20); time.sleep(0.40); ptr.mousedown(1); time.sleep(0.10); ptr.move_to(272, 750, 1.10); time.sleep(0.45); ptr.move_to(215, 750, 0.85); time.sleep(0.10); ptr.mouseup(1); time.sleep(0.50)
        ptr.move_to(search_x, 1008, 0.65, -15); time.sleep(0.20); ptr.click(1); time.sleep(0.25); ptr.type_text("terminal", 0.095); time.sleep(1.15); ptr.key("Return"); time.sleep(2.35)
    print("DONE BEAT 5", flush=True)
