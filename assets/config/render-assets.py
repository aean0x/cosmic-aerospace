#!/usr/bin/env python3
"""Render COSMIC Aerospace theme configs (COSMIC Theme v2, GTK 3/4, Qt QSS, Firefox, GTK2/KDE)."""
import argparse
import json
import math
import os
import sys

# --- COSMIC Theme v2 single source of truth (Light, upstream COSMIC Dark, and derived Builders) ---
COMP_KEYS = (
    "base", "hover", "pressed", "selected", "selected_text", "focus",
    "divider", "on", "disabled", "on_disabled", "border", "disabled_border",
)
PALETTE_KEYS = (
    "name", "bright_red", "bright_green", "bright_orange", "gray_1", "gray_2",
    "neutral_0", "neutral_1", "neutral_2", "neutral_3", "neutral_4", "neutral_5",
    "neutral_6", "neutral_7", "neutral_8", "neutral_9", "neutral_10",
    "accent_blue", "accent_indigo", "accent_purple", "accent_pink", "accent_red",
    "accent_orange", "accent_yellow", "accent_green", "accent_warm_grey",
    "ext_warm_grey", "ext_orange", "ext_yellow", "ext_blue", "ext_purple",
    "ext_pink", "ext_indigo",
)
ACCENT_PALETTE_INDICES = tuple(range(17, 26))  # accent_blue .. accent_warm_grey

_AERO_IDENTITY_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "aero-identity.json")
with open(_AERO_IDENTITY_PATH, encoding="utf-8") as _identity_file:
    _AERO_IDENTITY = json.load(_identity_file)

UI_FONT = _AERO_IDENTITY["fonts"]["ui"]
MONO_FONT = _AERO_IDENTITY["fonts"]["mono"]
THEME_ICON = _AERO_IDENTITY["themeNames"]["icon"]
THEME_CURSOR = _AERO_IDENTITY["themeNames"]["cursor"]

def _ron_block(pairs, indent="    "):
    return "(\n" + "".join(f"{indent}{k}: {v},\n" for k, v in pairs) + indent[:-4] + ")"

def _ron_str_block(keys, vals, indent="    "):
    return _ron_block([(k, f'"{v}"') for k, v in zip(keys, vals)], indent)

def _ron_container(base, comp, divider, on, small_widget):
    inner = _ron_str_block(COMP_KEYS, comp, "        ")
    return f'(\n    base: "{base}",\n    component: {inner},\n    divider: "{divider}",\n    on: "{on}",\n    small_widget: "{small_widget}",\n)'

def _font_ron(family):
    return f'(\n    family: "{family}",\n    weight: Normal,\n    stretch: Normal,\n    style: Normal,\n)'

# Exact reproduction of upstream cosmic-theme (libcosmic) ThemeBuilder::build() color math
# so Dark mode derives directly from upstream dark.ron with zero arbitrary overrides.
def _hex_to_rgba(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) / 255.0 for i in (0, 2, 4, 6))

def _rgba_to_hex(c):
    return "#" + "".join(f"{max(0, min(255, round(x * 255))):02X}" for x in c)

def _hex_to_rgb_csv(h):
    h = h.lstrip("#")
    return ",".join(str(int(h[i:i + 2], 16)) for i in (0, 2, 4))

def _with_alpha(c, a):
    return (c[0], c[1], c[2], a)

def _srgb_to_lin(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

def _lin_to_srgb(c):
    if c < 0.0:
        return -1.0
    return 12.92 * c if c <= 0.0031308 else 1.055 * (c ** (1.0 / 2.4)) - 0.055

def _srgb_to_oklch(r, g, b):
    rl, gl, bl = _srgb_to_lin(r), _srgb_to_lin(g), _srgb_to_lin(b)
    l = 0.4122214708 * rl + 0.5363325363 * gl + 0.0514459929 * bl
    m = 0.2119034982 * rl + 0.6806995451 * gl + 0.1073969566 * bl
    s = 0.0883024619 * rl + 0.2817188376 * gl + 0.6299787005 * bl
    l_, m_, s_ = math.cbrt(l), math.cbrt(m), math.cbrt(s)
    L = 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_
    a = 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_
    b_ = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_
    return L, math.hypot(a, b_), math.atan2(b_, a)

def _oklch_to_srgb_unclamped(L, C, H):
    a, b = C * math.cos(H), C * math.sin(H)
    l_ = L + 0.3963377774 * a + 0.2158037573 * b
    m_ = L - 0.1055613458 * a - 0.0638541728 * b
    s_ = L - 0.0894841775 * a - 1.2914855480 * b
    l, m, s = l_ ** 3, m_ ** 3, s_ ** 3
    return (
        _lin_to_srgb(+4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
        _lin_to_srgb(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
        _lin_to_srgb(-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s),
    )

def _oklch_to_srgba(L, C, H, alpha=1.0):
    r, g, b = _oklch_to_srgb_unclamped(L, C, H)
    if 0.0 <= r <= 1.0 and 0.0 <= g <= 1.0 and 0.0 <= b <= 1.0:
        return (r, g, b, alpha)
    lo, hi = 0.0, C
    for _ in range(64):
        mid = (lo + hi) * 0.5
        r, g, b = _oklch_to_srgb_unclamped(L, mid, H)
        if 0.0 <= r <= 1.0 and 0.0 <= g <= 1.0 and 0.0 <= b <= 1.0:
            lo = mid
        else:
            hi = mid
    r, g, b = _oklch_to_srgb_unclamped(L, lo, H)
    return (max(0.0, min(1.0, r)), max(0.0, min(1.0, g)), max(0.0, min(1.0, b)), alpha)

def _over(a, b):
    ar, ag, ab, aa = a
    br, bg, bb, ba = b
    oa = max(0.0, min(1.0, aa + ba * (1.0 - aa)))
    if oa == 0.0:
        return (0.0, 0.0, 0.0, 0.0)
    co = lambda ac, bc: max(0.0, min(1.0, ac * aa + bc * ba * (1.0 - aa) / oa))
    return (co(ar, br), co(ag, bg), co(ab, bb), oa)

def _steps(c, n):
    _, C, H = _srgb_to_oklch(c[0], c[1], c[2])
    return [_oklch_to_srgba(i / (n - 1), C, H, c[3]) for i in range(n)]

def _color_index(c, n):
    L, _, _ = _srgb_to_oklch(c[0], c[1], c[2])
    return max(0, min(n - 1, round(L * n)))

def _surface(bi, st, arr, is_dark, fb):
    is_dark = is_dark or bi < 91
    idx = bi + st if is_dark else bi - st
    return arr[idx] if 0 <= idx < len(arr) else fb

def _text(bi, arr, fb, alpha):
    extra = round((1.0 - alpha) * 100.0) if alpha < 1.0 else 0
    is_dark = bi < 60
    for delta in (70 + extra, 50 + extra):
        idx = bi + delta if is_dark else bi - delta
        if 0 <= idx < len(arr):
            return arr[idx]
    return arr[99] if is_dark else arr[0]

def _comp_tuple(base, accent, on_comp, hovered, pressed, border):
    base_50 = _with_alpha(base, base[3] * 0.5)
    on_20, on_65 = _with_alpha(on_comp, 0.2), _with_alpha(on_comp, 0.65)
    dis_border = _with_alpha(border, border[3] * 0.5)
    hov = hovered if base[3] < 0.001 else _over(hovered, base)
    prs = pressed if base[3] < 0.001 else _over(pressed, base)
    return tuple(_rgba_to_hex(x) for x in (
        base, hov, prs, hov, accent, accent, on_20, on_comp, base_50, on_65, border, dis_border
    ))

def _colored_comp(base, neutral, accent, hovered, pressed):
    base_50, on_50 = _with_alpha(base, base[3] * 0.5), _with_alpha(neutral, 0.5)
    return tuple(_rgba_to_hex(x) for x in (
        base, _over(hovered, base), _over(pressed, base), _over(hovered, base),
        accent, accent, neutral, neutral, _over(base_50, base), _over(on_50, base), base, base_50,
    ))

def _colored_btn(base, overlay, on_btn, accent, hovered, pressed):
    c = list(_colored_comp(base, overlay, accent, hovered, pressed))
    c[7] = _rgba_to_hex(on_btn)
    c[9] = _rgba_to_hex(_with_alpha(on_btn, 0.5))
    return tuple(c)

def _container_tuple(comp, base, on, sw):
    return (_rgba_to_hex(base), comp, _rgba_to_hex(_over(_with_alpha(on, 0.2), base)), _rgba_to_hex(on), _rgba_to_hex(_with_alpha(sw, 0.25)))

SHARED_THEME_FILES = {
    "active_hint": "0",
    "alpha_map": _ron_block((
        ("extremely_low", "0.9"), ("extremely_low_2", "0.87692"), ("very_low", "0.85385"),
        ("very_low_2", "0.83076"), ("low", "0.80769"), ("low_2", "0.78461"),
        ("medium", "0.76154"), ("medium_2", "0.73846"), ("high", "0.71538"),
        ("high_2", "0.69231"), ("very_high", "0.66023"), ("very_high_2", "0.64615"),
        ("extremely_high", "0.62308"), ("extremely_high_2", "0.6"),
    )),
    "corner_radii": _ron_block((
        ("radius_0", "(0.0, 0.0, 0.0, 0.0)"), ("radius_xs", "(2.0, 2.0, 2.0, 2.0)"),
        ("radius_s", "(3.0, 3.0, 3.0, 3.0)"), ("radius_m", "(6.0, 6.0, 6.0, 6.0)"),
        ("radius_l", "(6.0, 6.0, 6.0, 6.0)"), ("radius_xl", "(3.0, 3.0, 3.0, 3.0)"),
    )),
    "cursor_theme": f'Some("{THEME_CURSOR}")', "font": _font_ron(UI_FONT),
    "frosted": "Low", "frosted_applets": "true", "frosted_maximized_apps": "false",
    "frosted_panel": "true", "frosted_system_interface": "true", "frosted_windows": "false",
    "gaps": "(0, 8)", "icon_theme": f'"{THEME_ICON}"', "mono_font": _font_ron(MONO_FONT),
    "spacing": _ron_block((
        ("space_none", 0), ("space_xxxs", 4), ("space_xxs", 8), ("space_xs", 12), ("space_s", 16),
        ("space_m", 24), ("space_l", 32), ("space_xl", 48), ("space_xxl", 64), ("space_xxxl", 128),
    )),
    "text_tint": "None", "window_hint": "None",
}

def _with_alphas(comp, overrides):
    out = list(comp)
    for idx, val in overrides.items():
        out[idx] = val if val.startswith("#") else out[idx][:7] + val
    return tuple(out)

# Upstream cosmic-theme/src/model/dark.ron (verbatim from pinned libcosmic).
UPSTREAM_DARK_PALETTE = (
    "COSMIC Dark", "#FFA09AFF", "#5EDB8CFF", "#FFA37DFF", "#1B1B1BFF", "#262626FF",
    "#000000FF", "#030303FF", "#161616FF", "#2E2E2EFF", "#484848FF", "#636363FF",
    "#808080FF", "#9E9E9EFF", "#BEBEBEFF", "#DEDEDEFF", "#FFFFFFFF",
    "#63D0DFFF", "#A1C0EBFF", "#E79CFEFF", "#FF9CB1FF", "#FDA1A0FF", "#FFAD00FF",
    "#F7E062FF", "#92CF9CFF", "#CABAB4FF", "#9B8E8AFF", "#FFAD00FF", "#FEDB40FF",
    "#48B9C7FF", "#CF7DFFFF", "#F93A83FF", "#3E88FFFF",
)

def _build_upstream_dark_theme():
    """Derive CosmicTheme.Dark and CosmicTheme.Dark.Builder directly from UPSTREAM_DARK_PALETTE."""
    pmap = dict(zip(PALETTE_KEYS, UPSTREAM_DARK_PALETTE))
    alpha = 0.80769  # AlphaMap::default().low (frosted: Low)
    accent = _hex_to_rgba(pmap["accent_blue"])
    success = _hex_to_rgba(pmap["bright_green"])
    warning = _hex_to_rgba(pmap["bright_orange"])
    destructive = _hex_to_rgba(pmap["bright_red"])
    ctrl = _steps(_hex_to_rgba(pmap["neutral_2"]), 11)
    nsteps = _steps((0.0, 0.0, 0.0, 1.0), 100)
    bg = _hex_to_rgba(pmap["gray_1"])
    sarr = _steps(bg, 100)
    bidx = _color_index(bg, 100)
    tbg = _with_alpha(bg, alpha)
    tarr = _steps(tbg, 100)
    chov, cprs = _with_alpha(ctrl[10], 0.1), _with_alpha(ctrl[10], 0.2)
    bbg, bhov, bprs = _with_alpha(ctrl[7], 0.25), _with_alpha(ctrl[5], 0.2), _with_alpha(ctrl[2], 0.5)
    zero = (0.0, 0.0, 0.0, 0.0)

    bg_comp = _surface(bidx, 8, sarr, True, _hex_to_rgba(pmap["neutral_2"]))
    on_bg = _text(bidx, sarr, ctrl[8], alpha)
    on_bg_c = _text(_color_index(bg_comp, 100), sarr, ctrl[8], alpha)
    t_bg_comp = _surface(bidx, 8, tarr, True, _hex_to_rgba(pmap["neutral_2"]))
    on_t_bg_c = _text(_color_index(t_bg_comp, 100), sarr, ctrl[8], alpha)

    pbg = _surface(bidx, 5, sarr, True, ctrl[1])
    parr = _steps(pbg, 100)
    pidx = _color_index(pbg, 100)
    pcomp = _surface(pidx, 6, parr, True, ctrl[3])
    tpbg = _with_alpha(pbg, min(1.0, alpha + 0.3))
    tparr = _steps(tpbg, 100)
    tpidx = _color_index(tpbg, 100)
    tpcomp = _surface(tpidx, 6, tparr, True, ctrl[3])

    sbg = _surface(bidx, 10, sarr, True, ctrl[2])
    sarr2 = _steps(sbg, 100)
    sidx = _color_index(sbg, 100)
    scomp = _surface(sidx, 3, sarr2, True, ctrl[4])
    tsbg = _with_alpha(sbg, min(1.0, alpha + 0.6))
    tsarr2 = _steps(tsbg, 100)
    tsidx = _color_index(tsbg, 100)
    tscomp = _surface(tsidx, 3, tsarr2, True, ctrl[4])

    acc_btn_steps = _steps(ctrl[5], 100)
    on_acc_btn = _text(_color_index(accent, 100), acc_btn_steps, acc_btn_steps[0], 1.0)
    link_btn = list(_comp_tuple(zero, accent, accent, zero, zero, ctrl[8]))
    link_btn[9] = _rgba_to_hex(_over(_with_alpha(accent, 0.5), zero))

    full = {
        **SHARED_THEME_FILES, "is_high_contrast": "false",
        "name": f'"{pmap["name"]}"', "is_dark": "true",
        "accent_text": "None", "control_tint": "None", "shade": '"#00000052"',
        "palette": _ron_str_block(PALETTE_KEYS, UPSTREAM_DARK_PALETTE),
        "accent": _ron_str_block(COMP_KEYS, _colored_comp(accent, ctrl[0], accent, bhov, bprs)),
        "accent_button": _ron_str_block(COMP_KEYS, _colored_btn(accent, ctrl[1], on_acc_btn, accent, bhov, bprs)),
        "button": _ron_str_block(COMP_KEYS, _comp_tuple(bbg, accent, on_bg_c, bhov, bprs, ctrl[8])),
        "destructive": _ron_str_block(COMP_KEYS, _colored_comp(destructive, ctrl[0], accent, bhov, bprs)),
        "destructive_button": _ron_str_block(COMP_KEYS, _colored_btn(destructive, ctrl[1], ctrl[0], accent, bhov, bprs)),
        "icon_button": _ron_str_block(COMP_KEYS, _comp_tuple(zero, accent, ctrl[8], bhov, bprs, ctrl[8])),
        "link_button": _ron_str_block(COMP_KEYS, tuple(link_btn)),
        "list_button": _ron_str_block(COMP_KEYS, _comp_tuple(zero, accent, on_bg_c, zero, bprs, ctrl[8])),
        "success": _ron_str_block(COMP_KEYS, _colored_comp(success, ctrl[0], accent, bhov, bprs)),
        "success_button": _ron_str_block(COMP_KEYS, _colored_btn(success, ctrl[1], ctrl[0], accent, bhov, bprs)),
        "text_button": _ron_str_block(COMP_KEYS, _comp_tuple(zero, accent, accent, bhov, bprs, ctrl[8])),
        "warning": _ron_str_block(COMP_KEYS, _colored_comp(warning, ctrl[0], accent, bhov, bprs)),
        "warning_button": _ron_str_block(COMP_KEYS, _colored_btn(warning, ctrl[10], ctrl[0], accent, bhov, bprs)),
        "background": _ron_container(*_container_tuple(_comp_tuple(bg_comp, accent, on_bg_c, chov, cprs, ctrl[8]), bg, on_bg, nsteps[bidx + 5])),
        "primary": _ron_container(*_container_tuple(_comp_tuple(pcomp, accent, _text(_color_index(pcomp, 100), parr, ctrl[8], alpha), chov, cprs, ctrl[8]), pbg, _text(pidx, parr, ctrl[8], alpha), nsteps[pidx + 5])),
        "secondary": _ron_container(*_container_tuple(_comp_tuple(scomp, accent, _text(_color_index(scomp, 100), sarr2, ctrl[8], alpha), chov, cprs, ctrl[8]), sbg, _text(sidx, sarr2, ctrl[8], alpha), nsteps[sidx + 5])),
        "transparent_background": _ron_container(*_container_tuple(_comp_tuple(t_bg_comp, accent, on_t_bg_c, chov, cprs, ctrl[8]), tbg, on_bg, nsteps[bidx + 5])),
        "transparent_primary": _ron_container(*_container_tuple(_comp_tuple(tpcomp, accent, _text(_color_index(tpcomp, 100), sarr, ctrl[8], alpha), zero, zero, ctrl[8]), tpbg, _text(tpidx, sarr, ctrl[8], alpha), nsteps[tpidx + 5])),
        "transparent_secondary": _ron_container(*_container_tuple(_comp_tuple(tscomp, accent, _text(_color_index(tscomp, 100), tsarr2, ctrl[8], alpha), chov, cprs, ctrl[8]), tsbg, _text(tsidx, tsarr2, ctrl[8], alpha), nsteps[tsidx + 5])),
    }
    builder = {
        **SHARED_THEME_FILES,
        "palette": f'Dark({full["palette"]})',
        "neutral_tint": "None",
        "bg_color": "None", "primary_container_bg": "None", "secondary_container_bg": "None",
        "accent": "None", "destructive": "None", "success": "None", "warning": "None",
    }
    return full, builder

# Win7 aero.msstyles Light theme + white popup surface override (`transparent_background.base = #FFFFFFFF`).
LIGHT_THEME = {
    "scalars": {"name": '"COSMIC Aerospace Light"', "is_dark": "false", "accent_text": 'Some("#000000FF")', "control_tint": 'Some("#7C98B6FF")', "shade": '"#00000014"'},
    "palette": (
        "COSMIC Light", "#D54F36FF", "#0BD82CFF", "#FF9C00FF", "#EBEBEBFF", "#F0F0F0FF",
        "#FFFFFFFF", "#F7F7F7FF", "#EBEBEBFF", "#CDD7DBFF", "#8E8F8FFF", "#838383FF",
        "#5E6469FF", "#323232FF", "#222222FF", "#030303FF", "#000000FF",
        "#0066CCFF", "#003399FF", "#68217CFF", "#86043AFF", "#D54F36FF", "#FF9C00FF",
        "#E6DF1BFF", "#0BD82CFF", "#554742FF", "#9B8E8AFF", "#FF9C00FF", "#FADC0EFF",
        "#74B8FCFF", "#D58CFFFF", "#FF9CDDFF", "#BEE6FDFF",
    ),
    "components": {
        "accent": ("#3C7FB1FF", "#BEE6FDFF", "#68B3DBFF", "#CCE4FCFF", "#0066CCFF", "#5586A3FF", "#CDD7DBFF", "#FFFFFFFF", "#CCE4FC80", "#838383FF", "#3C7FB1FF", "#ADB2B5FF"),
        "button": ("#EBEBEBFF", "#EAF6FDFF", "#98D1EFFF", "#BEE6FDFF", "#000000FF", "#5586A3FF", "#CDD7DBFF", "#222222FF", "#F4F4F4FF", "#838383FF", "#8E8F8FFF", "#ADB2B5FF"),
        "destructive": ("#D54F36FF", "#D42809FF", "#AD230BFF", "#D42809FF", "#0066CCFF", "#3C7FB1FF", "#FFFFFFFF", "#FFFFFFFF", "#D54F3680", "#FFFFFF80", "#D54F36FF", "#D54F3680"),
        "icon_button": ("#00000000", "#EAF6FDEB", "#98D1EFF2", "#BEE6FDFF", "#000000FF", "#5586A3FF", "#CDD7DBFF", "#000000FF", "#00000000", "#838383FF", "#3C7FB1FF", "#ADB2B5FF"),
        "link_button": ("#00000000", "#3399FF22", "#BEE6FD88", "#CCE4FCFF", "#3399FFFF", "#3C7FB1FF", "#CDD7DBFF", "#0066CCFF", "#00000000", "#838383FF", "#8E8F8FFF", "#ADB2B5FF"),
        "list_button": ("#00000000", "#E6ECF5FF", "#98D1EFFF", "#CCE4FCFF", "#0066CCFF", "#3C7FB1FF", "#CDD7DBFF", "#000000FF", "#00000000", "#838383FF", "#AADDFAFF", "#ADB2B5FF"),
        "success": ("#0BD82CFF", "#2EE64AFF", "#0AA822FF", "#2EE64AFF", "#0066CCFF", "#3C7FB1FF", "#000000FF", "#000000FF", "#0BD82C80", "#22222280", "#0BD82CFF", "#0BD82C80"),
        "text_button": ("#00000000", "#E6ECF5FF", "#3C7FB13D", "#BEE6FDFF", "#0066CCFF", "#5586A3FF", "#CDD7DBFF", "#000000FF", "#00000000", "#838383FF", "#3C7FB1FF", "#ADB2B5FF"),
        "warning": ("#FF9C00FF", "#FFB338FF", "#CC7D00FF", "#FFB338FF", "#0066CCFF", "#3C7FB1FF", "#000000FF", "#000000FF", "#FF9C0080", "#22222280", "#FF9C00FF", "#FF9C0080"),
    },
    "containers": {
        "background": ("#F0F0F0FF", ("#F7F7F7FF", "#E6ECF5FF", "#98D1EFFF", "#CCE4FCFF", "#0066CCFF", "#3C7FB1FF", "#ABADB3FF", "#000000FF", "#F4F4F480", "#838383FF", "#AADDFAFF", "#ADB2B5FF"), "#CDD7DBFF", "#000000FF", "#EBEBEBDF"),
        "primary": ("#FFFFFFFF", ("#F7F7F7FF", "#EAF6FDFF", "#98D1EFFF", "#CCE4FCFF", "#0066CCFF", "#3C7FB1FF", "#ABADB3FF", "#000000FF", "#F4F4F480", "#838383FF", "#3C7FB1FF", "#ADB2B5FF"), "#CFCFCFFF", "#000000FF", "#F0F0F0AA"),
        "secondary": ("#F1F4FAFF", ("#F0F0F0FF", "#EAF6FDFF", "#98D1EFFF", "#CCE4FCFF", "#0066CCFF", "#3C7FB1FF", "#ABADB3FF", "#000000FF", "#F4F4F480", "#838383FF", "#8E8F8FFF", "#ADB2B5FF"), "#CDD7DBFF", "#000000FF", "#E6EAF6AA"),
    },
    # Deliberate Light popup override: clean white popup surface (#FFFFFFFF) with Light neutral_1 (#F7F7F7FF) inner cards.
    "transparent": {
        "background": ("#FFFFFFFF", {0: "#FFFFFFFF", 1: "#E6ECF5FF", 2: "#98D1EFFF", 3: "#CCE4FCFF", 8: "#F4F4F480"}, "#CDD7DBFF", None),
        "primary": ("#F7F7F7FF", {0: "#F7F7F7FF", 1: "#EAF6FDFF", 2: "#98D1EFFF", 3: "#CCE4FCFF", 6: "#CDD7DBFF", 8: "#F4F4F480", 10: "#3C7FB1FF", 11: "#ADB2B5FF"}, "#CDD7DBFF", None),
        "secondary": ("#F1F4FAFF", {0: "#F0F0F0FF", 1: "#EAF6FDFF", 2: "#98D1EFFF", 3: "#CCE4FCFF", 6: "#CDD7DBFF", 8: "#F4F4F480", 10: "#8E8F8FFF", 11: "#ADB2B5FF"}, "#CDD7DBFF", None),
    },
}

def _build_light_theme():
    spec = LIGHT_THEME
    pal_ron = _ron_str_block(PALETTE_KEYS, spec["palette"])
    full = {**SHARED_THEME_FILES, "is_high_contrast": "false", **spec["scalars"], "palette": pal_ron}
    for name, vals in spec["components"].items():
        full[name] = _ron_str_block(COMP_KEYS, vals)
    for bn in ("accent", "destructive", "success", "warning"):
        full[f"{bn}_button"] = _ron_str_block(COMP_KEYS, spec["components"][bn])
    for name, (b, comp, dv, on, sw) in spec["containers"].items():
        full[name] = _ron_container(b, comp, dv, on, sw)
        ba, ca, tdv, tsw = spec["transparent"][name]
        full[f"transparent_{name}"] = _ron_container(ba if ba.startswith("#") else b[:7] + ba, _with_alphas(comp, ca), tdv or dv, on, tsw or sw)
    builder = {
        **SHARED_THEME_FILES, "palette": f"Light({pal_ron})", "neutral_tint": spec["scalars"]["control_tint"],
        "bg_color": f'Some("{spec["containers"]["background"][0]}")',
        "primary_container_bg": f'Some("{spec["containers"]["primary"][0]}")',
        "secondary_container_bg": f'Some("{spec["containers"]["secondary"][0]}")',
        **{k: f'Some("{spec["components"][k][0]}")' for k in ("accent", "destructive", "success", "warning")},
    }
    return full, builder

def _ron_field(ron_text, indent, key):
    prefix = " " * indent + f'{key}: "'
    for line in ron_text.splitlines():
        if line.startswith(prefix):
            return line[len(prefix):].split('"', 1)[0]
    raise ValueError(f"missing RON key {key!r} at indent {indent}")

def _hex_to_css_color(h):
    r, g, b, a = _hex_to_rgba(h)
    if a >= 0.999:
        return "#" + h.lstrip("#")[:6].lower()
    return f"rgba({int(round(r * 255))}, {int(round(g * 255))}, {int(round(b * 255))}, {a:.2f})"

def _gtk4_tokens_from_theme(full):
    """Project a rendered CosmicTheme/v2 dict into GTK 4 @define-color tokens (same mapping as cosmic-theme gtk4_output.rs)."""
    bg, pri, sec = full["background"], full["primary"], full["secondary"]
    bg_base, bg_on, bg_div = (_hex_to_css_color(_ron_field(bg, 4, k)) for k in ("base", "on", "divider"))
    card_base, card_on = (_hex_to_css_color(_ron_field(bg, 8, k)) for k in ("base", "on"))
    pri_base, pri_on = (_hex_to_css_color(_ron_field(pri, 4, k)) for k in ("base", "on"))
    sec_base, sec_on = (_hex_to_css_color(_ron_field(sec, 4, k)) for k in ("base", "on"))
    lines = [
        f"@define-color window_bg_color {bg_base};",
        f"@define-color window_fg_color {bg_on};",
        f"@define-color view_bg_color {pri_base};",
        f"@define-color view_fg_color {pri_on};",
        f"@define-color headerbar_bg_color {bg_base};",
        f"@define-color headerbar_fg_color {bg_on};",
        f"@define-color headerbar_border_color_color {bg_div};",
        f"@define-color headerbar_backdrop_color {bg_base};",
        f"@define-color sidebar_bg_color {pri_base};",
        f"@define-color sidebar_fg_color {pri_on};",
        f"@define-color secondary_sidebar_bg_color {sec_base};",
        f"@define-color secondary_sidebar_fg_color {sec_on};",
        f"@define-color card_bg_color {card_base};",
        f"@define-color card_fg_color {card_on};",
        f"@define-color dialog_bg_color {pri_base};",
        f"@define-color dialog_fg_color {pri_on};",
        f"@define-color popover_bg_color {card_base};",
        f"@define-color popover_fg_color {card_on};",
    ]
    for prefix, comp_key in (
        ("accent", "accent"),
        ("destructive", "destructive"),
        ("warning", "warning"),
        ("success", "success"),
        ("error", "destructive"),
    ):
        c_base = _hex_to_css_color(_ron_field(full[comp_key], 4, "base"))
        c_on = _hex_to_css_color(_ron_field(full[comp_key], 4, "on"))
        lines.append(f"@define-color {prefix}_color {c_base};")
        lines.append(f"@define-color {prefix}_bg_color {c_base};")
        lines.append(f"@define-color {prefix}_fg_color {c_on};")
    return "\n".join(lines)

def render_cosmic_theme(out_root, themes=None):
    if themes is None:
        themes = (("Light", _build_light_theme()), ("Dark", _build_upstream_dark_theme()))
    for mode, (full, builder) in themes:
        for ns, files in ((f"com.system76.CosmicTheme.{mode}", full), (f"com.system76.CosmicTheme.{mode}.Builder", builder)):
            v2 = os.path.join(out_root, ns, "v2")
            os.makedirs(v2, exist_ok=True)
            for k, v in files.items():
                with open(os.path.join(v2, k), "w", encoding="utf-8") as f:
                    f.write(v + "\n")

def _ron_rgba_palette(hexes):
    lines = ["["]
    for h in hexes:
        r, g, b, _ = _hex_to_rgba(h)
        lines.append(f"    (red: {r:.8f}, green: {g:.8f}, blue: {b:.8f}, alpha: 1.0),")
    lines.append("]")
    return "\n".join(lines) + "\n"

def render_supporting_configs(out_root, light_full, dark_full):
    """Emit shared accent palettes, GTK4 fallback tokens, GTK2/KDE color fragments, and fontconfig from the same theme tables."""
    gtk4_fallback = (
        "/* AERO-WIN7-GTK4-FALLBACK */\n"
        "/* COSMIC Theme v2 GTK 4 named color fallback (exact cosmic-theme gtk4_output.rs mapping).\n"
        " * Injected ahead of the Aero GTK 4 stylesheet only when a gtk-4.0 stylesheet lacks COSMIC's\n"
        " * live export header so plain GTK 4 Default-theme apps never resolve surfaces to transparent. */\n"
        + _gtk4_tokens_from_theme(light_full)
        + "\n@media (prefers-color-scheme: dark) {\n"
        + _indent(_gtk4_tokens_from_theme(dark_full), "  ")
        + "\n}\n/* END AERO-WIN7-GTK4-FALLBACK */\n"
    )
    with open(os.path.join(out_root, "gtk4-cosmic-fallback.css"), "w", encoding="utf-8") as f:
        f.write(gtk4_fallback)
    cs_dir = os.path.join(out_root, "cosmic-settings")
    os.makedirs(cs_dir, exist_ok=True)
    # Light swatches: default Aero Light accent (#3C7FB1) followed by the Light palette accent slots.
    light_swatches = (LIGHT_THEME["components"]["accent"][0],) + tuple(LIGHT_THEME["palette"][i] for i in ACCENT_PALETTE_INDICES[1:])
    # Dark swatches: upstream COSMIC Dark palette accent slots verbatim from dark.ron.
    dark_swatches = tuple(UPSTREAM_DARK_PALETTE[i] for i in ACCENT_PALETTE_INDICES)
    with open(os.path.join(cs_dir, "accent_palette_light"), "w", encoding="utf-8") as f:
        f.write(_ron_rgba_palette(light_swatches))
    with open(os.path.join(cs_dir, "accent_palette_dark"), "w", encoding="utf-8") as f:
        f.write(_ron_rgba_palette(dark_swatches))

    # GTK 2 fallback colors derived directly from LIGHT_THEME.
    lt = LIGHT_THEME
    win_bg, view_bg = lt["containers"]["background"][0][:7].lower(), lt["containers"]["primary"][0][:7].lower()
    fg_on, dis_fg = lt["containers"]["background"][3][:7].lower(), lt["palette"][11][:7].lower()
    acc_bg, acc_on = lt["components"]["accent"][0][:7].lower(), lt["components"]["accent"][7][:7].lower()
    hov_bg, prs_bg = lt["components"]["button"][1][:7].lower(), lt["components"]["button"][2][:7].lower()
    gtk2_colors = (
        'style "win7-aero-default" {\n'
        f'  bg[NORMAL]="{win_bg}" bg[PRELIGHT]="{hov_bg}" bg[ACTIVE]="{prs_bg}" bg[SELECTED]="{acc_bg}" bg[INSENSITIVE]="{win_bg}"\n'
        f'  base[NORMAL]="{view_bg}" base[PRELIGHT]="{hov_bg}" base[ACTIVE]="{prs_bg}" base[SELECTED]="{acc_bg}" base[INSENSITIVE]="{win_bg}"\n'
        f'  fg[NORMAL]="{fg_on}" fg[PRELIGHT]="{fg_on}" fg[ACTIVE]="{fg_on}" fg[SELECTED]="{acc_on}" fg[INSENSITIVE]="{dis_fg}"\n'
        f'  text[NORMAL]="{fg_on}" text[PRELIGHT]="{fg_on}" text[ACTIVE]="{fg_on}" text[SELECTED]="{acc_on}" text[INSENSITIVE]="{dis_fg}"\n'
        '}\n'
        'class "GtkWidget" style "win7-aero-default"\n'
    )
    with open(os.path.join(out_root, "gtk2-colors.rc"), "w", encoding="utf-8") as f:
        f.write(gtk2_colors)

    # KDE kdeglobals [Colors:*] fallback derived directly from LIGHT_THEME.
    p = dict(zip(PALETTE_KEYS, lt["palette"]))
    c_acc, c_btn = lt["components"]["accent"], lt["components"]["button"]
    neg, neu, pos = _hex_to_rgb_csv(p["bright_red"]), _hex_to_rgb_csv(p["bright_orange"]), _hex_to_rgb_csv(p["bright_green"])
    lnk, foc, hov = _hex_to_rgb_csv(p["accent_blue"]), _hex_to_rgb_csv(c_acc[5]), _hex_to_rgb_csv(c_acc[0])
    vis, inact = _hex_to_rgb_csv(p["accent_purple"]), _hex_to_rgb_csv(p["neutral_5"])
    kde_colors = (
        "[Colors:Window]\n"
        f"BackgroundNormal={_hex_to_rgb_csv(lt['containers']['background'][0])}\n"
        f"BackgroundAlternate={_hex_to_rgb_csv(p['neutral_2'])}\n"
        f"ForegroundNormal={_hex_to_rgb_csv(lt['containers']['background'][3])}\n"
        f"ForegroundInactive={inact}\nForegroundActive={lnk}\nForegroundLink={lnk}\nForegroundVisited={vis}\n"
        f"ForegroundNegative={neg}\nForegroundNeutral={neu}\nForegroundPositive={pos}\n"
        f"DecorationFocus={foc}\nDecorationHover={hov}\n\n"
        "[Colors:View]\n"
        f"BackgroundNormal={_hex_to_rgb_csv(lt['containers']['primary'][0])}\n"
        f"BackgroundAlternate={_hex_to_rgb_csv(p['neutral_1'])}\n"
        f"ForegroundNormal={_hex_to_rgb_csv(lt['containers']['primary'][3])}\n"
        f"ForegroundInactive={inact}\nForegroundActive={lnk}\nForegroundLink={lnk}\nForegroundVisited={vis}\n"
        f"ForegroundNegative={neg}\nForegroundNeutral={neu}\nForegroundPositive={pos}\n"
        f"DecorationFocus={foc}\nDecorationHover={hov}\n\n"
        "[Colors:Button]\n"
        f"BackgroundNormal={_hex_to_rgb_csv(c_btn[0])}\n"
        f"BackgroundAlternate={_hex_to_rgb_csv(p['gray_2'])}\n"
        f"ForegroundNormal={_hex_to_rgb_csv(c_btn[7])}\n"
        f"ForegroundInactive={inact}\nDecorationFocus={foc}\nDecorationHover={hov}\n\n"
        "[Colors:Selection]\n"
        f"BackgroundNormal={_hex_to_rgb_csv(c_acc[0])}\n"
        f"BackgroundAlternate={_hex_to_rgb_csv(c_acc[1])}\n"
        f"ForegroundNormal={_hex_to_rgb_csv(c_acc[7])}\n"
        f"ForegroundInactive={_hex_to_rgb_csv(lt['containers']['background'][3])}\n"
        f"DecorationFocus={foc}\nDecorationHover={_hex_to_rgb_csv(c_acc[1])}\n\n"
        "[Colors:Tooltip]\n"
        f"BackgroundNormal={_hex_to_rgb_csv(p['neutral_1'])}\n"
        f"BackgroundAlternate={_hex_to_rgb_csv(p['neutral_2'])}\n"
        f"ForegroundNormal={_hex_to_rgb_csv(lt['containers']['background'][3])}\n\n"
        "[Colors:Header]\n"
        f"BackgroundNormal={_hex_to_rgb_csv(lt['containers']['secondary'][0])}\n"
        f"BackgroundAlternate={_hex_to_rgb_csv(lt['containers']['secondary'][4])}\n"
        f"ForegroundNormal={_hex_to_rgb_csv(lt['containers']['secondary'][3])}\n"
    )
    with open(os.path.join(out_root, "kdeglobals-colors.ini"), "w", encoding="utf-8") as f:
        f.write(kde_colors)

    fc_dir = os.path.join(out_root, "fontconfig")
    os.makedirs(fc_dir, exist_ok=True)
    fontconfig_xml = (
        '<?xml version="1.0"?>\n'
        '<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">\n'
        "<fontconfig>\n"
        f"  <alias><family>Consolas</family><prefer><family>{MONO_FONT}</family><family>Liberation Mono</family></prefer></alias>\n"
        f"  <alias><family>Calibri</family><prefer><family>Carlito</family><family>{UI_FONT}</family></prefer></alias>\n"
        f"  <alias><family>Selawik</family><prefer><family>{UI_FONT}</family></prefer></alias>\n"
        f"  <alias><family>{UI_FONT}</family><default><family>sans-serif</family></default></alias>\n"
        "  <!-- FreeType hinting clips ascenders on sub-13px glyphs at fractional scales. -->\n"
        '  <match target="font">\n'
        '    <test qual="any" name="pixelsize" compare="less"><double>13</double></test>\n'
        '    <edit name="hinting" mode="assign"><bool>false</bool></edit>\n'
        '    <edit name="hintstyle" mode="assign"><const>hintnone</const></edit>\n'
        "  </match>\n"
        "</fontconfig>\n"
    )
    with open(os.path.join(fc_dir, "99-aerospace.conf"), "w", encoding="utf-8") as f:
        f.write(fontconfig_xml)

# --- Shared Aero CSS/QSS generators (captions, homogenous light/dark palettes, axis-paired Qt controls) ---
# Single source of truth for Win7 Aero caption geometry (`caption-band.json`),
# shared between CSS layout spacers and `cosmic-comp` (`aero_decorations.rs`).
def load_caption_band(src_dir):
    with open(os.path.join(src_dir, "caption-band.json"), encoding="utf-8") as f:
        band = json.load(f)
    band["band_h"] = band["top_pad"] + band["height"]
    assert band["min_w"] > 0 and band["max_w"] > 0 and band["close_w"] > 0
    assert band["height"] > 0 and band["top_pad"] >= 0
    return band

def _render_captions_gtk3(band):
    # `cosmic-comp` draws and hit-tests the Win7 Aero 2x caption sprites over
    # `y in [0, band_h)` (band_h = top_pad + height = 21 DIP).
    # Keep Chromium's titlebuttons as invisible layout spacers so tabs and
    # Brave's "v" tab-search control never overlap the cluster.
    h, band_h = band["height"], band["band_h"]
    v_shift = (46 + h - 2 * band_h + 1) // 2
    assert h + (-v_shift) + v_shift == h <= band_h
    assert (46 + h - 2 * v_shift) // 2 <= band_h
    assert (h + h - 2 * v_shift) // 2 > 0
    specs = (
        (f"Minimize ({band['min_w']}x{h} spacer)", "minimize", band["min_w"], f"{-v_shift}px 14px {v_shift}px -3px"),
        (f"Maximize ({band['max_w']}x{h} spacer)", "maximize", band["max_w"], f"{-v_shift}px -3px {v_shift}px -3px"),
        (f"Close ({band['close_w']}x{h} spacer)", "close", band["close_w"], f"{-v_shift}px -3px {v_shift}px 0"),
    )
    return "\n\n".join(
        f"/* {comment} */\nheaderbar.header-bar.titlebar button.titlebutton.{cls} {{\n"
        f"  min-width: {w}px;\n  margin: {margin};\n}}"
        for comment, cls, w, margin in specs
    )

def _render_captions_gtk4(band):
    specs = (
        ("window.ox:not(.ox-dialog) .ox-titlebar button.caption.minimize", band["min_w"]),
        ("window.ox:not(.ox-dialog) .ox-titlebar button.caption.maximize", band["max_w"]),
        ("window.ox:not(.ox-dialog) .ox-titlebar button.caption.close", band["close_w"]),
    )
    return "\n\n".join(
        f"{sel} {{\n  min-width: {w}px;\n  margin-left: 0;\n  margin-right: 0;\n}}"
        for sel, w in specs
    )

def _render_captions_ff(band):
    widths = {"min": band["min_w"], "max": band["max_w"], "restore": band["max_w"], "close": band["close_w"]}
    return "\n\n".join(
        f".titlebar-{k} {{\n  min-width: {widths[k]}px !important;\n"
        f"  width: {widths[k]}px !important;\n}}"
        for k in ("min", "max", "restore", "close")
    )

# Shared Aero homogenous light/dark tokens derived from live GTK named colors (@window_bg_color,
# @card_bg_color, @view_bg_color, @accent_color) rather than hardcoded neutral hexes.
# Neutral content canvas stays @view_bg_color; dividers stay neutral from @window_bg_color/@window_fg_color.
PALETTE_BASE = {
    False: dict(
        chrome="mix(@card_bg_color, @accent_color, 0.07)", chrome_bd="mix(@card_bg_color, @accent_color, 0.05)",
        side="mix(@window_bg_color, @accent_color, 0.09)", view="@view_bg_color",
        status="mix(@window_bg_color, @accent_color, 0.07)", spec="0.90", status_spec="0.80",
        line="alpha(@window_fg_color, 0.14)", status_line="alpha(@window_fg_color, 0.12)",
        sep="alpha(@window_fg_color, 0.14)",
        ha="0.13", hb="0.27", hg="0.68", sa="0.23", sb="0.44", sg="0.72",
    ),
    True: dict(
        chrome="mix(@window_bg_color, @accent_color, 0.10)", chrome_bd="mix(@window_bg_color, @accent_color, 0.07)",
        side="mix(@window_bg_color, @accent_color, 0.10)", view="@view_bg_color",
        status="mix(@window_bg_color, @accent_color, 0.08)", spec="0.16", status_spec="0.10",
        line="alpha(@window_fg_color, 0.16)", status_line="alpha(@window_fg_color, 0.14)",
        sep="alpha(@window_fg_color, 0.16)",
        ha="0.15", hb="0.29", hg="0.13", sa="0.27", sb="0.49", sg="0.17",
    ),
}

def _indent(text, pad):
    return "\n".join((pad + l if l else "") for l in text.splitlines())

def _render_gtk3_palette(dark=False):
    S = {
        "chrome": "headerbar:not(.header-bar),\n.titlebar:not(.header-bar):not(decoration),\ntoolbar,\n.toolbar,\nmenubar,\n.path-bar,\n.path-bar box",
        "chrome_b": "headerbar:not(.header-bar),\nmenubar,\n.path-bar",
        "chrome_bd": "headerbar:not(.header-bar):backdrop,\ntoolbar:backdrop,\nmenubar:backdrop",
        "side": "placessidebar,\nplacessidebar list,\nplacessidebar viewport,\nstacksidebar,\nstacksidebar list,\nstacksidebar viewport,\n.sidebar,\n.sidebar list",
        "view": "treeview.view,\n.view,\niconview,\ntextview text",
        "hov": "placessidebar row:hover,\nstacksidebar row:hover,\n.sidebar row:hover,\nlist row:hover,\nflowboxchild:hover,\ntreeview.view:hover,\niconview:hover",
        "sel": "placessidebar row:selected,\nstacksidebar row:selected,\n.sidebar row:selected,\nlist row:selected,\nrow:selected,\nflowboxchild:selected,\ntreeview.view:selected,\niconview:selected",
        "sel_bd": "treeview.view:selected:backdrop,\nrow:selected:backdrop,\nplacessidebar row:selected:backdrop",
        "stat": "statusbar,\n.statusbar",
        "opaque": "dialog,\nmessagedialog,\n.dialog-vbox,\nmenu,\n.menu,\n.context-menu",
    }
    b = PALETTE_BASE[dark]
    chrome = "mix(@headerbar_bg_color, @accent_color, 0.10)" if dark else "mix(@headerbar_bg_color, @accent_color, 0.07)"
    chrome_bd = "mix(@headerbar_backdrop_color, @accent_color, 0.07)" if dark else "mix(@headerbar_backdrop_color, @accent_color, 0.05)"
    side = b["side"]
    view = b["view"]
    status = b["status"]
    rules = [
        f"{S['chrome']} {{\n  background-color: {chrome};\n  background-image: none;\n  box-shadow: inset 0 1px alpha(#ffffff, {b['spec']});\n}}",
        f"{S['chrome_b']} {{\n  border-bottom: 1px solid {b['line']};\n}}",
        f"{S['chrome_bd']} {{\n  background-color: {chrome_bd};\n}}",
        f"{S['side']} {{\n  background-color: {side};\n}}",
        f"{S['view']} {{\n  background-color: {view};\n}}",
        f"{S['hov']} {{\n  background-color: alpha(@accent_color, {b['ha']});\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {b['hb']}), inset 0 1px alpha(#ffffff, {b['hg']});\n}}",
        f"{S['sel']} {{\n  background-color: alpha(@accent_color, {b['sa']});\n  color: inherit;\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {b['sb']}), inset 0 1px alpha(#ffffff, {b['sg']});\n}}",
        f"separator {{\n  background-color: {b['sep']};\n}}",
        f"notebook > header {{\n  background-color: {chrome_bd};\n  border-color: {b['line']};\n}}",
        f"notebook > header tab:checked {{\n  background-color: {view};" + ("\n  box-shadow: inset 0 2px alpha(@accent_color, 0.55);" if not dark else "") + "\n}",
        f"{S['stat']} {{\n  background-color: {status};\n  border-top: 1px solid {b['status_line']};\n  box-shadow: inset 0 1px alpha(#ffffff, {b['status_spec']});\n}}",
        f"{S['opaque']} {{\n  background-color: @window_bg_color;\n}}",
    ]
    if dark:
        return "\n".join(rules)
    return (
        "/* Headerbars, toolbars, menubars, pathbars: accent-tinted Aero mist + 1px top specular. */\n" + "\n".join(rules[:3]) + "\n\n"
        "/* Sidebar wash (Vista/Win7 nav pane). */\n" + rules[3] + "\n\n"
        "/* Content canvas stays neutral from @view_bg_color. */\n" + rules[4] + "\n\n"
        "/* Translucent accent glass hover / selection pills: 1px border + top inner gloss. */\n" + rules[5] + "\n" + rules[6] + "\n"
        f"{S['sel_bd']} {{\n  background-color: alpha(@accent_color, 0.14);\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, 0.27);\n}}\n\n"
        "/* Neutral dividers, notebook tabs and statusbars. */\n" + rules[7] + "\n" + rules[8] + "\n"
        f"notebook > header tab {{\n  border-color: {b['status_line']};\n}}\n" + rules[9] + "\n" + rules[10] + "\n\n"
        "/* Dialogs, popovers and menus stay opaque and legible. */\n" + rules[11]
    )

def _render_gtk4_global_palette():
    S = {
        "hdr": "headerbar,\n.toolbar,\ntoolbar",
        "side": ".sidebar-pane,\nnavigation-sidebar,\n.navigation-sidebar,\nstacksidebar list,\n.sidebar",
        "view": "view,\nlist,\nlistview,\ncolumnview,\ngridview,\ntextview text",
        "hov": ".navigation-sidebar > row:hover,\nnavigation-sidebar > row:hover,\n.sidebar row:hover,\nlistview > row:hover,\ncolumnview > listview > row:hover,\ngridview > child:hover,\nlist > row:hover",
        "sel": ".navigation-sidebar > row:selected,\nnavigation-sidebar > row:selected,\n.sidebar row:selected,\nlistview > row:selected,\ncolumnview > listview > row:selected,\ngridview > child:selected,\nlist > row:selected",
        "stat": "statusbar,\nactionbar > revealer > box,\n.statusbar",
    }
    T = {
        dark: dict(
            hb=b["chrome"], hb_bd=b["chrome_bd"], sb=b["side"],
            sb_bd="mix(@window_bg_color, @accent_color, 0.07)" if dark else "mix(@window_bg_color, @accent_color, 0.06)",
            sb2="mix(@card_bg_color, @accent_color, 0.09)" if dark else "mix(@window_bg_color, @accent_color, 0.07)",
            vw=b["view"], hl=b["line"], rb=b["sep"],
            sp=b["spec"], ha=b["ha"], hb2=b["hb"], hg=b["hg"], sa=b["sa"], sb3=b["sb"], sg=b["sg"],
            sep=b["sep"], st=b["status"], stl=b["status_line"], sts=b["status_spec"],
        )
        for dark, b in PALETTE_BASE.items()
    }
    def emit(dark):
        t = T[dark]
        defs = "\n".join([
            f"@define-color headerbar_bg_color {t['hb']};", f"@define-color headerbar_backdrop_color {t['hb_bd']};",
            f"@define-color sidebar_bg_color {t['sb']};", f"@define-color sidebar_backdrop_color {t['sb_bd']};",
            f"@define-color secondary_sidebar_bg_color {t['sb2']};",
            f"@define-color headerbar_border_color_color {t['hl']};",
        ])
        root = "\n".join([
            ":root {", f"  --headerbar-bg-color: {t['hb']};", f"  --headerbar-backdrop-color: {t['hb_bd']};",
            f"  --sidebar-bg-color: {t['sb']};", f"  --sidebar-backdrop-color: {t['sb_bd']};",
            f"  --secondary-sidebar-bg-color: {t['sb2']};", f"  --view-bg-color: {t['vw']};",
            f"  --border-color: {t['rb']};", "}",
        ])
        hbp = f"border-bottom-color: {t['hl']};" if dark else f"border-bottom: 1px solid {t['hl']};"
        stp = f"border-top-color: {t['stl']};" if dark else f"border-top: 1px solid {t['stl']};"
        rules = [
            f"{S['hdr']} {{\n  background-color: {t['hb']};\n  box-shadow: inset 0 1px alpha(#ffffff, {t['sp']});\n}}\nheaderbar {{\n  {hbp}\n}}",
            f"{S['side']} {{\n  background-color: {t['sb']};\n}}",
            f"{S['view']} {{\n  background-color: {t['vw']};\n}}",
            f"{S['hov']} {{\n  background-color: alpha(@accent_color, {t['ha']});\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {t['hb2']}), inset 0 1px alpha(#ffffff, {t['hg']});\n}}\n{S['sel']} {{\n  background-color: alpha(@accent_color, {t['sa']});\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {t['sb3']}), inset 0 1px alpha(#ffffff, {t['sg']});\n}}",
            f"separator {{\n  background-color: {t['sep']};\n}}\n{S['stat']} {{\n  background-color: {t['st']};\n  {stp}\n  box-shadow: inset 0 1px alpha(#ffffff, {t['sts']});\n}}",
        ]
        if dark:
            return "@media (prefers-color-scheme: dark) {\n" + _indent(defs + "\n\n" + root + "\n\n" + "\n".join(rules), "  ") + "\n}"
        return "\n\n".join([
            "/* Named colours used by GTK 4 / libadwaita theme rules (derived from live COSMIC tokens). */\n" + defs,
            "/* libadwaita CSS variables. */\n" + root,
            "/* Headerbar / navigation mist with a 1px top specular. */\n" + rules[0],
            "/* Sidebar wash (Vista/Win7 nav pane). */\n" + rules[1],
            "/* Content canvas stays neutral from @view_bg_color. */\n" + rules[2],
            "/* Translucent accent glass hover / selection pills: 1px border + top inner gloss. */\n" + rules[3],
            "/* Neutral dividers, status and action bars. */\n" + rules[4],
            "/* Dialogs, popovers and menus stay opaque and legible. */\ndialog .dialog-vbox,\npopover > contents,\npopover.menu > contents {\n  background-color: @window_bg_color;\n}",
        ])
    return emit(False) + "\n\n" + emit(True)

def _render_gtk4_ox_palette():
    b0, b1 = PALETTE_BASE[False], PALETTE_BASE[True]
    T = {
        False: dict(tab="mix(@view_bg_color, @accent_color, 0.05)", ta="0.74", tab_sh="inset 0 1px alpha(#ffffff, 0.85), 0 -1px 2px alpha(shade(@accent_color, 0.45), 0.22)",
                    tab_bd="alpha(mix(@view_bg_color, @accent_color, 0.04), 0.60)", it_c="@window_fg_color", it_sh="0 0 3px alpha(#ffffff, 0.85), 0 1px 1px alpha(#ffffff, 0.70)",
                    it_h="alpha(#ffffff, 0.30)", it_hs="inset 0 1px alpha(#ffffff, 0.55)", it_bd="alpha(@window_fg_color, 0.80)", tsep="0.45", cap="@window_fg_color", cap_h="0.34",
                    nav="@headerbar_bg_color", nav_s=b0["spec"], nav_b="@headerbar_border_color_color",
                    cmd="@headerbar_backdrop_color", cmd_b=b0["status_line"],
                    side="@sidebar_bg_color", side_b=b0["status_line"],
                    sh="0.14", sh_b="0.28", sh_g="0.70", ss="0.24", ss_b="0.42", ss_g="0.75",
                    pane="@view_bg_color", ch="0.35", ch_b="@headerbar_border_color_color",
                    fh="0.12", fh_b="0.26", fh_g="0.65", fs="0.22", fs_b="0.45", fs_g="0.70", fsh="0.28",
                    st=b0["status"], st_b=b0["status_line"], st_s=b0["status_spec"]),
        True: dict(tab="mix(@card_bg_color, @accent_color, 0.10)", ta="0.72", tab_sh="inset 0 1px alpha(#ffffff, 0.22), 0 -1px 2px alpha(#000000, 0.35)",
                   tab_bd="alpha(mix(@card_bg_color, @accent_color, 0.08), 0.58)", it_c="@window_fg_color", it_sh="0 0 3px alpha(#000000, 0.70), 0 1px 1px alpha(#000000, 0.55)",
                   it_h="alpha(#ffffff, 0.12)", it_hs="inset 0 1px alpha(#ffffff, 0.20)", it_bd="alpha(@window_fg_color, 0.80)", tsep="0.22", cap="@window_fg_color", cap_h="0.14",
                   nav="@headerbar_bg_color", nav_s=b1["spec"], nav_b="@headerbar_border_color_color",
                   cmd="@headerbar_backdrop_color", cmd_b=b1["status_line"],
                   side="@sidebar_bg_color", side_b=b1["status_line"],
                   sh="0.16", sh_b="0.30", sh_g="0.14", ss="0.28", ss_b="0.48", ss_g="0.18",
                   pane="@view_bg_color", ch="0.30", ch_b="@headerbar_border_color_color",
                   fh="0.14", fh_b="0.28", fh_g="0.12", fs="0.26", fs_b="0.50", fs_g="0.16", fsh="0.32",
                   st=b1["status"], st_b=b1["status_line"], st_s=b1["status_spec"]),
    }
    def core(dark):
        t = T[dark]
        tab_col = "\n  color: @ox_text;" if not dark else ""
        flares = (
            f"window.ox .ox-titlebar .tab-flare.start {{\n  background-image: radial-gradient(circle 4px at left top, alpha({t['tab']}, 0) 3.5px, alpha({t['tab']}, {t['ta']}) 4.5px);\n}}\n"
            f"window.ox .ox-titlebar .tab-flare.end {{\n  background-image: radial-gradient(circle 4px at right top, alpha({t['tab']}, 0) 3.5px, alpha({t['tab']}, {t['ta']}) 4.5px);\n}}"
        )
        tab_block = (
            f"window.ox .tab.active {{\n  background-color: alpha({t['tab']}, {t['ta']});{tab_col}\n  box-shadow: {t['tab_sh']};\n}}\n"
            f"window.ox:backdrop .tab.active {{ background-color: {t['tab_bd']}; }}"
        )
        inact = (
            f"window.ox .tab:not(.active) {{ color: {t['it_c']}; text-shadow: {t['it_sh']}; }}\n"
            + (f"window.ox:backdrop .tab:not(.active) {{ color: {t['it_bd']}; }}\nwindow.ox .tab:not(.active):hover {{ background-color: {t['it_h']}; box-shadow: {t['it_hs']}; }}"
               if dark else
               f"window.ox .tab:not(.active):hover {{\n  background-color: {t['it_h']};\n  box-shadow: {t['it_hs']};\n}}\nwindow.ox:backdrop .tab:not(.active) {{ color: {t['it_bd']}; }}")
        )
        caps = (
            f"window.ox .ox-titlebar .tab-separator {{ background-color: alpha(#ffffff, {t['tsep']}); }}\n"
            + ("" if dark else "/* Caption glyphs sit on live glass: give them a soft white readability halo. */\n")
            + f"window.ox .ox-titlebar button.caption,\nwindow.ox .ox-titlebar button.newtab {{ color: {t['cap']}; }}\n"
            + f"window.ox .ox-titlebar button.caption:hover,\nwindow.ox .ox-titlebar button.newtab:hover {{ background-color: alpha(#ffffff, {t['cap_h']}); }}"
        )
        nav_cmd = (
            f"window.ox .navigation {{\n  background-color: {t['nav']};\n  box-shadow: inset 0 1px alpha(#ffffff, {t['nav_s']});\n  border-bottom-color: {t['nav_b']};\n}}\n"
            f"window.ox .commandbar {{\n  background-color: {t['cmd']};\n  border-bottom-color: {t['cmd_b']};\n}}"
        )
        sidebar = (
            f"window.ox .sidebar {{\n  background-color: {t['side']};\n  box-shadow: inset -1px 0 {t['side_b']};\n}}\n"
            f"window.ox .sidebar list.places > row:hover {{\n  background-color: alpha(@accent_color, {t['sh']});\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {t['sh_b']}), inset 0 1px alpha(#ffffff, {t['sh_g']});\n}}\n"
            f"window.ox .sidebar list.places > row:selected,\nwindow.ox .sidebar list.places > row:active {{\n  background-color: alpha(@accent_color, {t['ss']});\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {t['ss_b']}), inset 0 1px alpha(#ffffff, {t['ss_g']});\n}}"
        )
        files = (
            f"window.ox .folder-pane, window.ox columnview.files, window.ox .details {{ background-color: {t['pane']}; }}\n"
            f"window.ox columnview.files > header > button {{ color: mix(@ox_muted, @accent_color, {t['ch']}); }}\n"
            f"window.ox columnview.files > header {{ border-bottom-color: {t['ch_b']}; }}\n"
            f"window.ox columnview.files > listview > row:hover,\nwindow.ox gridview.files > child:hover {{\n  background-color: alpha(@accent_color, {t['fh']});\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {t['fh_b']}), inset 0 1px alpha(#ffffff, {t['fh_g']});\n}}\n"
            f"window.ox columnview.files > listview > row:selected,\nwindow.ox columnview.files > listview > row:active,\nwindow.ox gridview.files > child:selected,\nwindow.ox gridview.files > child:active {{\n  background-color: alpha(@accent_color, {t['fs']});\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {t['fs_b']}), inset 0 1px alpha(#ffffff, {t['fs_g']});\n}}\n"
            f"window.ox columnview.files > listview > row:selected:hover,\nwindow.ox gridview.files > child:selected:hover {{ background-color: alpha(@accent_color, {t['fsh']}); }}\n"
            f"window.ox .details {{ border-left-color: {t['ch_b']}; }}"
        )
        status_extra = "" if dark else "\n  min-height: 26px;\n  padding-top: 2px;\n  padding-bottom: 2px;"
        status = f"window.ox .statusbar {{\n  background-color: {t['st']};\n  border-top-color: {t['st_b']};\n  box-shadow: inset 0 1px alpha(#ffffff, {t['st_s']});{status_extra}\n}}"
        if not dark:
            status += "\nwindow.ox .statusbar label {\n  padding-top: 2px;\n  padding-bottom: 2px;\n  line-height: 1.25;\n}"
        if dark:
            return (
                "@media (prefers-color-scheme: dark) {\n"
                + _indent("\n".join([tab_block, inact, flares, caps]) + "\n\n" + "\n".join([nav_cmd, sidebar, files, status]), "  ")
                + "\n}"
            )
        return (
            "/* Tab in front: frosted near-white glass that flows into the chrome bridge below. */\n" + tab_block + "\n"
            "/* Inactive tabs: clear glass with a faint white frost and a 1px top specular on hover. */\n" + inact + "\n" + flares + "\n" + caps + "\n"
            "window.ox .ox-titlebar button.caption.close:hover { background-color: @ox_critical_fill; color: @ox_on_critical; }\n\n"
            "/* ---- Chrome bridge: navigation row + command bar. ---- */\n" + nav_cmd + "\n"
            "window.ox .address, window.ox .search-wrap, window.ox entry.address {\n  border-color: alpha(mix(@accent_color, @view_bg_color, 0.45), 0.70);\n}\n\n"
            "/* ---- Navigation sidebar: Vista/Win7 nav-pane wash, accent-derived. ---- */\n" + sidebar + "\n\n"
            "/* ---- Content pane: neutral canvas from @view_bg_color; glassy Aero selection. ---- */\n" + files + "\n\n"
            "/* ---- Status bar: harmonising bottom band above the bottom glass rim. ---- */\n" + status + "\n\n"
            "/* ---- Dialogs stay opaque Fluent surfaces. ---- */\nwindow.ox.ox-dialog, window.ox.ox-dialog:backdrop { background-color: @ox_bg; }"
        )
    return core(False) + "\n\n" + core(True)

def _render_qss_scrollbars():
    axes = (
        ("vertical", "x1:0, y1:0, x2:1, y2:0", "width: 16px;", "margin: 16px 0 16px 0;", "border-left: 1px solid #cdd7db;", "min-height: 32px;", "height: 15px;", "bottom", "top"),
        ("horizontal", "x1:0, y1:0, x2:0, y2:1", "height: 17px;", "margin: 0 17px 0 17px;", "border-top: 1px solid #cdd7db;", "min-width: 32px;", "width: 16px;", "right", "left"),
    )
    return "\n\n".join(
        f"QScrollBar:{a} {{\n    background: qlineargradient({hd},\n        stop:0 #e5e5e5, stop:0.20 #f0f0f0, stop:1 #f0f0f0);\n    {dim}\n    {m}\n    {edge}\n}}\n\n"
        f"QScrollBar::handle:{a} {{\n    background: qlineargradient({hd},\n        stop:0 #f2f2f2, stop:0.45 #f2f2f2, stop:0.46 #ebebeb, stop:1 #cfcfcf);\n    {md}\n    margin: 1px;\n    border: 1px solid #8e8f8f;\n    border-radius: 3px;\n}}\n\n"
        f"QScrollBar::handle:{a}:hover {{\n    background: qlineargradient({hd},\n        stop:0 #eaf6fd, stop:0.45 #eaf6fd, stop:0.46 #bee6fd, stop:1 #bee6fd);\n    border: 1px solid #3c7fb1;\n}}\n\n"
        f"QScrollBar::handle:{a}:pressed {{\n    background: qlineargradient({hd},\n        stop:0 #c4e5f6, stop:0.45 #c4e5f6, stop:0.46 #98d1ef, stop:1 #98d1ef);\n    border: 1px solid #6d91ab;\n}}\n\n"
        f"QScrollBar::add-line:{a}, QScrollBar::sub-line:{a} {{\n    background: qlineargradient(x1:0, y1:0, x2:0, y2:1,\n        stop:0 #f2f2f2, stop:0.45 #f2f2f2, stop:0.46 #ebebeb, stop:1 #cfcfcf);\n    {bd}\n    border: 1px solid #8e8f8f;\n    border-radius: 2px;\n    subcontrol-origin: margin;\n}}\n\n"
        f"QScrollBar::add-line:{a} {{\n    subcontrol-position: {ap};\n}}\n\n"
        f"QScrollBar::sub-line:{a} {{\n    subcontrol-position: {sp};\n}}\n\n"
        f"QScrollBar::add-line:{a}:hover, QScrollBar::sub-line:{a}:hover {{\n    background: qlineargradient(x1:0, y1:0, x2:0, y2:1,\n        stop:0 #eaf6fd, stop:0.45 #eaf6fd, stop:0.46 #bee6fd, stop:1 #bee6fd);\n    border: 1px solid #3c7fb1;\n}}\n\n"
        f"QScrollBar::add-line:{a}:pressed, QScrollBar::sub-line:{a}:pressed {{\n    background: qlineargradient(x1:0, y1:0, x2:0, y2:1,\n        stop:0 #c4e5f6, stop:0.45 #c4e5f6, stop:0.46 #98d1ef, stop:1 #98d1ef);\n    border: 1px solid #6d91ab;\n}}"
        for a, hd, dim, m, edge, md, bd, ap, sp in axes
    )

def _render_qss_sliders():
    axes = (
        ("horizontal", "sub-page", "height: 4px;", "x1:0, y1:0, x2:0, y2:1", "11px", "19px", "-8px 0"),
        ("vertical", "add-page", "width: 4px;", "x1:0, y1:0, x2:1, y2:0", "19px", "11px", "0 -8px"),
    )
    return "\n\n".join(
        f"QSlider::groove:{a} {{\n    {gd}\n    background: #e7eaea;\n    border: 1px solid #b0b6ba;\n    border-radius: 2px;\n}}\n\n"
        f"QSlider::{pg}:{a} {{\n    background: qlineargradient({dr},\n        stop:0 #68b3db, stop:1 #3c7fb1);\n    border: 1px solid #3c7fb1;\n    border-radius: 2px;\n}}\n\n"
        f"QSlider::handle:{a} {{\n    width: {w};\n    height: {h};\n    margin: {mg};\n    background: qlineargradient({dr},\n        stop:0 #f2f2f2, stop:0.45 #f2f2f2, stop:0.46 #ebebeb, stop:1 #cfcfcf);\n    border: 1px solid #8e8f8f;\n    border-radius: 2px;\n}}\n\n"
        f"QSlider::handle:{a}:hover {{\n    background: qlineargradient({dr},\n        stop:0 #eaf6fd, stop:0.45 #eaf6fd, stop:0.46 #bee6fd, stop:1 #a7d9f5);\n    border: 1px solid #3c7fb1;\n}}\n\n"
        f"QSlider::handle:{a}:pressed {{\n    background: qlineargradient({dr},\n        stop:0 #c4e5f6, stop:0.50 #98d1ef, stop:1 #68b3db);\n    border: 1px solid #6d91ab;\n}}"
        for a, pg, gd, dr, w, h, mg in axes
    )

def _render_gtk_smodglow(selectors):
    base = ",\n".join(selectors)
    minmax_base = ",\n".join(f"{sel}.{cls}" for sel in selectors for cls in ("minimize", "maximize"))
    close_base = ",\n".join(f"{sel}.close" for sel in selectors)
    minmax = ",\n".join(f"{sel}.{cls}:hover" for sel in selectors for cls in ("minimize", "maximize"))
    close = ",\n".join(f"{sel}.close:hover" for sel in selectors)
    return (
        "/* ---- AeroThemePlasma smodglow caption-button hover glow (GTK) ----\n"
        " * Mirrors caption-glow-{minimize,maximize,close}.png (~8-9px outer reach, 100ms OutQuad). */\n"
        f"{base} {{\n"
        "  transition: box-shadow 100ms cubic-bezier(0.333, 0.667, 0.667, 1);\n"
        "}\n"
        f"{minmax_base} {{\n"
        "  box-shadow:\n"
        "    0 0 3px 1px rgba(97, 206, 251, 0),\n"
        "    0 0 7px 3px rgba(97, 206, 251, 0),\n"
        "    0 0 10px 5px rgba(93, 202, 254, 0);\n"
        "}\n"
        f"{minmax} {{\n"
        "  box-shadow:\n"
        "    0 0 3px 1px rgba(97, 206, 251, 0.85),\n"
        "    0 0 7px 3px rgba(97, 206, 251, 0.45),\n"
        "    0 0 10px 5px rgba(93, 202, 254, 0.18);\n"
        "}\n"
        f"{close_base} {{\n"
        "  box-shadow:\n"
        "    0 0 3px 1px rgba(251, 128, 99, 0),\n"
        "    0 0 7px 3px rgba(252, 129, 97, 0),\n"
        "    0 0 10px 5px rgba(254, 130, 98, 0);\n"
        "}\n"
        f"{close} {{\n"
        "  box-shadow:\n"
        "    0 0 3px 1px rgba(251, 128, 99, 0.80),\n"
        "    0 0 7px 3px rgba(252, 129, 97, 0.42),\n"
        "    0 0 10px 5px rgba(254, 130, 98, 0.16);\n"
        "}"
    )

# Accent-derived GTK split-gloss gradients (live from @accent_bg_color + @view_bg_color / @window_bg_color).
STATIC_TOKENS = {
    "@BTN@": "button:not(.flat):not(.circular):not(.titlebutton):not(.link):not(.disclosure-button):not(.color):not(.suggested-action):not(.destructive-action)",
    "@GTK_REST@": "linear-gradient(to bottom, mix(@window_bg_color, @view_bg_color, 0.15) 0%, mix(@window_bg_color, @view_bg_color, 0.15) 45%, mix(@window_bg_color, @window_fg_color, 0.02) 45%, mix(@window_bg_color, @window_fg_color, 0.14) 100%)",
    "@GTK_HOVER@": "linear-gradient(to bottom, mix(@view_bg_color, @accent_bg_color, 0.12) 0%, mix(@view_bg_color, @accent_bg_color, 0.12) 45%, mix(@view_bg_color, @accent_bg_color, 0.30) 45%, mix(@view_bg_color, @accent_bg_color, 0.42) 100%)",
    "@GTK_PRESS@": "linear-gradient(to bottom, mix(@view_bg_color, @accent_bg_color, 0.16) 0%, mix(@view_bg_color, @accent_bg_color, 0.32) 30%, mix(@view_bg_color, @accent_bg_color, 0.32) 50%, mix(@view_bg_color, @accent_bg_color, 0.52) 50%, mix(@view_bg_color, @accent_bg_color, 0.72) 100%)",
    "@GTK_REST46@": "linear-gradient(to bottom, mix(@window_bg_color, @view_bg_color, 0.15) 0%, mix(@window_bg_color, @view_bg_color, 0.15) 45%, mix(@window_bg_color, @window_fg_color, 0.02) 46%, mix(@window_bg_color, @window_fg_color, 0.14) 100%)",
    "@GTK_HOVER46@": "linear-gradient(to bottom, mix(@view_bg_color, @accent_bg_color, 0.12) 0%, mix(@view_bg_color, @accent_bg_color, 0.12) 45%, mix(@view_bg_color, @accent_bg_color, 0.30) 46%, mix(@view_bg_color, @accent_bg_color, 0.42) 100%)",
    "@AERO_MAX_BAR@": "linear-gradient(\n    to bottom,\n    mix(@view_bg_color, @accent_bg_color, 0.25) 0%,\n    mix(@view_bg_color, @accent_bg_color, 0.45) 48%,\n    mix(@view_bg_color, @accent_bg_color, 0.55) 100%\n  )",
    "@AERO_MAX_BAR_BACKDROP@": "linear-gradient(\n    to bottom,\n    mix(@view_bg_color, @accent_bg_color, 0.10) 0%,\n    mix(@view_bg_color, @accent_bg_color, 0.18) 50%,\n    mix(@view_bg_color, @accent_bg_color, 0.26) 100%\n  )",
    "@QSS_REST@": "qlineargradient(x1:0, y1:0, x2:0, y2:1,\n        stop:0 #f2f2f2, stop:0.45 #f2f2f2, stop:0.46 #ebebeb, stop:1 #cfcfcf)",
    "@QSS_HOVER@": "qlineargradient(x1:0, y1:0, x2:0, y2:1,\n        stop:0 #eaf6fd, stop:0.45 #eaf6fd, stop:0.46 #bee6fd, stop:1 #a7d9f5)",
    "@QSS_PRESS@": "qlineargradient(x1:0, y1:0, x2:0, y2:1,\n        stop:0 #e5f4fc, stop:0.30 #c4e5f6, stop:0.50 #c4e5f6, stop:0.51 #98d1ef, stop:1 #68b3db)",
    "@QSS_INPUT_REST@": "border-top-color: #abadb3;\n    border-right-color: #dbdfe6;\n    border-bottom-color: #e3e9ef;\n    border-left-color: #e2e3ea;",
    "@QSS_INPUT_HOVER@": "border-top-color: #5794bf;\n    border-right-color: #b7d5ea;\n    border-bottom-color: #c7e2f1;\n    border-left-color: #c5daed;",
    "@QSS_INPUT_FOCUS@": "border-top-color: #3d7bad;\n    border-right-color: #a4c9e3;\n    border-bottom-color: #b7d9ed;\n    border-left-color: #b5cfe7;",
    "@QSS_SCROLLBARS@": _render_qss_scrollbars(),
    "@QSS_SLIDERS@": _render_qss_sliders(),
    "@AERO_GTK3_PALETTE_LIGHT@": _render_gtk3_palette(False),
    "@AERO_GTK3_PALETTE_DARK@": _render_gtk3_palette(True),
    "@AERO_GTK4_GLOBAL_PALETTE@": _render_gtk4_global_palette(),
    "@AERO_GTK4_OX_PALETTE@": _render_gtk4_ox_palette(),
    "@AERO_SMODGLOW_GTK3@": _render_gtk_smodglow(("headerbar button.titlebutton", "headerbar windowcontrols button", ".titlebar button.titlebutton")),
}

CSS_QSS_FILES = (
    "gtk-aero-scrollbars.css", "gtk-aero-csd-glass.css", "gtk-aero-csd-native.css",
    "gtk3-aero-palette.css", "gtk3-aero-palette-dark.css", "gtk4-aero-ssd.css",
    "firefox-aero-userChrome.css", "qt-aero-scrollbars.qss", "qt-aero-global.qss",
)

def render_text(text, captions_dir, band):
    tokens = {
        **STATIC_TOKENS,
        "@AERO_CAPTION_H@": str(band["height"]),
        "@AERO_CAPTIONS_GTK3@": _render_captions_gtk3(band),
        "@AERO_CAPTIONS_GTK4@": _render_captions_gtk4(band),
        "@AERO_CAPTIONS_FF@": _render_captions_ff(band),
        "@AERO_CAPTIONS_DIR@": captions_dir,
    }
    for k, v in tokens.items():
        if k in text:
            text = text.replace(k, v)
    return text

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", default=os.path.dirname(os.path.abspath(__file__)))
    ap.add_argument("--out", required=True)
    ap.add_argument("--captions-dir", default="@AERO_CAPTIONS_DIR@")
    ap.add_argument("--cosmic-theme-only", action="store_true")
    args = ap.parse_args()
    if args.cosmic_theme_only:
        render_cosmic_theme(args.out)
        return
    os.makedirs(args.out, exist_ok=True)
    band = load_caption_band(args.src)
    with open(os.path.join(args.out, "caption-band.json"), "w", encoding="utf-8") as f:
        json.dump({k: band[k] for k in ("min_w", "max_w", "close_w", "height", "top_pad")}, f, indent=2)
        f.write("\n")
    themes = (("Light", _build_light_theme()), ("Dark", _build_upstream_dark_theme()))
    render_cosmic_theme(os.path.join(args.out, "cosmic-theme"), themes)
    render_supporting_configs(args.out, themes[0][1][0], themes[1][1][0])
    for name in CSS_QSS_FILES:
        with open(os.path.join(args.src, name), encoding="utf-8") as f:
            rendered = render_text(f.read(), args.captions_dir, band)
        with open(os.path.join(args.out, name), "w", encoding="utf-8") as f:
            f.write(rendered)

if __name__ == "__main__":
    sys.exit(main())
