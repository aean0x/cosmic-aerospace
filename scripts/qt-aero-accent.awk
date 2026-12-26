# aerospace-qt-accent: render the Qt palette + global QSS from the live COSMIC accent.
# usage: aerospace-qt-accent <accent-file> <light|dark> <qss-template> <out-palette> <out-qss> [<global-qss-template>]
# QSS has no mix()/alpha(), so every accent-derived colour of the Win7 Aero Qt grammar is
# re-expressed relative to the reference accent it was authored against (#3c7fb1 light,
# #3aa0ff dark) and rebuilt from the live accent. Neutral greys and the green progress
# fill are left alone. Output is byte-identical to the authored grammar at the reference accent.
BEGIN {
  mode = ARGV[2];
  if (mode == "dark") { split3("3aa0ff", R0); } else { split3("3c7fb1", R0); }
  accent = "";
  while ((getline line < ARGV[1]) > 0) {
    if (line ~ /^[[:space:]]*base:[[:space:]]*"#/) { match(line, /#[0-9A-Fa-f]{6}/); accent = substr(line, RSTART + 1, 6); break; }
  }
  if (accent == "") accent = (mode == "dark") ? "3aa0ff" : "3c7fb1";
  split3(tolower(accent), A);
  rgb2hsv(R0[1], R0[2], R0[3], H0);
  h0 = H0[1]; s0 = H0[2];
  rgb2hsv(A[1], A[2], A[3], HA);
  ha = HA[1]; sa = HA[2];
  build_palette(ARGV[4]);
  render_qss(ARGV[3], ARGV[5]);
  if (ARGC > 6) render_global(ARGV[6], ARGV[5]);
  exit 0;
}
function split3(hex, out) { out[1] = hex2d(substr(hex, 1, 2)); out[2] = hex2d(substr(hex, 3, 2)); out[3] = hex2d(substr(hex, 5, 2)); }
function hex2d(h,   i, c, v, d) { v = 0; h = tolower(h); for (i = 1; i <= length(h); i++) { c = substr(h, i, 1); d = index("0123456789abcdef", c) - 1; v = v * 16 + d; } return v; }
function d2hex(v,   s, hi, lo) { v = int(v + 0.5); if (v < 0) v = 0; if (v > 255) v = 255; s = "0123456789abcdef"; hi = int(v / 16); lo = v % 16; return substr(s, hi + 1, 1) substr(s, lo + 1, 1); }
function rgb2hsv(r, g, b, out,   mx, mn, d) {
  r /= 255; g /= 255; b /= 255;
  mx = r; if (g > mx) mx = g; if (b > mx) mx = b;
  mn = r; if (g < mn) mn = g; if (b < mn) mn = b;
  d = mx - mn; out[3] = mx; out[2] = (mx == 0) ? 0 : d / mx;
  if (d == 0) out[1] = 0;
  else if (mx == r) out[1] = 60 * (((g - b) / d) % 6);
  else if (mx == g) out[1] = 60 * ((b - r) / d + 2);
  else out[1] = 60 * ((r - g) / d + 4);
  if (out[1] < 0) out[1] += 360;
}
function hsv2rgb(h, s, v, out,   c, x, m, hp, r, g, b) {
  while (h < 0) h += 360; while (h >= 360) h -= 360;
  c = v * s; hp = h / 60; x = c * (1 - (((hp % 2) - 1) < 0 ? 1 - ((hp % 2) - 1) : ((hp % 2) - 1))); m = v - c;
  if (hp < 1) { r = c; g = x; b = 0 } else if (hp < 2) { r = x; g = c; b = 0 } else if (hp < 3) { r = 0; g = c; b = x }
  else if (hp < 4) { r = 0; g = x; b = c } else if (hp < 5) { r = x; g = 0; b = c } else { r = c; g = 0; b = x }
  out[1] = (r + m) * 255; out[2] = (g + m) * 255; out[3] = (b + m) * 255;
}
function hdiff(h, ref,   d) { d = h - ref; while (d > 180) d -= 360; while (d < -180) d += 360; return d < 0 ? -d : d; }
# Map one authored colour onto the live accent. Only colours in the reference accent's hue
# family (within 32 degrees) that carry visible chroma are accent-derived.
function remap(hex,   c, hsv, o, s, dh) {
  split3(tolower(hex), c);
  rgb2hsv(c[1], c[2], c[3], hsv);
  if (hsv[2] < 0.06 || hdiff(hsv[1], h0) > 32) return tolower(hex);
  s = (s0 > 0) ? hsv[2] * sa / s0 : hsv[2]; if (s > 1) s = 1;
  dh = hsv[1] - h0;
  hsv2rgb(ha + dh, s, hsv[3], o);
  return d2hex(o[1]) d2hex(o[2]) d2hex(o[3]);
}
function mixc(n1, n2, n3, k,   r, g, b) { r = n1 * (1 - k) + A[1] * k; g = n2 * (1 - k) + A[2] * k; b = n3 * (1 - k) + A[3] * k; return d2hex(r) d2hex(g) d2hex(b); }
function over(a, br, bgc, bb,   r, g, b) { r = A[1] * a + br * (1 - a); g = A[2] * a + bgc * (1 - a); b = A[3] * a + bb * (1 - a); return d2hex(r) d2hex(g) d2hex(b); }
function lum() { return (0.2126 * A[1] + 0.7152 * A[2] + 0.0722 * A[3]) / 255; }

function build_palette(out,   win, alt, base, btn, hl, hlt, hli, link, tip, dis, winT, txt, btnT) {
  if (mode == "dark") {
    win = mixc(32, 32, 32, 0.10); btn = mixc(45, 45, 45, 0.10); base = mixc(25, 25, 25, 0.04); alt = mixc(38, 38, 38, 0.08);
    hl = over(0.40, 25, 25, 25); hli = over(0.22, 25, 25, 25); hlt = "ffffff";
    winT = "f1f1f1"; txt = "f1f1f1"; btnT = "f1f1f1"; link = remap("72c2ff"); tip = "2b2b2b"; dis = "838383";
    printf "# Windows 7 Aero homogenous QPalette for qt5ct / qt6ct (dark), generated from the live COSMIC accent #%s\n", tolower(accent) > out;
    print "[ColorScheme]" > out;
    printf "active_colors=#ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s\n", winT, btn, "5a5a5a", "4a4a4a", "1a1a1a", "2a2a2a", winT, "ffffff", btnT, base, win, "000000", hl, hlt, link, link, alt, "000000", tip, winT, "9a9a9a" > out;
    printf "disabled_colors=#ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s\n", dis, btn, "5a5a5a", "4a4a4a", "1a1a1a", "2a2a2a", dis, "ffffff", dis, base, win, "000000", hli, dis, link, link, alt, "000000", tip, dis, "9a9a9a" > out;
    printf "inactive_colors=#ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s\n", winT, btn, "5a5a5a", "4a4a4a", "1a1a1a", "2a2a2a", winT, "ffffff", btnT, base, win, "000000", hli, winT, link, link, alt, "000000", tip, winT, "9a9a9a" > out;
  } else {
    win = mixc(240, 240, 240, 0.04); alt = mixc(241, 244, 250, 0.07); base = mixc(255, 255, 255, 0.015);
    hl = over(0.23, 255, 255, 255); hli = over(0.12, 255, 255, 255);
    link = remap("0066cc");
    printf "# Windows 7 Aero homogenous QPalette for qt5ct / qt6ct (light), generated from the live COSMIC accent #%s\n", tolower(accent) > out;
    print "[ColorScheme]" > out;
    printf "active_colors=#ff000000, #ffebebeb, #ffffffff, #fff2f2f2, #ff8e8f8f, #ffcfcfcf, #ff000000, #ffffffff, #ff222222, #ff%s, #ff%s, #ff697785, #ff%s, #ff000000, #ff%s, #ff800080, #ff%s, #ff000000, #fff5f5f5, #ff000000, #ff838383\n", base, win, hl, link, alt > out;
    printf "disabled_colors=#ff838383, #fff4f4f4, #ffffffff, #fff2f2f2, #ffadb2b5, #ffcfcfcf, #ff838383, #ffffffff, #ff838383, #fff0f0f0, #ff%s, #ff8e8f8f, #ff%s, #ff838383, #ff%s, #ff9980b8, #ff%s, #ff000000, #fff0f0f0, #ff838383, #ff838383\n", win, hli, link, alt > out;
    printf "inactive_colors=#ff000000, #ffebebeb, #ffffffff, #fff2f2f2, #ff8e8f8f, #ffcfcfcf, #ff000000, #ffffffff, #ff222222, #ff%s, #ff%s, #ff697785, #ff%s, #ff000000, #ff%s, #ff800080, #ff%s, #ff000000, #fff5f5f5, #ff000000, #ff838383\n", base, win, hli, link, alt > out;
  }
  close(out);
}

function render_qss(tpl, out,   line, res, s, hex) {
  while ((getline line < tpl) > 0) {
    res = ""; s = line;
    while (match(s, /#[0-9A-Fa-f]{6}/)) {
      hex = substr(s, RSTART + 1, 6);
      res = res substr(s, 1, RSTART - 1) "#" remap(hex);
      s = substr(s, RSTART + RLENGTH);
    }
    print res s > out;
  }
  close(tpl);
  close(out);
}

# Global homogenous block: resolve @AERO_*@ tokens from the live accent.
function rgba(hex, a,   c) { split3(hex, c); return sprintf("rgba(%d, %d, %d, %.2f)", c[1], c[2], c[3], a); }
function overhex(hex, a, br, bgc, bb,   c, r, g, b) { split3(hex, c); r = c[1] * a + br * (1 - a); g = c[2] * a + bgc * (1 - a); b = c[3] * a + bb * (1 - a); return d2hex(r) d2hex(g) d2hex(b); }
function render_global(tpl, out,   line, t, v, k, mist, side, canvas, alt, status, acc) {
  acc = tolower(accent);
  if (mode == "dark") {
    mist = mixc(32, 32, 32, 0.10); side = mixc(25, 25, 25, 0.10); canvas = mixc(25, 25, 25, 0.04);
    alt = mixc(32, 32, 32, 0.06); status = mixc(25, 25, 25, 0.08);
    t["AERO_SPECULAR"] = "rgba(255, 255, 255, 0.16)";
    t["AERO_LINE"] = rgba(mixc3(acc, 0, 0, 0, 0.35), 0.70);
    t["AERO_LINE_SOFT"] = rgba(mixc3(acc, 0, 0, 0, 0.35), 0.55);
    t["AERO_HOVER"] = rgba(acc, 0.15); t["AERO_SELECTED"] = rgba(acc, 0.27); t["AERO_SELECTED_INACTIVE"] = rgba(acc, 0.16);
    t["AERO_HOVER_BORDER"] = rgba(acc, 0.29); t["AERO_SELECTED_BORDER"] = rgba(acc, 0.49);
    t["AERO_GLOSS"] = "rgba(255, 255, 255, 0.17)";
    t["AERO_TEXT"] = "#f1f1f1"; t["AERO_TEXT_SELECTION"] = "#" over(0.55, 25, 25, 25); t["AERO_TEXT_SELECTION_FG"] = "#ffffff";
  } else {
    mist = mixc(251, 252, 253, 0.07); side = mixc(248, 250, 251, 0.09); canvas = mixc(255, 255, 255, 0.015);
    alt = mixc(247, 247, 247, 0.03); status = mixc(248, 250, 251, 0.07);
    t["AERO_SPECULAR"] = "rgba(255, 255, 255, 0.90)";
    t["AERO_LINE"] = rgba(mixc3(acc, 255, 255, 255, 0.55), 0.55);
    t["AERO_LINE_SOFT"] = rgba(mixc3(acc, 255, 255, 255, 0.55), 0.45);
    t["AERO_HOVER"] = rgba(acc, 0.13); t["AERO_SELECTED"] = rgba(acc, 0.23); t["AERO_SELECTED_INACTIVE"] = rgba(acc, 0.12);
    t["AERO_HOVER_BORDER"] = rgba(acc, 0.27); t["AERO_SELECTED_BORDER"] = rgba(acc, 0.44);
    t["AERO_GLOSS"] = "rgba(255, 255, 255, 0.72)";
    t["AERO_TEXT"] = "#000000"; t["AERO_TEXT_SELECTION"] = "#" acc; t["AERO_TEXT_SELECTION_FG"] = (lum() > 0.6) ? "#000000" : "#ffffff";
  }
  t["AERO_MIST"] = "#" mist; t["AERO_SIDEBAR"] = "#" side; t["AERO_CANVAS"] = "#" canvas;
  t["AERO_ALT"] = "#" alt; t["AERO_STATUS"] = "#" status; t["AERO_ACCENT_LINE"] = rgba(acc, 0.55);
  print "" >> out;
  while ((getline line < tpl) > 0) {
    for (k in t) gsub("@" k "@", t[k], line);
    print line > out;
  }
  close(tpl); close(out);
}
# mix accent toward a neutral by k (fraction of the neutral)
function mixc3(hex, n1, n2, n3, k,   c) { split3(hex, c); return d2hex(c[1] * (1 - k) + n1 * k) d2hex(c[2] * (1 - k) + n2 * k) d2hex(c[3] * (1 - k) + n3 * k); }
