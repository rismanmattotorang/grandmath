#!/usr/bin/env python3
"""Writes brand/theme/grandmath.json, the light and dark themes of the app.

Stops if any text has a contrast below 4.5 to 1 against a background it can sit on
(GM-A11Y-3).
"""
import json, pathlib

LIGHT = dict(page="F4F7F2", panel="EAF0E9", bar="DFE8E0", border="C6D4CC", hover="DCE6DE", active="CBDBD1",
             ink="0E3B34", muted="4A625C", accent="1A655D", focus="2A8C82", line="E8EEE6",
             keyword="A33A15", function="1A655D", string="6A5300", comment="566C66", number="8A4B00", type="1D5A86", constant="7A3E78",
             red="A8321A", green="2B6B3C", amber="7A5300", blue="1D5A86", cursor="C77F00", selection="FFB62755")
DARK = dict(page="0E3B34", panel="0B312B", bar="082822", border="245A50", hover="164A41", active="1F5A4F",
            ink="F4F7F2", muted="B3C6C0", accent="FFC95C", focus="FFB627", line="124239",
            keyword="FFA685", function="8EDACF", string="FFD98A", comment="A3B9B2", number="FFC95C", type="A9D8F2", constant="E5B8E3",
            red="FFA18A", green="9FDBA8", amber="FFD07A", blue="A9D8F2", cursor="FFB627", selection="FFB62744")

def luminance(colour):
    parts = [int(colour[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    parts = [p / 12.92 if p <= 0.03928 else ((p + 0.055) / 1.055) ** 2.4 for p in parts]
    return 0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2]

def contrast(a, b):
    high, low = sorted((luminance(a), luminance(b)), reverse=True)
    return (high + 0.05) / (low + 0.05)

def check(name, c):
    for text in ("ink", "muted", "accent", "red", "green", "amber", "blue"):
        for ground in ("page", "panel", "bar"):
            value = contrast(c[text], c[ground])
            if value < 4.5: raise SystemExit(f"{name}: {text} on {ground} has contrast {value:.2f}")
    for text in ("keyword", "function", "string", "comment", "number", "type", "constant"):
        for ground in ("page", "line"):
            value = contrast(c[text], c[ground])
            if value < 4.5: raise SystemExit(f"{name}: {text} on {ground} has contrast {value:.2f}")

def style(c):
    h = lambda key, alpha="": f"#{c[key]}{alpha}"
    out = {
        "border": h("border"), "border.variant": h("border"), "border.focused": h("focus"), "border.selected": h("focus"),
        "border.transparent": "#00000000", "border.disabled": h("border"),
        "elevated_surface.background": h("panel"), "surface.background": h("panel"), "background": h("bar"),
        "text": h("ink"), "text.muted": h("muted"), "text.placeholder": h("muted"), "text.disabled": h("muted"), "text.accent": h("accent"),
        "icon": h("ink"), "icon.muted": h("muted"), "icon.disabled": h("muted"), "icon.placeholder": h("muted"), "icon.accent": h("accent"),
        "status_bar.background": h("bar"), "title_bar.background": h("bar"), "title_bar.inactive_background": h("panel"),
        "toolbar.background": h("page"), "tab_bar.background": h("panel"), "tab.inactive_background": h("panel"), "tab.active_background": h("page"),
        "search.match_background": h("selection"), "panel.background": h("panel"), "drop_target.background": h("focus", "40"),
        "scrollbar.thumb.background": h("muted", "66"), "scrollbar.thumb.hover_background": h("muted", "99"), "scrollbar.thumb.border": "#00000000",
        "scrollbar.track.background": "#00000000", "scrollbar.track.border": "#00000000",
        "editor.foreground": h("ink"), "editor.background": h("page"), "editor.gutter.background": h("page"), "editor.subheader.background": h("panel"),
        "editor.active_line.background": h("line"), "editor.highlighted_line.background": h("line"), "editor.line_number": h("muted", "B0"),
        "editor.active_line_number": h("ink"), "editor.invisible": h("border"), "editor.wrap_guide": h("border", "80"), "editor.active_wrap_guide": h("border"),
        "editor.document_highlight.read_background": h("focus", "30"), "editor.document_highlight.write_background": h("focus", "40"),
        "terminal.background": h("page"), "terminal.foreground": h("ink"), "link_text.hover": h("accent"),
        "players": [{"cursor": h("cursor"), "background": h("cursor"), "selection": h("selection")}],
    }
    for kind in ("element", "ghost_element"):
        out[f"{kind}.background"] = h("panel") if kind == "element" else "#00000000"
        out |= {f"{kind}.hover": h("hover"), f"{kind}.active": h("active"), f"{kind}.selected": h("active"), f"{kind}.disabled": h("panel")}
    for names, colour in ((("error", "deleted"), "red"), (("success", "created"), "green"), (("warning", "modified", "conflict"), "amber"),
                          (("info", "renamed"), "blue"), (("hint", "hidden", "ignored", "predictive", "unreachable"), "muted")):
        for name in names: out |= {name: h(colour), f"{name}.background": h(colour, "1F"), f"{name}.border": h("border")}
    for name, colour in dict(red="red", green="green", yellow="amber", blue="blue", magenta="constant", cyan="function", black="muted", white="ink").items():
        out |= {f"terminal.ansi.{name}": h(colour), f"terminal.ansi.bright_{name}": h(colour), f"terminal.ansi.dim_{name}": h(colour)}
    syntax = {
        "keyword": ("keyword", 500), "function": ("function", None), "constructor": ("function", None), "title": ("function", 600), "attribute": ("constant", None),
        "string": ("string", None), "string.escape": ("number", None), "text.literal": ("string", None), "comment": ("comment", None), "comment.doc": ("comment", None),
        "number": ("number", None), "boolean": ("number", None), "constant": ("constant", None), "type": ("type", None), "enum": ("type", None), "variant": ("type", None),
        "namespace": ("type", None), "property": ("ink", None), "variable": ("ink", None), "variable.special": ("constant", None), "operator": ("keyword", None),
        "punctuation": ("muted", None), "tag": ("function", None), "label": ("function", None), "link_text": ("accent", None), "link_uri": ("type", None),
        "emphasis": ("ink", None), "emphasis.strong": ("ink", 700), "preproc": ("keyword", None), "primary": ("ink", None), "embedded": ("ink", None),
    }
    out["syntax"] = {name: {"color": h(colour), "font_style": None, "font_weight": weight} for name, (colour, weight) in syntax.items()}
    return out

def main():
    check("light", LIGHT); check("dark", DARK)
    family = {"name": "GrandMath", "author": "Gaussian R&D Team", "themes": [
        {"name": "GrandMath Light", "appearance": "light", "style": style(LIGHT)},
        {"name": "GrandMath Dark", "appearance": "dark", "style": style(DARK)}]}
    file = pathlib.Path(__file__).parents[1] / "theme" / "grandmath.json"
    file.write_text(json.dumps(family, indent=1) + "\n")

main()
