#!/usr/bin/env python3
"""Render COSMIC Aerospace theme configs (COSMIC Theme v2, GTK 3/4, Qt QSS, Firefox)."""
import argparse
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
            "text_button": ("#00000000", "#00000000", "#3C7FB13D", "#BEE6FDFF", "#0066CCFF", "#5586A3FF", "#CDD7DBFF", "#000000FF", "#00000000", "#838383FF", "#3C7FB1FF", "#ADB2B5FF"),
            "warning": ("#FF9C00FF", "#FFB338FF", "#CC7D00FF", "#FFB338FF", "#0066CCFF", "#3C7FB1FF", "#000000FF", "#000000FF", "#FF9C0080", "#22222280", "#FF9C00FF", "#FF9C0080"),
        },
        "button_div_overrides": {},
        "containers": {
            "background": ("#F0F0F0FF", ("#F7F7F7FF", "#E6ECF5FF", "#98D1EFFF", "#CCE4FCFF", "#0066CCFF", "#3C7FB1FF", "#ABADB3FF", "#000000FF", "#F4F4F480", "#838383FF", "#AADDFAFF", "#ADB2B5FF"), "#CDD7DBFF", "#000000FF", "#EBEBEBDF"),
            "primary": ("#FFFFFFFF", ("#F7F7F7FF", "#EAF6FDFF", "#98D1EFFF", "#CCE4FCFF", "#0066CCFF", "#3C7FB1FF", "#ABADB3FF", "#000000FF", "#F4F4F480", "#838383FF", "#3C7FB1FF", "#ADB2B5FF"), "#CFCFCFFF", "#000000FF", "#F0F0F0AA"),
            "secondary": ("#F1F4FAFF", ("#F0F0F0FF", "#EAF6FDFF", "#98D1EFFF", "#CCE4FCFF", "#0066CCFF", "#3C7FB1FF", "#ABADB3FF", "#000000FF", "#F4F4F480", "#838383FF", "#8E8F8FFF", "#ADB2B5FF"), "#CDD7DBFF", "#000000FF", "#E6EAF6AA"),
        },
        "transparent": {
            "background": ("D8", {0: "CE", 1: "EB", 2: "F2", 3: "EE", 8: "67"}, "#4B6478B0", "#EBEBEBAA"),
            "primary": ("E6", {0: "DE", 1: "EB", 2: "F2", 3: "EE", 6: "E6", 8: "70", 10: "E6", 11: "CC"}, "#CFCFCFE6", None),
            "secondary": ("EB", {0: "E0", 1: "EB", 2: "F2", 3: "EE", 6: "E6", 8: "70", 10: "E6", 11: "CC"}, "#CDD7DBEB", None),
        },
    },
    "Dark": {
        "scalars": {"name": '"COSMIC Aerospace Dark"', "is_dark": "true", "accent_text": 'Some("#F4F9FFFF")', "control_tint": 'Some("#2D567EFF")', "shade": '"#00000052"'},
        "palette": (
            "COSMIC Dark", "#EE6D56FF", "#0BD82CFF", "#FF9C00FF", "#0F1E30FF", "#15283FFF",
            "#000000FF", "#07101BFF", "#0F1E30FF", "#172E47FF", "#254A73FF", "#2E5C8FFF",
            "#4A78A8FF", "#7CB4E0FF", "#B2D7F4FF", "#DCEEFBFF", "#FFFFFFFF",
            "#3AA0FFFF", "#A1C0EBFF", "#E79CFEFF", "#FF9CB1FF", "#EE6D56FF", "#FF9C00FF",
            "#E6DF1BFF", "#0BD82CFF", "#CABAB4FF", "#9B8E8AFF", "#FF9C00FF", "#FEDB40FF",
            "#74B8FCFF", "#CF7DFFFF", "#F93A83FF", "#3E88FFFF",
        ),
        "components": {
            "accent": ("#3AA0FFFF", "#52B0FFFF", "#267FD4FF", "#2E8CE6FF", "#72C2FFFF", "#3AA0FFFF", "#FFFFFF40", "#000000FF", "#3AA0FF80", "#00000080", "#7CC4FFFF", "#7CC4FF66"),
            "button": ("#4D88B83D", "#3AA0FF5C", "#2466A68C", "#2E5C8FCC", "#72C2FFFF", "#3AA0FFFF", "#6CA4D438", "#FFFFFFFF", "#4D88B820", "#D2E6F8A6", "#7CB4E066", "#7CB4E033"),
            "destructive": ("#EE6D56FF", "#FB9D8BFF", "#D54F36FF", "#FB9D8BFF", "#72C2FFFF", "#3AA0FFFF", "#000000FF", "#000000FF", "#EE6D5680", "#00000080", "#EE6D56FF", "#EE6D5680"),
            "icon_button": ("#00000000", "#C4E4FF42", "#8CC8FF5C", "#A8D8FF4D", "#F4F9FFFF", "#3AA0FFFF", "#6CA4D438", "#E8F4FFFF", "#00000000", "#B8D6F080", "#FFFFFF80", "#FFFFFF12"),
            "link_button": ("#00000000", "#3AA0FF26", "#2E5C8F55", "#00000000", "#72C2FFFF", "#3AA0FFFF", "#3AA0FF40", "#72C2FFFF", "#00000000", "#3AA0FF80", "#7CB4E066", "#7CB4E033"),
            "list_button": ("#00000000", "#254A73B8", "#2E5C8FD8", "#2E5C8FCC", "#72C2FFFF", "#3AA0FFFF", "#6CA4D438", "#F4F9FFFF", "#00000000", "#D2E6F8A6", "#7CB4E066", "#7CB4E033"),
            "success": ("#0BD82CFF", "#2EE64AFF", "#0AA822FF", "#2EE64AFF", "#72C2FFFF", "#3AA0FFFF", "#000000FF", "#000000FF", "#0BD82C80", "#00000080", "#0BD82CFF", "#0BD82C80"),
            "text_button": ("#00000000", "#00000000", "#8CC8FF3B", "#A8D8FF4D", "#72C2FFFF", "#3AA0FFFF", "#3AA0FF40", "#F4F9FFFF", "#00000000", "#B8D6F080", "#FFFFFF80", "#FFFFFF12"),
            "warning": ("#FF9C00FF", "#FFB338FF", "#CC7D00FF", "#FFB338FF", "#72C2FFFF", "#3AA0FFFF", "#000000FF", "#000000FF", "#FF9C0080", "#00000080", "#FF9C00FF", "#FF9C0080"),
        },
        "button_div_overrides": {"destructive": "#030303FF", "success": "#030303FF", "warning": "#FFFFFFFF"},
        "containers": {
            "background": ("#0F1E30FF", ("#172E47FF", "#254A73FF", "#2E5C8FFF", "#2E5C8FFF", "#72C2FFFF", "#3AA0FFFF", "#6CA4D438", "#F4F9FFFF", "#172E4780", "#D2E6F8A6", "#7CB4E066", "#7CB4E033"), "#6CA4D438", "#EBF5FFFF", "#1B345255"),
            "primary": ("#15283FFF", ("#1C3552FF", "#254A73FF", "#2E5C8FFF", "#2E5C8FFF", "#72C2FFFF", "#3AA0FFFF", "#6CA4D438", "#FFFFFFFF", "#1C355280", "#D2E6F8A6", "#7CB4E066", "#7CB4E033"), "#6CA4D438", "#F4F9FFFF", "#213E5E55"),
            "secondary": ("#1D3552FF", ("#234063FF", "#2B5380FF", "#35669CFF", "#2E5C8FFF", "#72C2FFFF", "#3AA0FFFF", "#6CA4D438", "#FFFFFFFF", "#23406380", "#D2E6F8A6", "#7CB4E066", "#7CB4E033"), "#6CA4D438", "#FFFFFFFF", "#26476B55"),
        },
        "transparent": {
            "background": ("D8", {0: "D0", 1: "DF", 2: "E8", 3: "E8", 8: "68"}, None, None),
            "primary": ("E6", {0: "DF", 1: "EB", 2: "F2", 3: "F2", 8: "70"}, None, None),
            "secondary": ("EB", {0: "E0", 1: "EB", 2: "F2", 3: "F2", 8: "70"}, None, None),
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
            full[f"transparent_{name}"] = _ron_container(b[:7] + ba, _with_alphas(comp, ca), tdv or dv, on, tsw or sw)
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
def _render_captions_gtk3(cdir):
    specs = (
        ("Minimize (29x20 logical, 2x PNG sprite)", "minimize", "min", 29, "-5px 14px 20px -3px", "0 14px 14px -3px", False),
        ("Maximize (27x20 logical, 2x PNG sprite)", "maximize", "max", 27, "-5px -3px 20px -3px", None, False),
        ("Restore when window is maximized (27x20 logical, 2x PNG sprite)", "maximize", "restore", None, None, "0 -3px 14px -3px", True),
        ("Close (48x20 logical, 2x PNG sprite)", "close", "close", 48, "-5px -3px 20px 0", "0 -3px 14px 0", False),
    )
    blocks = []
    for comment, cls, sp, w, mn, mm, is_max in specs:
        sel = f"{'window.maximized ' if is_max else ''}headerbar.header-bar.titlebar button.titlebutton.{cls}"
        body = ([f"  min-width: {w}px;"] if w else []) + ([f"  margin: {mn or mm};"] if (mn or is_max) else []) + [f'  background-image: url("file://{cdir}/{sp}_normal_2x.png");']
        parts = [f"/* {comment} */\n{sel} {{\n" + "\n".join(body) + "\n}"]
        if not is_max and mm: parts.append(f"window.maximized {sel} {{\n  margin: {mm};\n}}")
        parts += [
            f'{sel}:backdrop {{\n  background-image: url("file://{cdir}/{sp}_inactive_2x.png");\n}}',
            f'{sel}:hover,\n{sel}:backdrop:hover {{\n  background-image: url("file://{cdir}/{sp}_hover_2x.png");\n}}',
            f'{sel}:active,\n{sel}:backdrop:active {{\n  background-image: url("file://{cdir}/{sp}_pressed_2x.png");\n}}',
        ]
        blocks.append("\n\n".join(parts))
    return "\n\n".join(blocks)

def _render_captions_gtk4(cdir):
    specs = (
        ("window.ox:not(.ox-dialog) .ox-titlebar button.caption.minimize", "min", 29),
        ("window.ox:not(.ox-dialog) .ox-titlebar button.caption.maximize", "max", 27),
        ("window.ox:not(.ox-dialog).maximized .ox-titlebar button.caption.maximize", "restore", None),
        ("window.ox:not(.ox-dialog) .ox-titlebar button.caption.close", "close", 48),
    )
    return "\n\n".join("\n".join([
        f'{s} {{\n  min-width: {w}px;\n  margin-left: 0;\n  margin-right: 0;\n  background-image: url("file://{cdir}/{sp}_normal_2x.png");\n}}' if w else f'{s} {{ background-image: url("file://{cdir}/{sp}_normal_2x.png"); }}',
        f'{s}:backdrop {{ background-image: url("file://{cdir}/{sp}_inactive_2x.png"); }}',
        f'{s}:hover,\n{s}:backdrop:hover {{ background-image: url("file://{cdir}/{sp}_hover_2x.png"); }}',
        f'{s}:active,\n{s}:backdrop:active {{ background-image: url("file://{cdir}/{sp}_pressed_2x.png"); }}',
    ]) for s, sp, w in specs)

def _render_captions_ff(cdir):
    return "\n\n".join("\n\n".join([
        f'{s} {{\n  min-width: {w}px !important;\n  width: {w}px !important;\n  background-image: url("file://{cdir}/{sp}_normal_2x.png") !important;\n}}',
        f'{s}:-moz-window-inactive {{\n  background-image: url("file://{cdir}/{sp}_inactive_2x.png") !important;\n}}',
        f'{s}:hover {{\n  background-image: url("file://{cdir}/{sp}_hover_2x.png") !important;\n}}',
        f'{s}:hover:active {{\n  background-image: url("file://{cdir}/{sp}_pressed_2x.png") !important;\n}}',
    ]) for s, sp, w in ((".titlebar-min", "min", 29), (".titlebar-max", "max", 27), (".titlebar-restore", "restore", 27), (".titlebar-close", "close", 48)))

def _indent(text, pad):
    return "\n".join((pad + l if l else "") for l in text.splitlines())

def _render_gtk3_palette():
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
        "opaque": "dialog,\nmessagedialog,\n.dialog-vbox,\npopover,\nmenu,\n.menu,\n.context-menu",
    }
    T = {
        False: dict(c="mix(#fbfcfd, @accent_color, 0.07)", c_bd="mix(#fbfcfd, @accent_color, 0.05)", spec="0.90",
                    cb="border-bottom: 1px solid alpha(mix(@accent_color, #ffffff, 0.55), 0.55);",
                    side="mix(#f8fafb, @accent_color, 0.09)", view="mix(#ffffff, @accent_color, 0.015)",
                    ha="0.13", hb="0.27", hg="0.68", sa="0.23", sb="0.44", sg="0.72",
                    sep="alpha(mix(@accent_color, #ffffff, 0.50), 0.55)", nb_bg="mix(#fbfcfd, @accent_color, 0.05)",
                    nb_b="alpha(mix(@accent_color, #ffffff, 0.55), 0.55)",
                    st_bg="mix(#f8fafb, @accent_color, 0.07)", st_b="border-top: 1px solid alpha(mix(@accent_color, #ffffff, 0.55), 0.50);", st_s="0.80"),
        True: dict(c="mix(#202020, @accent_color, 0.10)", c_bd="mix(#202020, @accent_color, 0.07)", spec="0.16",
                   cb="border-bottom-color: alpha(mix(@accent_color, #000000, 0.35), 0.70);",
                   side="mix(#191919, @accent_color, 0.10)", view="mix(#191919, @accent_color, 0.04)",
                   ha="0.15", hb="0.29", hg="0.13", sa="0.27", sb="0.49", sg="0.17",
                   sep="alpha(mix(@accent_color, #000000, 0.30), 0.70)", nb_bg="mix(#202020, @accent_color, 0.07)",
                   nb_b="alpha(mix(@accent_color, #000000, 0.35), 0.70)",
                   st_bg="mix(#191919, @accent_color, 0.08)", st_b="border-top-color: alpha(mix(@accent_color, #000000, 0.30), 0.70);", st_s="0.10"),
    }
    def emit(dark):
        t = T[dark]
        bg_none = "\n  background-image: none;" if not dark else ""
        sel_col = "\n  color: inherit;" if not dark else ""
        rules = [
            f"{S['chrome']} {{\n  background-color: {t['c']};{bg_none}\n  box-shadow: inset 0 1px alpha(#ffffff, {t['spec']});\n}}",
            f"{S['chrome_b']} {{\n  {t['cb']}\n}}",
            f"{S['chrome_bd']} {{\n  background-color: {t['c_bd']};\n}}",
            f"{S['side']} {{\n  background-color: {t['side']};\n}}",
            f"{S['view']} {{\n  background-color: {t['view']};\n}}",
            f"{S['hov']} {{\n  background-color: alpha(@accent_color, {t['ha']});\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {t['hb']}), inset 0 1px alpha(#ffffff, {t['hg']});\n}}",
            f"{S['sel']} {{\n  background-color: alpha(@accent_color, {t['sa']});{sel_col}\n  box-shadow: inset 0 0 0 1px alpha(@accent_color, {t['sb']}), inset 0 1px alpha(#ffffff, {t['sg']});\n}}",
            f"separator {{\n  background-color: {t['sep']};\n}}",
            f"notebook > header {{\n  background-color: {t['nb_bg']};\n  border-color: {t['nb_b']};\n}}",
            f"notebook > header tab:checked {{\n  background-color: {t['view']};" + ("\n  box-shadow: inset 0 2px alpha(@accent_color, 0.55);" if not dark else "") + "\n}",
            f"{S['stat']} {{\n  background-color: {t['st_bg']};\n  {t['st_b']}\n  box-shadow: inset 0 1px alpha(#ffffff, {t['st_s']});\n}}",
            f"{S['opaque']} {{\n  background-color: @window_bg_color;\n}}",
        ]
        if dark:
            return "@media (prefers-color-scheme: dark) {\n" + "\n".join(rules) + "\n}"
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
    return emit(False) + "\n\n" + emit(True)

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
        False: dict(hb="mix(#fbfcfd, @accent_color, 0.07)", hb_bd="mix(#fbfcfd, @accent_color, 0.05)",
                    sb="mix(#f8fafb, @accent_color, 0.09)", sb_bd="mix(#f8fafb, @accent_color, 0.06)",
                    sb2="mix(#f8fafb, @accent_color, 0.07)", vw="mix(#ffffff, @accent_color, 0.015)",
                    hl="alpha(mix(@accent_color, #ffffff, 0.55), 0.55)", rb="alpha(mix(@accent_color, #000000, 0.35), 0.22)",
                    sp="0.90", ha="0.13", hb2="0.27", hg="0.68", sa="0.23", sb3="0.44", sg="0.72",
                    sep="alpha(mix(@accent_color, #ffffff, 0.50), 0.55)", st="mix(#f8fafb, @accent_color, 0.07)",
                    stl="alpha(mix(@accent_color, #ffffff, 0.55), 0.50)", sts="0.80"),
        True: dict(hb="mix(#202020, @accent_color, 0.10)", hb_bd="mix(#202020, @accent_color, 0.07)",
                   sb="mix(#191919, @accent_color, 0.10)", sb_bd="mix(#191919, @accent_color, 0.07)",
                   sb2="mix(#1c1c1c, @accent_color, 0.09)", vw="mix(#191919, @accent_color, 0.04)",
                   hl="alpha(mix(@accent_color, #000000, 0.35), 0.70)", rb="alpha(mix(@accent_color, #ffffff, 0.35), 0.18)",
                   sp="0.16", ha="0.15", hb2="0.29", hg="0.13", sa="0.27", sb3="0.49", sg="0.17",
                   sep="alpha(mix(@accent_color, #000000, 0.30), 0.70)", st="mix(#191919, @accent_color, 0.08)",
                   stl="alpha(mix(@accent_color, #000000, 0.30), 0.70)", sts="0.10"),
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
    T = {
        False: dict(tab="mix(#ffffff, @accent_color, 0.05)", ta="0.74", tab_sh="inset 0 1px alpha(#ffffff, 0.85), 0 -1px 2px alpha(shade(@accent_color, 0.45), 0.22)",
                    tab_bd="alpha(mix(#ffffff, @accent_color, 0.04), 0.60)", it_c="#0b1620", it_sh="0 0 3px alpha(#ffffff, 0.85), 0 1px 1px alpha(#ffffff, 0.70)",
                    it_h="alpha(#ffffff, 0.30)", it_hs="inset 0 1px alpha(#ffffff, 0.55)", it_bd="#14202a", tsep="0.45", cap="#101820", cap_h="0.34",
                    nav="@aero_ox_bridge", nav_s="0.90", nav_b="alpha(mix(@accent_color, #ffffff, 0.55), 0.55)",
                    cmd="mix(#fbfcfd, @accent_color, 0.05)", cmd_b="alpha(mix(@accent_color, #ffffff, 0.55), 0.50)",
                    side="mix(#f8fafb, @accent_color, 0.09)", side_b="alpha(mix(@accent_color, #ffffff, 0.55), 0.45)",
                    sh="0.14", sh_b="0.28", sh_g="0.70", ss="0.24", ss_b="0.42", ss_g="0.75",
                    pane="mix(#ffffff, @accent_color, 0.015)", ch="0.35", ch_b="alpha(mix(@accent_color, #ffffff, 0.50), 0.55)",
                    fh="0.12", fh_b="0.26", fh_g="0.65", fs="0.22", fs_b="0.45", fs_g="0.70", fsh="0.28",
                    st="mix(#f8fafb, @accent_color, 0.07)", st_b="alpha(mix(@accent_color, #ffffff, 0.55), 0.50)", st_s="0.80"),
        True: dict(tab="mix(#2b2b2b, @accent_color, 0.10)", ta="0.72", tab_sh="inset 0 1px alpha(#ffffff, 0.22), 0 -1px 2px alpha(#000000, 0.35)",
                   tab_bd="alpha(mix(#2b2b2b, @accent_color, 0.08), 0.58)", it_c="#f1f1f1", it_sh="0 0 3px alpha(#000000, 0.70), 0 1px 1px alpha(#000000, 0.55)",
                   it_h="alpha(#ffffff, 0.12)", it_hs="inset 0 1px alpha(#ffffff, 0.20)", it_bd="#d0d0d0", tsep="0.22", cap="#f1f1f1", cap_h="0.14",
                   nav="mix(#202020, @accent_color, 0.10)", nav_s="0.16", nav_b="alpha(mix(@accent_color, #000000, 0.35), 0.70)",
                   cmd="mix(#242424, @accent_color, 0.08)", cmd_b="alpha(mix(@accent_color, #000000, 0.35), 0.65)",
                   side="mix(#191919, @accent_color, 0.10)", side_b="alpha(mix(@accent_color, #000000, 0.30), 0.60)",
                   sh="0.16", sh_b="0.30", sh_g="0.14", ss="0.28", ss_b="0.48", ss_g="0.18",
                   pane="mix(#191919, @accent_color, 0.04)", ch="0.30", ch_b="alpha(mix(@accent_color, #000000, 0.30), 0.70)",
                   fh="0.14", fh_b="0.28", fh_g="0.12", fs="0.26", fs_b="0.50", fs_g="0.16", fsh="0.32",
                   st="mix(#191919, @accent_color, 0.08)", st_b="alpha(mix(@accent_color, #000000, 0.30), 0.70)", st_s="0.10"),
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
    "@QSS_REST@": "qlineargradient(x1:0, y1:0, x2:0, y2:1,\n        stop:0 #f2f2f2, stop:0.45 #f2f2f2, stop:0.46 #ebebeb, stop:1 #cfcfcf)",
    "@QSS_HOVER@": "qlineargradient(x1:0, y1:0, x2:0, y2:1,\n        stop:0 #eaf6fd, stop:0.45 #eaf6fd, stop:0.46 #bee6fd, stop:1 #a7d9f5)",
    "@QSS_PRESS@": "qlineargradient(x1:0, y1:0, x2:0, y2:1,\n        stop:0 #e5f4fc, stop:0.30 #c4e5f6, stop:0.50 #c4e5f6, stop:0.51 #98d1ef, stop:1 #68b3db)",
    "@QSS_INPUT_REST@": "border-top-color: #abadb3;\n    border-right-color: #dbdfe6;\n    border-bottom-color: #e3e9ef;\n    border-left-color: #e2e3ea;",
    "@QSS_INPUT_HOVER@": "border-top-color: #5794bf;\n    border-right-color: #b7d5ea;\n    border-bottom-color: #c7e2f1;\n    border-left-color: #c5daed;",
    "@QSS_INPUT_FOCUS@": "border-top-color: #3d7bad;\n    border-right-color: #a4c9e3;\n    border-bottom-color: #b7d9ed;\n    border-left-color: #b5cfe7;",
    "@QSS_SCROLLBARS@": _render_qss_scrollbars(),
    "@QSS_SLIDERS@": _render_qss_sliders(),
    "@AERO_GTK3_PALETTE@": _render_gtk3_palette(),
    "@AERO_GTK4_GLOBAL_PALETTE@": _render_gtk4_global_palette(),
    "@AERO_GTK4_OX_PALETTE@": _render_gtk4_ox_palette(),
    "@AERO_SMODGLOW_GTK3@": _render_gtk_smodglow(("headerbar button.titlebutton", "headerbar windowcontrols button", ".titlebar button.titlebutton")),
    "@AERO_SMODGLOW_CSD@": _render_gtk_smodglow(("headerbar.header-bar.titlebar button.titlebutton",)),
    "@AERO_SMODGLOW_OX@": _render_gtk_smodglow(("window.ox:not(.ox-dialog) .ox-titlebar button.caption",)),
}

CSS_QSS_FILES = (
    "gtk-aero-scrollbars.css", "gtk-aero-csd-glass.css", "gtk-aero-csd-native.css",
    "gtk3-aero-palette.css", "gtk4-aero-ssd.css", "firefox-aero-userChrome.css",
    "qt-aero-scrollbars.qss", "qt-aero-global.qss",
)

def render_text(text, captions_dir):
    tokens = {
        **STATIC_TOKENS,
        "@AERO_CAPTIONS_GTK3@": _render_captions_gtk3(captions_dir),
        "@AERO_CAPTIONS_GTK4@": _render_captions_gtk4(captions_dir),
        "@AERO_CAPTIONS_FF@": _render_captions_ff(captions_dir),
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
    render_cosmic_theme(os.path.join(args.out, "cosmic-theme"))
    for name in CSS_QSS_FILES:
        with open(os.path.join(args.src, name), encoding="utf-8") as f:
            rendered = render_text(f.read(), args.captions_dir)
        with open(os.path.join(args.out, name), "w", encoding="utf-8") as f:
            f.write(rendered)

if __name__ == "__main__":
    sys.exit(main())
