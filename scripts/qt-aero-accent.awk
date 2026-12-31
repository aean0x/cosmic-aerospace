# aerospace-qt-accent: render the Qt palette + global QSS from the live COSMIC Theme v2.
# usage: aerospace-qt-accent <accent-file> <light|dark> <qss-template> <out-palette> <out-qss> [<global-qss-template>]
# Reads live accent, background, and primary containers from CosmicTheme.{Light,Dark}/v2/
# so neutral surfaces, text, and accent-bearing states all follow the live COSMIC theme.
BEGIN {
  mode = ARGV[2];
  theme_dir = ARGV[1];
  sub(/\/[^\/]+$/, "", theme_dir);
  # Reference accent that qt-aero-scrollbars.qss was authored against (#3c7fb1 light, #63d0df upstream dark).
  if (mode == "dark") { split3("63d0df", R0); } else { split3("3c7fb1", R0); }
  accent = read_ron_field(ARGV[1], "base");
  if (accent == "") accent = (mode == "dark") ? "63d0df" : "3c7fb1";
  bg_hex = read_ron_field(theme_dir "/background", "base");
  bg_on = read_ron_field(theme_dir "/background", "on");
  prim_hex = read_ron_field(theme_dir "/primary", "base");
  btn_hex = read_ron_field(theme_dir "/button", "base");
  if (bg_hex == "") bg_hex = (mode == "dark") ? "1b1b1b" : "f0f0f0";
  if (bg_on == "") bg_on = (mode == "dark") ? "e4e4e4" : "000000";
  if (prim_hex == "") prim_hex = (mode == "dark") ? "272727" : "ffffff";
  if (btn_hex == "") btn_hex = (mode == "dark") ? "2e2e2e" : "ebebeb";
  split3(tolower(accent), A);
  split3(tolower(bg_hex), BG);
  split3(tolower(bg_on), FG);
  split3(tolower(prim_hex), PR);
  split3(tolower(btn_hex), BT);
  rgb2hsv(R0[1], R0[2], R0[3], H0);
  h0 = H0[1]; s0 = H0[2];
  rgb2hsv(A[1], A[2], A[3], HA);
  ha = HA[1]; sa = HA[2];
  build_palette(ARGV[4]);
  render_qss(ARGV[3], ARGV[5]);
  if (ARGC > 6) render_global(ARGV[6], ARGV[5]);
  exit 0;
}
function read_ron_field(path, key,   line, pat, val, in_comp) {
  val = ""; in_comp = 0;
  pat = "^[[:space:]]*" key ":[[:space:]]*\"#";
  while ((getline line < path) > 0) {
    if (line ~ /component:[[:space:]]*\(/) { in_comp = 1; continue; }
    if (in_comp) { if (line ~ /\)/) in_comp = 0; continue; }
    if (line ~ pat) {
      match(line, /#[0-9A-Fa-f]{6}/);
      if (RSTART > 0) { val = substr(line, RSTART + 1, 6); break; }
    }
  }
  close(path);
  return val;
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
# Map one authored accent-family colour onto the live accent (hue within 32 deg, chroma >= 0.06).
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
function mix2(a1, a2, a3, b1, b2, b3, k) { return d2hex(a1 * (1 - k) + b1 * k) d2hex(a2 * (1 - k) + b2 * k) d2hex(a3 * (1 - k) + b3 * k); }
function over(a, br, bgc, bb,   r, g, b) { r = A[1] * a + br * (1 - a); g = A[2] * a + bgc * (1 - a); b = A[3] * a + bb * (1 - a); return d2hex(r) d2hex(g) d2hex(b); }
function lum() { return (0.2126 * A[1] + 0.7152 * A[2] + 0.0722 * A[3]) / 255; }

function build_palette(out,   win, alt, base, btn, hl, hlt, hli, link, tip, dis, winT, btnT) {
  win = tolower(bg_hex);
  base = tolower(prim_hex);
  winT = tolower(bg_on);
  btnT = winT;
  dis = mix2(BG[1], BG[2], BG[3], FG[1], FG[2], FG[3], 0.49);
  if (mode == "dark") {
    btn = mix2(BG[1], BG[2], BG[3], FG[1], FG[2], FG[3], 0.14);
    alt = mix2(BG[1], BG[2], BG[3], PR[1], PR[2], PR[3], 0.50);
    hl = over(0.40, PR[1], PR[2], PR[3]); hli = over(0.22, PR[1], PR[2], PR[3]);
    hlt = (lum() > 0.6) ? "000000" : "ffffff";
    link = tolower(accent); tip = tolower(prim_hex);
    printf "# COSMIC Aerospace QPalette for qt5ct / qt6ct (dark), live from CosmicTheme.Dark (#%s)\n", tolower(accent) > out;
    print "[ColorScheme]" > out;
    printf "active_colors=#ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s\n", winT, btn, "5a5a5a", "4a4a4a", "1a1a1a", "2a2a2a", winT, "ffffff", btnT, base, win, "000000", hl, hlt, link, link, alt, "000000", tip, winT, dis > out;
    printf "disabled_colors=#ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s\n", dis, btn, "5a5a5a", "4a4a4a", "1a1a1a", "2a2a2a", dis, "ffffff", dis, base, win, "000000", hli, dis, link, link, alt, "000000", tip, dis, dis > out;
    printf "inactive_colors=#ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s\n", winT, btn, "5a5a5a", "4a4a4a", "1a1a1a", "2a2a2a", winT, "ffffff", btnT, base, win, "000000", hli, winT, link, link, alt, "000000", tip, winT, dis > out;
  } else {
    alt = mix2(PR[1], PR[2], PR[3], BG[1], BG[2], BG[3], 0.50);
    hl = over(0.23, PR[1], PR[2], PR[3]); hli = over(0.12, PR[1], PR[2], PR[3]);
    link = remap("0066cc");
    printf "# COSMIC Aerospace QPalette for qt5ct / qt6ct (light), live from CosmicTheme.Light (#%s)\n", tolower(accent) > out;
    print "[ColorScheme]" > out;
    printf "active_colors=#ff%s, #ff%s, #ff%s, #fff2f2f2, #ff8e8f8f, #ffcfcfcf, #ff%s, #ff%s, #ff222222, #ff%s, #ff%s, #ff697785, #ff%s, #ff%s, #ff%s, #ff800080, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s\n", winT, tolower(btn_hex), base, winT, base, base, win, hl, winT, link, alt, winT, alt, winT, dis > out;
    printf "disabled_colors=#ff%s, #fff4f4f4, #ff%s, #fff2f2f2, #ffadb2b5, #ffcfcfcf, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s, #ff8e8f8f, #ff%s, #ff%s, #ff%s, #ff9980b8, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s\n", dis, base, dis, base, dis, win, win, hli, dis, link, alt, winT, win, dis, dis > out;
    printf "inactive_colors=#ff%s, #ff%s, #ff%s, #fff2f2f2, #ff8e8f8f, #ffcfcfcf, #ff%s, #ff%s, #ff222222, #ff%s, #ff%s, #ff697785, #ff%s, #ff%s, #ff%s, #ff800080, #ff%s, #ff%s, #ff%s, #ff%s, #ff%s\n", winT, tolower(btn_hex), base, winT, base, base, win, hli, winT, link, alt, winT, alt, winT, dis > out;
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

# Global homogenous block: resolve @AERO_*@ tokens from live CosmicTheme/v2 neutrals and accent.
function rgba(hex, a,   c) { split3(hex, c); return sprintf("rgba(%d, %d, %d, %.2f)", c[1], c[2], c[3], a); }
function render_global(tpl, out,   line, t, k, mist, side, canvas, alt, status, acc) {
  acc = tolower(accent);
  canvas = tolower(prim_hex);
  alt = mix2(PR[1], PR[2], PR[3], BG[1], BG[2], BG[3], 0.50);
  if (mode == "dark") {
    mist = mixc(BG[1], BG[2], BG[3], 0.10); side = mixc(BG[1], BG[2], BG[3], 0.10); status = mixc(BG[1], BG[2], BG[3], 0.08);
    t["AERO_SPECULAR"] = "rgba(255, 255, 255, 0.16)";
    t["AERO_LINE"] = rgba(tolower(bg_on), 0.16);
    t["AERO_LINE_SOFT"] = rgba(tolower(bg_on), 0.12);
    t["AERO_HOVER"] = rgba(acc, 0.15); t["AERO_SELECTED"] = rgba(acc, 0.27); t["AERO_SELECTED_INACTIVE"] = rgba(acc, 0.16);
    t["AERO_HOVER_BORDER"] = rgba(acc, 0.29); t["AERO_SELECTED_BORDER"] = rgba(acc, 0.49);
    t["AERO_GLOSS"] = "rgba(255, 255, 255, 0.17)";
    t["AERO_TEXT"] = "#" tolower(bg_on); t["AERO_TEXT_SELECTION"] = "#" over(0.55, PR[1], PR[2], PR[3]); t["AERO_TEXT_SELECTION_FG"] = (lum() > 0.6) ? "#000000" : "#ffffff";
  } else {
    mist = mixc(BG[1], BG[2], BG[3], 0.07); side = mixc(BG[1], BG[2], BG[3], 0.09); status = mixc(BG[1], BG[2], BG[3], 0.07);
    t["AERO_SPECULAR"] = "rgba(255, 255, 255, 0.90)";
    t["AERO_LINE"] = rgba(tolower(bg_on), 0.14);
    t["AERO_LINE_SOFT"] = rgba(tolower(bg_on), 0.10);
    t["AERO_HOVER"] = rgba(acc, 0.13); t["AERO_SELECTED"] = rgba(acc, 0.23); t["AERO_SELECTED_INACTIVE"] = rgba(acc, 0.12);
    t["AERO_HOVER_BORDER"] = rgba(acc, 0.27); t["AERO_SELECTED_BORDER"] = rgba(acc, 0.44);
    t["AERO_GLOSS"] = "rgba(255, 255, 255, 0.72)";
    t["AERO_TEXT"] = "#" tolower(bg_on); t["AERO_TEXT_SELECTION"] = "#" acc; t["AERO_TEXT_SELECTION_FG"] = (lum() > 0.6) ? "#000000" : "#ffffff";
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
