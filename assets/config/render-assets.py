#!/usr/bin/env python3
"""Render COSMIC Aerospace theme configs (COSMIC Theme v2, GTK 3/4, Qt QSS, Firefox)."""
import argparse
import json
import os
import sys

# --- COSMIC Theme v2 single source of truth (Light, Dark, and derived Builders) ---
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

def _ron_block(pairs, indent="    "):
    return "(\n" + "".join(f"{indent}{k}: {v},\n" for k, v in pairs) + indent[:-4] + ")"

def _ron_str_block(keys, vals, indent="    "):
    return _ron_block([(k, f'"{v}"') for k, v in zip(keys, vals)], indent)

def _ron_container(base, comp, divider, on, small_widget):
    inner = _ron_str_block(COMP_KEYS, comp, "        ")
    return f'(\n    base: "{base}",\n    component: {inner},\n    divider: "{divider}",\n    on: "{on}",\n    small_widget: "{small_widget}",\n)'

def _font_ron(family):
    return f'(\n    family: "{family}",\n    weight: Normal,\n    stretch: Normal,\n    style: Normal,\n)'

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
    "cursor_theme": 'Some("Win7OS-cursors")', "font": _font_ron("Segoe UI"),
    "frosted": "Low", "frosted_applets": "true", "frosted_maximized_apps": "false",
    "frosted_panel": "true", "frosted_system_interface": "true", "frosted_windows": "false",
    "gaps": "(0, 8)", "icon_theme": '"Windows 7 Aero"', "mono_font": _font_ron("Cascadia Mono"),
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

THEMES = {
    "Light": {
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
        "button_div_overrides": {},
        "containers": {
            "background": ("#F0F0F0FF", ("#F7F7F7FF", "#E6ECF5FF", "#98D1EFFF", "#CCE4FCFF", "#0066CCFF", "#3C7FB1FF", "#ABADB3FF", "#000000FF", "#F4F4F480", "#838383FF", "#AADDFAFF", "#ADB2B5FF"), "#CDD7DBFF", "#000000FF", "#EBEBEBDF"),
            "primary": ("#FFFFFFFF", ("#F7F7F7FF", "#EAF6FDFF", "#98D1EFFF", "#CCE4FCFF", "#0066CCFF", "#3C7FB1FF", "#ABADB3FF", "#000000FF", "#F4F4F480", "#838383FF", "#3C7FB1FF", "#ADB2B5FF"), "#CFCFCFFF", "#000000FF", "#F0F0F0AA"),
            "secondary": ("#F1F4FAFF", ("#F0F0F0FF", "#EAF6FDFF", "#98D1EFFF", "#CCE4FCFF", "#0066CCFF", "#3C7FB1FF", "#ABADB3FF", "#000000FF", "#F4F4F480", "#838383FF", "#8E8F8FFF", "#ADB2B5FF"), "#CDD7DBFF", "#000000FF", "#E6EAF6AA"),
        },
        "transparent": {
            "background": ("#FFFFFFFF", {0: "#FFFFFFFF", 1: "#E6ECF5FF", 2: "#98D1EFFF", 3: "#CCE4FCFF", 8: "#F4F4F480"}, "#CDD7DBFF", "#DCE4ECFF"),
            "primary": ("#F8FAFCFF", {0: "#F8FAFCFF", 1: "#EAF6FDFF", 2: "#98D1EFFF", 3: "#CCE4FCFF", 6: "#CDD7DBFF", 8: "#F4F4F480", 10: "#3C7FB1FF", 11: "#ADB2B5FF"}, "#CDD7DBFF", None),
            "secondary": ("#F1F4FAFF", {0: "#F0F0F0FF", 1: "#EAF6FDFF", 2: "#98D1EFFF", 3: "#CCE4FCFF", 6: "#CDD7DBFF", 8: "#F4F4F480", 10: "#8E8F8FFF", 11: "#ADB2B5FF"}, "#CDD7DBFF", None),
        },
    },
    "Dark": {
        "scalars": {"name": '"COSMIC Aerospace Dark"', "is_dark": "true", "accent_text": 'Some("#F4F9FFFF")', "control_tint": 'Some("#2B3544FF")', "shade": '"#00000052"'},
        "palette": (
            "COSMIC Dark", "#EE6D56FF", "#0BD82CFF", "#FF9C00FF", "#181D24FF", "#1F252EFF",
            "#000000FF", "#10141AFF", "#161B22FF", "#1E252FFF", "#2B3544FF", "#354356FF",
            "#556378FF", "#8897ACFF", "#B8C4D4FF", "#DCE4EEFF", "#FFFFFFFF",
            "#3AA0FFFF", "#A1C0EBFF", "#E79CFEFF", "#FF9CB1FF", "#EE6D56FF", "#FF9C00FF",
            "#E6DF1BFF", "#0BD82CFF", "#CABAB4FF", "#9B8E8AFF", "#FF9C00FF", "#FEDB40FF",
            "#74B8FCFF", "#CF7DFFFF", "#F93A83FF", "#3E88FFFF",
        ),
        "components": {
            "accent": ("#3AA0FFFF", "#52B0FFFF", "#267FD4FF", "#2E8CE6FF", "#72C2FFFF", "#3AA0FFFF", "#FFFFFF33", "#000000FF", "#3AA0FF80", "#00000080", "#7CC4FFFF", "#7CC4FF66"),
            "button": ("#FFFFFF14", "#FFFFFF22", "#FFFFFF30", "#2E4764CC", "#72C2FFFF", "#3AA0FFFF", "#FFFFFF24", "#F2F6FAFF", "#FFFFFF0A", "#DCE4EEA6", "#FFFFFF38", "#FFFFFF1C"),
            "destructive": ("#EE6D56FF", "#FB9D8BFF", "#D54F36FF", "#FB9D8BFF", "#72C2FFFF", "#3AA0FFFF", "#000000FF", "#000000FF", "#EE6D5680", "#00000080", "#EE6D56FF", "#EE6D5680"),
            "icon_button": ("#00000000", "#FFFFFF20", "#FFFFFF30", "#FFFFFF28", "#F2F6FAFF", "#3AA0FFFF", "#FFFFFF24", "#F2F6FAFF", "#00000000", "#B8C4D480", "#FFFFFF48", "#FFFFFF14"),
            "link_button": ("#00000000", "#3AA0FF26", "#2E5C8F55", "#00000000", "#72C2FFFF", "#3AA0FFFF", "#3AA0FF40", "#72C2FFFF", "#00000000", "#3AA0FF80", "#7CB4E066", "#7CB4E033"),
            "list_button": ("#00000000", "#2B3544FF", "#354356FF", "#2E4764CC", "#72C2FFFF", "#3AA0FFFF", "#FFFFFF24", "#F2F6FAFF", "#00000000", "#B8C4D4A6", "#7CB4E066", "#FFFFFF1C"),
            "success": ("#0BD82CFF", "#2EE64AFF", "#0AA822FF", "#2EE64AFF", "#72C2FFFF", "#3AA0FFFF", "#000000FF", "#000000FF", "#0BD82C80", "#00000080", "#0BD82CFF", "#0BD82C80"),
            "text_button": ("#00000000", "#2B3544FF", "#354356FF", "#2E476488", "#72C2FFFF", "#3AA0FFFF", "#FFFFFF24", "#F2F6FAFF", "#00000000", "#B8C4D480", "#FFFFFF38", "#FFFFFF14"),
            "warning": ("#FF9C00FF", "#FFB338FF", "#CC7D00FF", "#FFB338FF", "#72C2FFFF", "#3AA0FFFF", "#000000FF", "#000000FF", "#FF9C0080", "#00000080", "#FF9C00FF", "#FF9C0080"),
        },
        "button_div_overrides": {"destructive": "#030303FF", "success": "#030303FF", "warning": "#FFFFFFFF"},
        "containers": {
            "background": ("#181D24FF", ("#202630FF", "#2B3544FF", "#354356FF", "#2E4764FF", "#72C2FFFF", "#3AA0FFFF", "#FFFFFF24", "#F2F6FAFF", "#20263080", "#B8C4D4A6", "#FFFFFF38", "#FFFFFF1C"), "#FFFFFF24", "#F2F6FAFF", "#323B48FF"),
            "primary": ("#1F252EFF", ("#252D38FF", "#2B3544FF", "#354356FF", "#2E4764FF", "#72C2FFFF", "#3AA0FFFF", "#FFFFFF24", "#F2F6FAFF", "#252D3880", "#B8C4D4A6", "#FFFFFF38", "#FFFFFF1C"), "#FFFFFF24", "#F2F6FAFF", "#384352FF"),
            "secondary": ("#272F3BFF", ("#2D3644FF", "#354356FF", "#3E4E64FF", "#2E4764FF", "#72C2FFFF", "#3AA0FFFF", "#FFFFFF24", "#FFFFFFFF", "#2D364480", "#B8C4D4A6", "#FFFFFF38", "#FFFFFF1C"), "#FFFFFF24", "#FFFFFFFF", "#404C5DFF"),
        },
        "transparent": {
            "background": ("#161B22FF", {0: "#161B22FF", 1: "#2B3544FF", 2: "#354356FF", 3: "#2E4764FF", 8: "#1E252F80"}, "#FFFFFF24", "#323B48FF"),
            "primary": ("#1E252FFF", {0: "#1E252FFF", 1: "#2B3544FF", 2: "#354356FF", 3: "#2E4764FF", 8: "#1E252F80"}, "#FFFFFF24", None),
            "secondary": ("#262F3CFF", {0: "#262F3CFF", 1: "#354356FF", 2: "#3E4E64FF", 3: "#2E4764FF", 8: "#262F3C80"}, "#FFFFFF24", None),
        },
    },
}

def render_cosmic_theme(out_root):
    for mode, spec in THEMES.items():
        pal_ron = _ron_str_block(PALETTE_KEYS, spec["palette"])
        full = {**SHARED_THEME_FILES, "is_high_contrast": "false", **spec["scalars"], "palette": pal_ron}
        for name, vals in spec["components"].items():
            full[name] = _ron_str_block(COMP_KEYS, vals)
        for bn in ("accent", "destructive", "success", "warning"):
            vals = spec["components"][bn]
            div = spec["button_div_overrides"].get(bn)
            full[f"{bn}_button"] = _ron_str_block(COMP_KEYS, vals[:6] + (div,) + vals[7:] if div else vals)
        for name, (b, comp, dv, on, sw) in spec["containers"].items():
            full[name] = _ron_container(b, comp, dv, on, sw)
            ba, ca, tdv, tsw = spec["transparent"][name]
            full[f"transparent_{name}"] = _ron_container(ba if ba.startswith("#") else b[:7] + ba, _with_alphas(comp, ca), tdv or dv, on, tsw or sw)
        builder = {
            **SHARED_THEME_FILES, "palette": f"{mode}({pal_ron})", "neutral_tint": spec["scalars"]["control_tint"],
            "bg_color": f'Some("{spec["containers"]["background"][0]}")',
            "primary_container_bg": f'Some("{spec["containers"]["primary"][0]}")',
            "secondary_container_bg": f'Some("{spec["containers"]["secondary"][0]}")',
            **{k: f'Some("{spec["components"][k][0]}")' for k in ("accent", "destructive", "success", "warning")},
        }
        for ns, files in ((f"com.system76.CosmicTheme.{mode}", full), (f"com.system76.CosmicTheme.{mode}.Builder", builder)):
            v2 = os.path.join(out_root, ns, "v2")
            os.makedirs(v2, exist_ok=True)
            for k, v in files.items():
                with open(os.path.join(v2, k), "w", encoding="utf-8") as f:
                    f.write(v + "\n")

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
    # Upstream `NavButtonProviderGtk::RedrawImages` computes:
    #   needed_height = H + margin.top + margin.bottom
    #   scale = min(1.0, top_area_height / needed_height)
    #   y_bottom = round((top_area_height + H + margin.top - margin.bottom) / 2)
    # Setting H = band["height"] (20 DIP) with zero-sum vertical margins
    # (-v_shift, +v_shift) keeps needed_height == H <= band_h, so scale == 1.0
    # (full unscaled 29/27/48 widths) for every headerbar >= H (including 24 DIP
    # OWA windows), while shifting the invisible GTK hit-box upward so
    # y_bottom <= band_h up to 46 DIP (zero ghost clicks below the band).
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
    # Reserve exact caption cluster width for cosmic-comp's compositor-owned captions.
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
    # Reserve exact caption cluster width for cosmic-comp's compositor-owned captions.
    widths = {"min": band["min_w"], "max": band["max_w"], "restore": band["max_w"], "close": band["close_w"]}
    return "\n\n".join(
        f".titlebar-{k} {{\n  min-width: {widths[k]}px !important;\n"
        f"  width: {widths[k]}px !important;\n}}"
        for k in ("min", "max", "restore", "close")
    )

# Shared Aero homogenous light/dark accent-mix tokens reused across GTK3, GTK4, and OpenXplorer.
PALETTE_BASE = {
    False: dict(
        chrome="mix(#fbfcfd, @accent_color, 0.07)", chrome_bd="mix(#fbfcfd, @accent_color, 0.05)",
        side="mix(#f8fafb, @accent_color, 0.09)", view="mix(#ffffff, @accent_color, 0.015)",
        status="mix(#f8fafb, @accent_color, 0.07)", spec="0.90", status_spec="0.80",
        line="alpha(mix(@accent_color, #ffffff, 0.55), 0.55)",
        status_line="alpha(mix(@accent_color, #ffffff, 0.55), 0.50)",
        sep="alpha(mix(@accent_color, #ffffff, 0.50), 0.55)",
        ha="0.13", hb="0.27", hg="0.68", sa="0.23", sb="0.44", sg="0.72",
    ),
    True: dict(
        chrome="mix(#202020, @accent_color, 0.10)", chrome_bd="mix(#202020, @accent_color, 0.07)",
        side="mix(#191919, @accent_color, 0.10)", view="mix(#191919, @accent_color, 0.04)",
        status="mix(#191919, @accent_color, 0.08)", spec="0.16", status_spec="0.10",
        line="alpha(mix(@accent_color, #000000, 0.35), 0.70)",
        status_line="alpha(mix(@accent_color, #000000, 0.30), 0.70)",
        sep="alpha(mix(@accent_color, #000000, 0.30), 0.70)",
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
    # Derive GTK 3 surface fills dynamically from upstream adw-gtk3 semantic tokens
    # mixed with the live COSMIC @accent_color (Win7Aero PRIORITY_THEME=200).
    chrome = "mix(@headerbar_bg_color, @accent_color, 0.10)" if dark else "mix(@headerbar_bg_color, @accent_color, 0.07)"
    chrome_bd = "mix(@headerbar_backdrop_color, @accent_color, 0.07)" if dark else "mix(@headerbar_backdrop_color, @accent_color, 0.05)"
    side = "mix(@window_bg_color, @accent_color, 0.10)" if dark else "mix(@window_bg_color, @accent_color, 0.09)"
    view = "mix(@view_bg_color, @accent_color, 0.04)" if dark else "mix(@view_bg_color, @accent_color, 0.015)"
    status = "mix(@window_bg_color, @accent_color, 0.08)" if dark else "mix(@window_bg_color, @accent_color, 0.07)"
    cb = f"border-bottom: 1px solid {b['line']};"
    st_b = f"border-top: 1px solid {b['status_line']};"
    rules = [
        f"{S['chrome']} {{\n  background-color: {chrome};\n  background-image: none;\n  box-shadow: inset 0 1px alpha(#ffffff, {b['spec']});\n}}",
        f"{S['chrome_b']} {{\n  {cb}\n}}",
        f"{S['chrome_bd']} {{\n  background-color: {chrome_bd};\n}}",
        f"{S['side']} {{\n  background-color: {side};\n}}",
        f"{S['view']} {{\n  background-color: {view};\n}}",
        f"{S['hov']} {{\n  background-color: alpha(@accent_color, {b['ha']});\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {b['hb']}), inset 0 1px alpha(#ffffff, {b['hg']});\n}}",
        f"{S['sel']} {{\n  background-color: alpha(@accent_color, {b['sa']});\n  color: inherit;\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {b['sb']}), inset 0 1px alpha(#ffffff, {b['sg']});\n}}",
        f"separator {{\n  background-color: {b['sep']};\n}}",
        f"notebook > header {{\n  background-color: {chrome_bd};\n  border-color: {b['line']};\n}}",
        f"notebook > header tab:checked {{\n  background-color: {view};" + ("\n  box-shadow: inset 0 2px alpha(@accent_color, 0.55);" if not dark else "") + "\n}",
        f"{S['stat']} {{\n  background-color: {status};\n  {st_b}\n  box-shadow: inset 0 1px alpha(#ffffff, {b['status_spec']});\n}}",
        f"{S['opaque']} {{\n  background-color: @window_bg_color;\n}}",
    ]
    if dark:
        return "\n".join(rules)
    return (
        "/* Headerbars, toolbars, menubars, pathbars: accent-tinted Aero mist + 1px top specular. */\n" + "\n".join(rules[:3]) + "\n\n"
        "/* Sidebar wash (Vista/Win7 nav pane). */\n" + rules[3] + "\n\n"
        "/* Content canvas, barely accent-cooled. */\n" + rules[4] + "\n\n"
        "/* Translucent accent glass hover / selection pills: 1px border + top inner gloss. */\n" + rules[5] + "\n" + rules[6] + "\n"
        f"{S['sel_bd']} {{\n  background-color: alpha(@accent_color, 0.14);\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, 0.27);\n}}\n\n"
        "/* Accent-tinted dividers, notebook tabs and statusbars. */\n" + rules[7] + "\n" + rules[8] + "\n"
        "notebook > header tab {\n  border-color: alpha(mix(@accent_color, #ffffff, 0.55), 0.45);\n}\n" + rules[9] + "\n" + rules[10] + "\n\n"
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
            sb_bd="mix(#191919, @accent_color, 0.07)" if dark else "mix(#f8fafb, @accent_color, 0.06)",
            sb2="mix(#1c1c1c, @accent_color, 0.09)" if dark else "mix(#f8fafb, @accent_color, 0.07)",
            vw=b["view"], hl=b["line"],
            rb="alpha(mix(@accent_color, #ffffff, 0.35), 0.18)" if dark else "alpha(mix(@accent_color, #000000, 0.35), 0.22)",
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
            f"@define-color secondary_sidebar_bg_color {t['sb2']};", f"@define-color view_bg_color {t['vw']};",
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
            "/* Named colours used by GTK 4 / libadwaita theme rules. */\n" + defs,
            "/* libadwaita CSS variables. */\n" + root,
            "/* Headerbar / navigation mist with a 1px top specular. */\n" + rules[0],
            "/* Sidebar wash (Vista/Win7 nav pane). */\n" + rules[1],
            "/* Content canvas, barely accent-cooled. */\n" + rules[2],
            "/* Translucent accent glass hover / selection pills: 1px border + top inner gloss. */\n" + rules[3],
            "/* Accent-tinted dividers, status and action bars. */\n" + rules[4],
            "/* Dialogs, popovers and menus stay opaque and legible. */\ndialog .dialog-vbox,\npopover > contents,\npopover.menu > contents {\n  background-color: @window_bg_color;\n}",
        ])
    return emit(False) + "\n\n" + emit(True)

def _render_gtk4_ox_palette():
    b0, b1 = PALETTE_BASE[False], PALETTE_BASE[True]
    T = {
        False: dict(tab="mix(#ffffff, @accent_color, 0.05)", ta="0.74", tab_sh="inset 0 1px alpha(#ffffff, 0.85), 0 -1px 2px alpha(shade(@accent_color, 0.45), 0.22)",
                    tab_bd="alpha(mix(#ffffff, @accent_color, 0.04), 0.60)", it_c="#0b1620", it_sh="0 0 3px alpha(#ffffff, 0.85), 0 1px 1px alpha(#ffffff, 0.70)",
                    it_h="alpha(#ffffff, 0.30)", it_hs="inset 0 1px alpha(#ffffff, 0.55)", it_bd="#14202a", tsep="0.45", cap="#101820", cap_h="0.34",
                    nav="@aero_ox_bridge", nav_s=b0["spec"], nav_b=b0["line"],
                    cmd=b0["chrome_bd"], cmd_b=b0["status_line"],
                    side=b0["side"], side_b="alpha(mix(@accent_color, #ffffff, 0.55), 0.45)",
                    sh="0.14", sh_b="0.28", sh_g="0.70", ss="0.24", ss_b="0.42", ss_g="0.75",
                    pane=b0["view"], ch="0.35", ch_b=b0["sep"],
                    fh="0.12", fh_b="0.26", fh_g="0.65", fs="0.22", fs_b="0.45", fs_g="0.70", fsh="0.28",
                    st=b0["status"], st_b=b0["status_line"], st_s=b0["status_spec"]),
        True: dict(tab="mix(#2b2b2b, @accent_color, 0.10)", ta="0.72", tab_sh="inset 0 1px alpha(#ffffff, 0.22), 0 -1px 2px alpha(#000000, 0.35)",
                   tab_bd="alpha(mix(#2b2b2b, @accent_color, 0.08), 0.58)", it_c="#f1f1f1", it_sh="0 0 3px alpha(#000000, 0.70), 0 1px 1px alpha(#000000, 0.55)",
                   it_h="alpha(#ffffff, 0.12)", it_hs="inset 0 1px alpha(#ffffff, 0.20)", it_bd="#d0d0d0", tsep="0.22", cap="#f1f1f1", cap_h="0.14",
                   nav=b1["chrome"], nav_s=b1["spec"], nav_b=b1["line"],
                   cmd="mix(#242424, @accent_color, 0.08)", cmd_b="alpha(mix(@accent_color, #000000, 0.35), 0.65)",
                   side=b1["side"], side_b="alpha(mix(@accent_color, #000000, 0.30), 0.60)",
                   sh="0.16", sh_b="0.30", sh_g="0.14", ss="0.28", ss_b="0.48", ss_g="0.18",
                   pane=b1["view"], ch="0.30", ch_b=b1["sep"],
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
                "/* ---- Dark appearance. OpenXplorer swaps its palette in place and sets GTK's dark\n"
                " * variant, so the dark tokens key off prefers-color-scheme. @accent_color is then the\n"
                " * dark COSMIC accent that COSMIC writes into gtk-4.0/gtk.css. ---- */\n"
                "@media (prefers-color-scheme: dark) {\n"
                + _indent("\n".join([tab_block, inact, flares, caps]) + "\n\n" + "\n".join([nav_cmd, sidebar, files, status]), "  ")
                + "\n}"
            )
        return (
            "/* Tab in front: frosted near-white glass that flows into the chrome bridge below. */\n" + tab_block + "\n"
            "/* Inactive tabs: clear glass with a faint white frost and a 1px top specular on hover. */\n" + inact + "\n" + flares + "\n" + caps + "\n"
            "window.ox .ox-titlebar button.caption.close:hover { background-color: @ox_critical_fill; color: @ox_on_critical; }\n\n"
            "/* ---- Chrome bridge: navigation row + command bar. Accent-shifted mist with a 1px\n * white specular hairline where it meets the glass tab strip. ---- */\n"
            "@define-color aero_ox_bridge mix(#fbfcfd, @accent_color, 0.07);\n" + nav_cmd + "\n"
            "window.ox .address, window.ox .search-wrap, window.ox entry.address {\n  border-color: alpha(mix(@accent_color, #ffffff, 0.45), 0.70);\n}\n\n"
            "/* ---- Navigation sidebar: Vista/Win7 nav-pane wash, accent-derived. ---- */\n" + sidebar + "\n\n"
            "/* ---- Content pane: clean canvas, barely accent-cooled; glassy Aero selection. ---- */\n" + files + "\n\n"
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
        " * smodglow paints a nine-slice halo from caption-glow-{minimize,maximize,close}.png\n"
        " * around the hovered caption button: 9px left/right (10px right for min/max) and 8px\n"
        " * top/bottom beyond the button, fading with OutQuad over\n"
        " * (int)(0.75 + qRound(100 * |progress - end|)) ms (100ms for a full hover).\n"
        " * GTK CSS has no pseudo-elements, and border-image cannot be faded independently of\n"
        " * the button face, so the halo is reproduced with layered outer box-shadows in the\n"
        " * texture colours (blue rgb(97,206,251) for minimize/maximize, warm rgb(251,128,99)\n"
        " * for close), spread to the same ~8-9px reach. box-shadow does not affect layout.\n"
        " * The rest rules declare the same shadow extents with alpha 0, so only the colour\n"
        " * alpha interpolates: GTK rounds fractional blur/spread values during a transition,\n"
        " * which otherwise shifts and blurs the background sprite by 1px at fractional scale.\n"
        " * Timing: 100ms cubic-bezier(0.333, 0.667, 0.667, 1) == quadratic OutQuad. */\n"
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

STATIC_TOKENS = {
    "@BTN@": "button:not(.flat):not(.circular):not(.titlebutton):not(.link):not(.disclosure-button):not(.color):not(.suggested-action):not(.destructive-action)",
    "@GTK_REST@": "linear-gradient(to bottom, #f2f2f2 0%, #f2f2f2 45%, #ebebeb 45%, #cfcfcf 100%)",
    "@GTK_HOVER@": "linear-gradient(to bottom, #eaf6fd 0%, #eaf6fd 45%, #bee6fd 45%, #a7d9f5 100%)",
    "@GTK_PRESS@": "linear-gradient(to bottom, #e5f4fc 0%, #c4e5f6 30%, #c4e5f6 50%, #98d1ef 50%, #68b3db 100%)",
    "@GTK_REST46@": "linear-gradient(to bottom, #f2f2f2 0%, #f2f2f2 45%, #ebebeb 46%, #cfcfcf 100%)",
    "@GTK_HOVER46@": "linear-gradient(to bottom, #eaf6fd 0%, #eaf6fd 45%, #bee6fd 46%, #a7d9f5 100%)",
    "@AERO_MAX_BAR@": "linear-gradient(\n    to bottom,\n    #cce3f9 0%,\n    #9ec8f0 48%,\n    #8bbde9 100%\n  )",
    "@AERO_MAX_BAR_BACKDROP@": "linear-gradient(\n    to bottom,\n    #eaf2fa 0%,\n    #dae7f4 50%,\n    #c8d9eb 100%\n  )",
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
    render_cosmic_theme(os.path.join(args.out, "cosmic-theme"))
    for name in CSS_QSS_FILES:
        with open(os.path.join(args.src, name), encoding="utf-8") as f:
            rendered = render_text(f.read(), args.captions_dir, band)
        with open(os.path.join(args.out, name), "w", encoding="utf-8") as f:
            f.write(rendered)
if __name__ == "__main__":
    sys.exit(main())
