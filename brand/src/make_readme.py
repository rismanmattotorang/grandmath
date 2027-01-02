"""Builds the images the top-level README uses. Run fetch_fonts.sh first."""
import cmath

from gm import *

OUT = ROOT / "assets/readme"
OUT.mkdir(parents=True, exist_ok=True)


def save(name, *args):
    (OUT / f"{name}.svg").write_text(svg(*args))


# ---------------------------------------------------------------- hero
def hero(name, w, h, cx, cy, r, x0, words):
    """The mark in motion. The point runs round the unit circle and its height is
    drawn against the angle, at true scale: one turn is 2*pi*r wide."""
    lam, turn, n = 2 * math.pi * r, 14, 48
    wave = "M" + "L".join(f"{x:.1f} {cy - r * math.sin(math.pi / 4 - (x - x0) / r):.1f}" for x in range(int(x0 - lam) - 6, w + 9, 6))
    link, pen = [], []
    for i in range(n + 1):
        t = math.pi / 4 + 2 * math.pi * i / n
        dy = -r * (math.sin(t) - math.sin(math.pi / 4))
        sx = (x0 - cx - r * math.cos(t)) / (x0 - cx - r * math.cos(math.pi / 4))
        link.append(f"{100 * i / n:.2f}%{{transform:translateY({dy:.1f}px) scaleX({sx:.4f})}}")
        pen.append(f"{100 * i / n:.2f}%{{transform:translateY({dy:.1f}px)}}")
    css = (f"@keyframes spin{{to{{transform:rotate(-360deg)}}}}@keyframes run{{to{{transform:translateX({lam:.2f}px)}}}}"
           f"@keyframes link{{{''.join(link)}}}@keyframes pen{{{''.join(pen)}}}"
           f".s{{transform-origin:{cx}px {cy}px;animation:spin {turn}s linear infinite}}.r{{animation:run {turn}s linear infinite}}"
           f".l{{transform-origin:{x0}px {cy}px;animation:link {turn}s linear infinite}}.p{{animation:pen {turn}s linear infinite}}"
           "@media (prefers-reduced-motion:reduce){.s,.r,.l,.p{animation:none}}")
    defs = (f'<defs><clipPath id="b"><rect width="{w}" height="{h}" rx="24"/></clipPath>'
            f'<clipPath id="w"><rect x="{x0}" y="0" width="{w - x0}" height="{h}"/></clipPath></defs><style>{css}</style>')
    d, sw = r * math.sqrt(0.5), r * 0.367
    px, py = cx + d, cy - d
    step = r / 2
    grid = "".join(f"M{cx + k * step:.1f} 0V{h}" for k in range(-10, 40) if 0 < cx + k * step < w)
    grid += "".join(f"M0 {cy + k * step:.1f}H{w}" for k in range(-20, 12) if 0 < cy + k * step < h)
    body = (f'<g clip-path="url(#b)"><rect width="{w}" height="{h}" fill="{BOARD}"/>'
            f'<path d="{grid}" stroke="{CHALK}" stroke-opacity=".05" stroke-width="1.5"/>'
            f'<path d="M0 {cy}H{w}" stroke="{CHALK}" stroke-opacity=".28" stroke-width="2"/>'
            f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="none" stroke="{CHALK}" stroke-opacity=".28" stroke-width="2"/>'
            f'<g clip-path="url(#w)"><path class="r" d="{wave}" fill="none" stroke="{MARIGOLD}" stroke-width="6" stroke-linejoin="round"/></g>'
            f'<path d="{g_path(cx, cy, r)}" fill="none" stroke="{CHALK}" stroke-width="{sw:.2f}"/>'
            f'<path class="l" d="M{px:.1f} {py:.1f}H{x0}" stroke="{MARIGOLD}" stroke-opacity=".7" stroke-width="2"/>'
            f'<circle class="p" cx="{x0}" cy="{py:.1f}" r="7" fill="{MARIGOLD}"/>'
            f'<circle class="s" cx="{px:.2f}" cy="{py:.2f}" r="{sw * .7:.2f}" fill="{MARIGOLD}"/>'
            + words + "</g>")
    save(name, w, h, body, "GrandMath. Relearn mathematics by watching it move.", defs)


hero("hero", 1280, 640, 220, 430, 130, 424,
     text("GrandMath", 84, 142, 92, CHALK, weight=600) + text("Relearn mathematics by watching it move.", 88, 204, 33, "#C9DAD3", weight=300)
     + text("sin θ", 1196, 272, 34, "#C9DAD3", "math", anchor="end"))
hero("hero-narrow", 720, 760, 176, 560, 104, 340,
     text("GrandMath", 52, 138, 92, CHALK, weight=600) + text("Relearn mathematics", 56, 214, 42, "#C9DAD3", weight=300)
     + text("by watching it move.", 56, 268, 42, "#C9DAD3", weight=300))


# ---------------------------------------------------------------- routes
def arrow(d, colour, tip, angle):
    x, y = tip
    return (f'<path d="{d}" fill="none" stroke="{colour}" stroke-width="3" stroke-linejoin="round"/>'
            f'<path d="M-11 -7L0 0L-11 7" transform="translate({x} {y}) rotate({angle})" fill="none" stroke="{colour}" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>')


def sine(x, y, w, a, c, at):
    """One turn of the sine curve, with the point at step `at` of 60."""
    pts = [(x + w * i / 60, y - a * math.sin(2 * math.pi * i / 60)) for i in range(61)]
    return (f'<path d="M{x} {y}H{x + w}" stroke="{c["line"]}" stroke-width="2"/>'
            f'<path d="M{"L".join(f"{px:.1f} {py:.1f}" for px, py in pts)}" fill="none" stroke="{c["ink"]}" stroke-width="5" stroke-linecap="round"/>'
            f'<circle cx="{pts[at][0]:.1f}" cy="{pts[at][1]:.1f}" r="11" fill="{c["dot"]}"/>')


def stage(i, x, y, w, c, fs):
    """One stage of the route, showing the same curve in that stage's own form."""
    title, sub = (("Lean", "the definition"), ("JSON", "the scene file"), ("Rust", "the native view"), ("React", "the web view"))[i]
    h = 236
    out = f'<rect x="{x + 1}" y="{y + 1}" width="{w - 2}" height="{h - 2}" rx="14" fill="{c["panel"]}" stroke="{c["line"]}" stroke-width="2"/>'
    out += text(title, x + 22, y + 46, 27, c["ink"], weight=600)
    out += text(sub, x + 34 + width(title, 27, weight=600), y + 46, 19, c["soft"])
    k, v, p = c["teal"], c["rust"], c["ink"]
    if i == 0:
        rows = [[("noncomputable def ", k)], [("wave ", p), ("(θ : ℝ) : ℝ ", p), (":=", k)], [("  Real.sin ", v), ("θ", p)]]
    elif i == 1:
        rows = [[("{ ", p), ('"version"', k), (": ", p), ("1", v), (",", p)], [("  ", p), ('"nodes"', k), (": [ … ],", p)],
                [("  ", p), ('"tracks"', k), (": [ … ] }", p)]]
    else:
        return out + sine(x + 26, y + 142, w - 52, 52, c, 22)
    return out + "".join(rich(r, x + 22, y + 104 + j * 36, fs) for j, r in enumerate(rows))


STEPS = (("Rust code", "what you write"), ("Charon", "reads the Rust"), ("Aeneas", "translates it"), ("Lean functions", "with your specs and proofs"))


def routes(c):
    W, cw, gap = 1200, 270, 40
    b = text("When Lean code exists", 0, 30, 23, c["ink"], weight=500)
    for i in range(4):
        x = i * (cw + gap)
        b += stage(i, x, 54, cw, c, 18)
        if i in (1, 2):
            b += arrow(f"M{x - gap + 5} 172H{x - 7}", c["accent"], (x - 6, 172), 0)
    b += arrow("M445 48V34Q445 22 457 22H1053Q1065 22 1065 34V47", c["accent"], (1065, 48), 90)
    y = 452
    for i, (t, s) in enumerate(STEPS):
        x = i * (cw + gap)
        b += f'<rect x="{x + 1}" y="{y}" width="{cw - 2}" height="92" rx="14" fill="none" stroke="{c["line"]}" stroke-width="2"/>'
        b += text(t, x + 22, y + 40, 24, c["ink"], weight=600) + text(s, x + 22, y + 70, 18, c["soft"])
        if i:
            b += arrow(f"M{x - gap + 5} {y + 46}H{x - 7}", c["accent"], (x - 6, y + 46), 0)
    b += arrow(f"M1065 {y - 6}V352Q1065 340 1053 340H147Q135 340 135 328V298", c["accent"], (135, 297), -90)
    b += text("When you start from Rust", 0, y - 22, 23, c["ink"], weight=500)
    save(f"routes-{c['name']}", W, 548, b, "Two routes to an animation. Lean definitions become a JSON scene, which Rust draws natively and React draws for the web. Rust code reaches Lean first, through Charon and Aeneas.")


def routes_narrow(c):
    W, x, cw = 640, 44, 552
    b = text("When Lean code exists", x, 34, 30, c["ink"], weight=500)
    y = 60
    for i in range(4):
        b += stage(i, x, y, cw, c, 27)
        if i in (1, 2):
            b += arrow(f"M{x + cw / 2} {y - 33}V{y - 7}", c["accent"], (x + cw / 2, y - 6), 90)
        y += 276
    b += arrow(f"M602 454H616Q628 454 628 466V994Q628 1006 616 1006H603", c["accent"], (602, 1006), 180)
    y += 50
    b += text("When you start from Rust", x, y - 22, 30, c["ink"], weight=500)
    for i, (t, s) in enumerate(STEPS):
        b += f'<rect x="{x}" y="{y}" width="{cw - 1}" height="100" rx="14" fill="none" stroke="{c["line"]}" stroke-width="2"/>'
        b += text(t, x + 22, y + 43, 29, c["ink"], weight=600) + text(s, x + 22, y + 78, 24, c["soft"])
        if i:
            b += arrow(f"M{x + cw / 2} {y - 33}V{y - 7}", c["accent"], (x + cw / 2, y - 6), 90)
        y += 140
    b += arrow(f"M{x - 6} {y - 90}H24Q12 {y - 90} 12 {y - 102}V190Q12 178 24 178H{x - 7}", c["accent"], (x - 6, 178), 0)
    save(f"routes-narrow-{c['name']}", W, y - 36, b, "Two routes to an animation. Lean definitions become a JSON scene, which Rust draws natively and React draws for the web. Rust code reaches Lean first, through Charon and Aeneas.")


# ---------------------------------------------------------------- architecture, from SPECS.md section 3
APP = ("Desktop app", "linked with Zed, GPL", (("GrandMath", "grandmath"), ("Panels", "gm_panel"), ("Zed's editor", "pinned crates")))
LAYERS = (
    ("Views", "draw a scene", (("Native view", "gm_native"), ("Web view", "gm_web_host"), ("Studio", "apps/studio"))),
    ("Scene, version 1", "One file. Every view computes the same frame from it.", None),
    ("Making", "scenes, answers", (("Scene author", "gm_author"), ("Lessons", "gm_explore"), ("Assistant", "gm_ai"), ("Proof gate", "gm_verify"), ("Local models", "gm_local"), ("Engine", "smiley_core"), ("Graph and ideas", "gm_graph"), ("Waves", "gm_compute"))),
    ("Reading", "understands code", (("Library index", "gm_index"), ("Lean extractor", "gm_extract"), ("Rust to Lean", "gm_rust2lean"), ("Repositories", "gm_repos"))),
    ("Libraries", "any Git repository", (("openai/math", "Lean"), ("constantterm/gln", "Lean"), ("riemann-hypothesis", "Lean"), ("Your own", "Lean or Rust"))),
)
ARCH = ("Architecture in layers. Libraries are read by the index, the Lean extractor and the Rust to Lean translator. Lessons, templates and the assistant turn them into scenes, with local models and a proof gate. "
        "One scene file feeds the native view, the web view and Studio. The desktop app, built on Zed, holds the native and web views.")


def architecture(c, narrow):
    W = 640 if narrow else 1200
    side, pad, gap = (0 if narrow else 220), 20, 14
    fs, cs, bh = (26, 20, 84) if narrow else (21, 17, 78)
    b, y = "", 2
    for n, (name, sub, items) in enumerate((APP,) + LAYERS):
        if items is None:
            h = 100 if narrow else 78
            b += f'<rect x="1" y="{y}" width="{W - 2}" height="{h}" rx="14" fill="{MARIGOLD}"/>'
            b += text(name, pad + 4, y + (44 if narrow else 48), 28 if narrow else 25, BOARD, weight=600)
            if narrow:
                b += para(sub, pad + 4, y + 74, W - 48, 22, BOARD, 1.25)[0]
            else:
                b += text(sub, side + 64, y + 47, 20, BOARD)
        else:
            cols = min(len(items), 2 if narrow else 4)
            rows = -(-len(items) // cols)
            top = 62 if narrow else pad
            h = top + rows * bh + (rows - 1) * gap + pad
            b += f'<rect x="1" y="{y}" width="{W - 2}" height="{h}" rx="14" fill="{c["panel"]}" stroke="{c["line"]}" stroke-width="2"/>'
            b += text(name, pad + 4, y + (42 if narrow else 52), 26 if narrow else 23, c["ink"], weight=600)
            b += text(sub, W - pad - 4, y + 41, 20, c["soft"], anchor="end") if narrow else text(sub, pad + 4, y + 80, 17, c["soft"])
            bw = (W - side - 2 * pad - (cols - 1) * gap) / cols
            for i, (t, code_name) in enumerate(items):
                bx, by = side + pad + (i % cols) * (bw + gap), y + top + (i // cols) * (bh + gap)
                wide = bw if not (narrow and i == len(items) - 1 and len(items) % 2) else W - 2 * pad
                b += f'<rect x="{bx:.1f}" y="{by}" width="{wide:.1f}" height="{bh}" rx="10" fill="{c["paper"]}" stroke="{c["line"]}" stroke-width="1.5"/>'
                b += text(t, bx + 16, by + bh * .43, fs if len(t) < 17 else fs * 17 / 20, c["ink"], weight=500)
                b += text(code_name, bx + 16, by + bh * .78, cs, c["teal"], "code" if "_" in code_name or "/" in code_name or code_name == "grandmath" else "ui")
        y += h
        if n < len(LAYERS):
            b += arrow(f"M{W / 2} {y + 35}V{y + 9}", c["accent"], (W / 2, y + 8), -90)
            y += 42
    save(f"architecture-{'narrow-' if narrow else ''}{c['name']}", W, y + 2, b, ARCH)


# ---------------------------------------------------------------- what happens to a question
ROUTE = (("You ask", "in your words, or at a gap in a proof"), ("Code looks it up", "in a graph of the library and of ideas"),
         ("Tactics try", "many proofs need no model at all"), ("Model answers", "on your computer, or in the cloud"),
         ("Lean checks", "no gaps, no new axioms, same statement"))


def assistant(c, narrow):
    W = 640 if narrow else 1200
    b, n = "", len(ROUTE)
    gap = 34 if narrow else 30
    bw, bh = (W - 2, 108) if narrow else ((W - gap * (n - 1)) / n, 178)
    for i, (name, what) in enumerate(ROUTE):
        x, y = (1, 2 + i * (bh + gap)) if narrow else (i * (bw + gap), 2)
        last = i == n - 1
        ink, soft = (BOARD, BOARD) if last else (c["ink"], c["soft"])
        b += f'<rect x="{x + 1:.1f}" y="{y}" width="{bw - 2:.1f}" height="{bh}" rx="14" fill="{MARIGOLD if last else c["panel"]}" stroke="{MARIGOLD if last else c["line"]}" stroke-width="2"/>'
        b += text(name, x + 20, y + 46, 29 if narrow else 22, ink, weight=600)
        b += para(what, x + 20, y + (82 if narrow else 84), bw - 36, 22 if narrow else 18, soft, 1.35)[0]
        if i and narrow:
            b += arrow(f"M{W / 2} {y - gap + 4}V{y - 8}", c["accent"], (W / 2, y - 7), 90)
        elif i:
            b += arrow(f"M{x - gap + 3:.1f} {y + bh / 2}H{x - 8:.1f}", c["accent"], (x - 7, y + bh / 2), 0)
    save(f"assistant-{'narrow-' if narrow else ''}{c['name']}", W, n * (bh + gap) - gap + 4 if narrow else bh + 4, b,
         "What happens to a question, in order. " + ". ".join(f"{name}: {what}" for name, what in ROUTE) + ".")


for theme in (LIGHT, DARK):
    for narrow in (False, True):
        architecture(theme, narrow)
        assistant(theme, narrow)
    routes(theme)
    routes_narrow(theme)

# The picture GitHub shows when the repository is linked elsewhere (Settings > Social preview)
import subprocess  # noqa: E402

subprocess.run(["node", str(ROOT / "brand/src/render.cjs"), "1", f"{OUT / 'hero.svg'},{OUT / 'social-preview.png'},1280,640"], check=True)
