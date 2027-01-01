"""Shared geometry, palette and outlined text for every GrandMath brand asset."""
import math
import pathlib

import uharfbuzz as hb

ROOT = pathlib.Path(__file__).resolve().parents[2]
FONTS = pathlib.Path(__file__).resolve().parent / "fonts"

BOARD, CHALK, MARIGOLD = "#0E3B34", "#F4F7F2", "#FFB627"
DEEP, RUST, TEAL = "#08241F", "#D9542B", "#2A8C82"

LIGHT = dict(name="light", ink="#12302B", soft="#4F6A64", line="#B9C8C2", panel="#F1F5F1",
             board=BOARD, accent="#B87400", dot=MARIGOLD, rust="#C2451F", teal="#1F7A71", paper="#FFFFFF")
DARK = dict(name="dark", ink="#EEF4F0", soft="#A3B9B2", line="#35534C", panel="#10231F",
            board=BOARD, accent=MARIGOLD, dot=MARIGOLD, rust="#FF8A63", teal="#62C4B9", paper="#0D1117")

_FILES = {"ui": "Lexend.ttf", "math": "STIXTwoText-Italic.ttf", "code": "FiraCode.ttf"}
_cache = {}


def _font(face, weight):
    if (face, weight) not in _cache:
        font = hb.Font(hb.Face(hb.Blob.from_file_path(str(FONTS / _FILES[face]))))
        font.set_variations({"wght": weight})
        _cache[face, weight] = font
    return _cache[face, weight]


def _shape(s, face, weight):
    buf = hb.Buffer()
    buf.add_str(s)
    buf.guess_segment_properties()
    font = _font(face, weight)
    # Ligatures off in code, so that what is drawn is what is typed.
    hb.shape(font, buf, {"liga": face != "code", "calt": face != "code"})
    if any(i.codepoint == 0 for i in buf.glyph_infos):
        raise ValueError(f"{face} has no glyph for part of {s!r}")
    return font, buf


def width(s, size, face="ui", weight=400):
    font, buf = _shape(s, face, weight)
    return sum(p.x_advance for p in buf.glyph_positions) * size / font.face.upem


def text(s, x, y, size, fill, face="ui", weight=400, anchor="start", extra=""):
    """Draw text as outlines, so it renders the same with no fonts installed."""
    font, buf = _shape(s, face, weight)
    k = size / font.face.upem
    x -= {"start": 0, "middle": 0.5, "end": 1}[anchor] * width(s, size, face, weight)
    out = []

    def pt(px, py):
        return f"{x + (pen + px) * k:.2f} {y - py * k:.2f}"

    funcs = hb.DrawFuncs()
    funcs.set_move_to_func(lambda a, b, d: out.append("M" + pt(a, b)))
    funcs.set_line_to_func(lambda a, b, d: out.append("L" + pt(a, b)))
    funcs.set_quadratic_to_func(lambda a, b, c, e, d: out.append("Q" + pt(a, b) + " " + pt(c, e)))
    funcs.set_cubic_to_func(lambda a, b, c, e, f, g, d: out.append("C" + pt(a, b) + " " + pt(c, e) + " " + pt(f, g)))
    funcs.set_close_path_func(lambda d: out.append("Z"))
    pen = 0
    for info, pos in zip(buf.glyph_infos, buf.glyph_positions):
        pen += pos.x_offset
        font.draw_glyph(info.codepoint, funcs, None)
        pen += pos.x_advance - pos.x_offset
    return f'<path fill="{fill}" {extra} d="{"".join(out)}"/>'


def wrap(s, limit, size, face="ui", weight=400):
    lines = [""]
    for word in s.split():
        trial = f"{lines[-1]} {word}".strip()
        if width(trial, size, face, weight) > limit and lines[-1]:
            lines.append(word)
        else:
            lines[-1] = trial
    return lines


def para(s, x, y, limit, size, fill, lh=1.35, weight=400):
    """Wrapped text. Returns the outlines and the number of lines."""
    lines = wrap(s, limit, size, weight=weight)
    return "".join(text(l, x, y + i * size * lh, size, fill, weight=weight) for i, l in enumerate(lines)), len(lines)


def rich(parts, x, y, size, face="code", weight=400):
    """Draw [(string, colour), ...] on one line."""
    out = ""
    for s, colour in parts:
        if s.strip():
            out += text(s, x, y, size, colour, face, weight)
        x += width(s, size, face, weight)
    return out


def g_path(cx, cy, r):
    """The unit circle without its first quadrant, closed by the radius at angle 0."""
    return f"M{cx} {cy - r}A{r} {r} 0 1 0 {cx + r} {cy}H{cx}"


def mark(cx, cy, r, ink, dot):
    """The GrandMath mark: a G that is the unit circle, and the point at 45 degrees."""
    w, d = r * 0.367, r * math.sqrt(0.5)
    return (f'<path d="{g_path(cx, cy, r)}" fill="none" stroke="{ink}" stroke-width="{w:.3f}"/>'
            f'<circle cx="{cx + d:.3f}" cy="{cy - d:.3f}" r="{w * 0.7:.3f}" fill="{dot}"/>')


def svg(w, h, body, label, defs=""):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" '
            f'role="img" aria-label="{label}"><title>{label}</title>{defs}{body}</svg>\n')


def squircle(cx, cy, a, n=5.0, steps=180):
    pts = []
    for i in range(steps):
        t = 2 * math.pi * i / steps
        c, s = math.cos(t), math.sin(t)
        pts.append(f"{cx + a * math.copysign(abs(c) ** (2 / n), c):.2f} {cy + a * math.copysign(abs(s) ** (2 / n), s):.2f}")
    return "M" + "L".join(pts) + "Z"
