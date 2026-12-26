#!/usr/bin/env python3
"""Synthetic-image unit tests for glass_seam_verify.py (stdlib unittest + Pillow)."""
from __future__ import annotations

import os
import sys
import tempfile
import time
import unittest

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glass_seam_verify as g  # noqa: E402

W, H = 900, 600
X0, Y0, X1, Y1 = 120, 70, 780, 480
WALL = (62, 64, 70)
STROKE = (28, 30, 34)
BEVEL = (225, 228, 232)
GLASS = (90, 128, 163)
TASK = (38, 100, 143)
TB_TOP = 560


def synth(seam=False, shadow=False, opaque=False, stray=False, glow=None, cutoff=False):
    im = np.zeros((H, W, 3), dtype=np.uint8)
    im[:, :] = WALL
    # window body
    im[Y0:Y1 + 1, X0:X1 + 1] = GLASS
    im[Y0 + 30:Y1 - 7, X0 + 8:X1 - 7] = (236, 238, 242)      # client content
    im[Y0, X0:X1 + 1] = STROKE
    im[Y1, X0:X1 + 1] = STROKE
    im[Y0:Y1 + 1, X0] = STROKE
    im[Y0:Y1 + 1, X1] = STROKE
    im[Y0 + 1, X0 + 1:X1] = BEVEL
    im[Y1 - 1, X0 + 1:X1] = BEVEL
    im[Y0 + 1:Y1, X0 + 1] = BEVEL
    im[Y0 + 1:Y1, X1 - 1] = BEVEL
    if opaque:
        im[Y0 + 2:Y0 + 30, X0 + 8:X1 - 7] = (238, 243, 248)
    if seam:
        im[Y0 + 2:Y0 + 30, X0 + 7] = (68, 98, 125)
        im[Y0 + 2:Y0 + 30, X1 - 7] = (61, 88, 113)
    if shadow:
        im[Y0 - 1, X0 + 6:X1 - 5] = (50, 52, 56)
    if stray:
        im[Y0 + 22:Y0 + 28, X1 - 112] = (200, 210, 220)
        im[Y0 + 22:Y0 + 28, X1 - 84] = (200, 210, 220)
    if cutoff:
        for i, x in enumerate(range(X1 - 12, X1 - 1)):
            f = i / 11.0
            im[Y0 + 21:Y0 + 28, x] = tuple(int(round(c - 22 * f)) for c in GLASS)
    if glow is not None:
        # hovered caption glow illuminating the top border row above the close button
        im[Y0, X1 - 50:X1 - 12] = glow
    # superbar
    im[TB_TOP:H, :] = TASK
    im[TB_TOP, :] = BEVEL
    im[TB_TOP - 1, :] = STROKE
    return im


def run(img, checks, **kw):
    fr = g.detect_frame(img, kw.get("bbox"))
    out = {}
    if "seam" in checks:
        out["seam"] = g.check_seam(img, fr)
    if "taskbar-parity" in checks:
        out["taskbar-parity"] = g.check_taskbar(img, fr)
    if "caption-glow" in checks:
        out["caption-glow"] = g.check_caption(img, fr, kw.get("state", "idle"), None)
    return fr, out


class GeometryTests(unittest.TestCase):
    def test_detects_outer_corners(self):
        fr = g.detect_frame(synth().astype(np.float64))
        self.assertEqual((fr["x0"], fr["y0"], fr["x1"]), (X0, Y0, X1))
        self.assertTrue(fr["left_found"] and fr["right_found"])

    def test_bbox_override(self):
        fr = g.detect_frame(synth().astype(np.float64), (X0, Y0, X1, Y1))
        self.assertEqual(fr["source"], "bbox")
        self.assertEqual((fr["x0"], fr["y0"], fr["x1"]), (X0, Y0, X1))


class SeamTests(unittest.TestCase):
    def test_clean_frame_passes(self):
        _, out = run(synth().astype(np.float64), ["seam"])
        self.assertEqual(out["seam"]["status"], "pass", out["seam"]["findings"])

    def test_one_px_seam_fails_at_offset_7(self):
        _, out = run(synth(seam=True).astype(np.float64), ["seam"])
        self.assertEqual(out["seam"]["status"], "fail")
        text = " ".join(out["seam"]["findings"])
        self.assertIn("offset +7 from x0", text)
        self.assertIn("offset -7 from x1", text)

    def test_outer_shadow_fails(self):
        _, out = run(synth(shadow=True).astype(np.float64), ["seam"])
        self.assertEqual(out["seam"]["status"], "fail")
        self.assertTrue(any("outer shadow" in f for f in out["seam"]["findings"]), out["seam"]["findings"])

    def test_opaque_titlebar_tone_fails(self):
        _, out = run(synth(opaque=True).astype(np.float64), ["seam"])
        self.assertEqual(out["seam"]["status"], "fail")
        self.assertTrue(any("tone mismatch" in f for f in out["seam"]["findings"]), out["seam"]["findings"])

    def test_glow_cutoff_kink_fails(self):
        _, out = run(synth(cutoff=True).astype(np.float64), ["seam"])
        self.assertEqual(out["seam"]["status"], "fail")
        self.assertTrue(any("kink" in f for f in out["seam"]["findings"]), out["seam"]["findings"])


class TaskbarTests(unittest.TestCase):
    def test_matching_glass_passes(self):
        _, out = run(synth().astype(np.float64), ["taskbar-parity"])
        self.assertEqual(out["taskbar-parity"]["status"], "pass", out["taskbar-parity"])

    def test_opaque_titlebar_fails(self):
        _, out = run(synth(opaque=True).astype(np.float64), ["taskbar-parity"])
        self.assertEqual(out["taskbar-parity"]["status"], "fail")


class CaptionTests(unittest.TestCase):
    def test_idle_clean_passes(self):
        _, out = run(synth().astype(np.float64), ["caption-glow"], state="idle")
        self.assertEqual(out["caption-glow"]["status"], "pass", out["caption-glow"]["findings"])

    def test_idle_stray_box_fails(self):
        _, out = run(synth(stray=True).astype(np.float64), ["caption-glow"], state="idle")
        self.assertEqual(out["caption-glow"]["status"], "fail")

    def test_hover_glow_over_border_passes(self):
        _, out = run(synth(glow=(203, 112, 91)).astype(np.float64), ["caption-glow"], state="hover")
        self.assertEqual(out["caption-glow"]["status"], "pass", out["caption-glow"])

    def test_hover_without_border_illumination_fails(self):
        _, out = run(synth().astype(np.float64), ["caption-glow"], state="hover")
        self.assertEqual(out["caption-glow"]["status"], "fail")


class FreshnessTests(unittest.TestCase):
    def test_stale_capture_fails_and_fresh_passes(self):
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "cap.png")
            Image.fromarray(synth()).save(p)
            old = time.time() - 3600
            os.utime(p, (old, old))
            import subprocess
            script = os.path.join(os.path.dirname(os.path.abspath(__file__)), "glass_seam_verify.py")
            stale = subprocess.run([sys.executable, script, p, "--check", "freshness", "--min-mtime", str(time.time() - 60)], capture_output=True, text=True)
            self.assertEqual(stale.returncode, 1, stale.stdout + stale.stderr)
            fresh = subprocess.run([sys.executable, script, p, "--check", "freshness", "--min-mtime", str(old - 60)], capture_output=True, text=True)
            self.assertEqual(fresh.returncode, 0, fresh.stdout + fresh.stderr)



def synth_popup(kind="glass"):
    """Popup on wallpaper. kind: glass (Aero rim), flat (opaque fill), flat1px (1 px grey border)."""
    im = np.zeros((H, W, 3), dtype=np.uint8)
    im[:, :] = (20, 90, 170)
    px0, py0, px1, py1 = 520, 300, 860, 540
    if kind == "glass":
        im[py0:py1 + 1, px0:px1 + 1] = (30, 34, 52)
        im[py0 + 1:py1, px0 + 1:px1] = (200, 214, 228)          # specular highlight
        im[py0 + 2:py1 - 1, px0 + 2:px1 - 1] = (60, 90, 120)    # tinted glass rim band
        im[py0 + 9:py1 - 8, px0 + 9:px1 - 8] = (226, 230, 234)  # content
    else:
        im[py0:py1 + 1, px0:px1 + 1] = (236, 238, 242)
        if kind == "flat1px":
            im[py0, px0:px1 + 1] = (120, 120, 120)
            im[py1, px0:px1 + 1] = (120, 120, 120)
            im[py0:py1 + 1, px0] = (120, 120, 120)
            im[py0:py1 + 1, px1] = (120, 120, 120)
    im[TB_TOP:H, :] = TASK
    im[TB_TOP, :] = BEVEL
    im[TB_TOP - 1, :] = STROKE
    return im.astype(np.float64), (px0, py0, px1, py1)


class GlassBorderTests(unittest.TestCase):
    def test_detects_glass_popup(self):
        img, (px0, py0, px1, py1) = synth_popup("glass")
        fr = g.detect_border_frame(img)
        self.assertEqual((fr["x0"], fr["y0"], fr["x1"], fr["y1"]), (px0, py0, px1, py1))

    def test_glass_popup_passes_on_all_sides(self):
        img, _ = synth_popup("glass")
        res = g.check_glass_border(img, g.detect_border_frame(img))
        self.assertEqual(res["status"], "pass", res["findings"])
        self.assertEqual(res["sides_passed"], 4)

    def test_flat_opaque_popup_fails(self):
        img, _ = synth_popup("flat")
        res = g.check_glass_border(img, g.detect_border_frame(img))
        self.assertEqual(res["status"], "fail")
        self.assertEqual(res["sides_passed"], 0)
        self.assertTrue(all("no Aero glass border" in f for f in res["findings"]))

    def test_flat_popup_with_one_px_border_fails(self):
        img, _ = synth_popup("flat1px")
        res = g.check_glass_border(img, g.detect_border_frame(img))
        self.assertEqual(res["status"], "fail")
        self.assertEqual(res["sides_passed"], 0)

    def test_bbox_and_roi(self):
        img, box = synth_popup("glass")
        res = g.check_glass_border(img, g.detect_border_frame(img, bbox=box))
        self.assertEqual(res["status"], "pass", res["findings"])
        fr = g.detect_border_frame(img, roi=(480, 260, 420, 300))
        self.assertEqual((fr["x0"], fr["y0"], fr["x1"], fr["y1"]), box)
        flat, _ = synth_popup("flat")
        self.assertEqual(g.check_glass_border(flat, g.detect_border_frame(flat, roi=(480, 260, 420, 300)))["status"], "fail")

    def test_window_frame_passes(self):
        res = g.check_glass_border(synth().astype(np.float64), g.detect_border_frame(synth().astype(np.float64)))
        self.assertEqual(res["status"], "pass", res["findings"])

if __name__ == "__main__":
    unittest.main()
