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


# ---------------------------------------------------------------- interface concept
SUB, DIM, KEY, VAL = "#9DB8B0", "#6F8F86", "#7ED0C6", "#FF9C78"


def plane(cx, cy, u):
    """The grid on 0 <= Re z <= 1, -1 <= Im z <= 1, and its image under z -> z^2."""
    def line(f, colour, sw):
        pts = [f(i / 40) for i in range(41)]
        return f'<path d="M{"L".join(f"{cx + u * z.real:.1f} {cy - u * z.imag:.1f}" for z in pts)}" fill="none" stroke="{colour}" stroke-width="{sw}"/>'
    b = ""
    for k in range(6):
        b += line(lambda t: complex(k / 5, 2 * t - 1), "#3D6A60", 1.5)
    for k in range(-5, 6):
        b += line(lambda t: complex(t, k / 5), "#3D6A60", 1.5)
    for k in range(6):
        b += line(lambda t: complex(k / 5, 2 * t - 1) ** 2, CHALK, 2.5)
    for k in range(-5, 6):
        b += line(lambda t: complex(t, k / 5) ** 2, KEY, 2)
    z = complex(.8, .6)
    for p, r in ((z, 7), (z * z, 11)):
        b += f'<circle cx="{cx + u * p.real:.1f}" cy="{cy - u * p.imag:.1f}" r="{r}" fill="{MARIGOLD}"/>'
    lx, ly = cx + u * (z * z).real, cy - u * (z * z).imag
    halo = f'stroke="{DEEP}" stroke-width="9" stroke-linejoin="round" paint-order="stroke"'
    return (b + text("z²", lx - 18, ly + 4, 32, CHALK, "math", anchor="end", extra=halo)
            + text("z", cx + u * z.real + 15, cy - u * z.imag + 9, 32, CHALK, "math", extra=halo))


CODE = [[("noncomputable section", KEY)], [], [("/-- Squaring, as a map of the plane. -/", DIM)], [("def ", KEY), ("square (z : ℂ) : ℂ := ", CHALK), ("z ^ 2", VAL)], [],
        [("/-- z and -z land on the same point. -/", DIM)], [("theorem ", KEY), ("square_neg (z : ℂ) :", CHALK)], [("    square (-z) = square z := ", CHALK), ("by", KEY)],
        [("  unfold ", VAL), ("square", CHALK)], [("  ring", VAL)]]


def code(x, y, fs, lh):
    b = f'<rect x="{x - 14}" y="{y + 3 * lh - fs * 1.15:.1f}" width="{fs * 25:.0f}" height="{lh}" rx="5" fill="{CHALK}" fill-opacity=".07"/>'
    for i, row in enumerate(CODE):
        b += text(str(i + 1), x + fs * 1.2, y + i * lh, fs, DIM, "code", anchor="end") + rich(row, x + fs * 2.2, y + i * lh, fs)
    return b


def scrub(x, y, w, at):
    return (f'<path d="M{x} {y - 9}V{y + 9}L{x + 15} {y}Z" fill="{CHALK}"/><path d="M{x + 34} {y}H{x + w}" stroke="#3D6A60" stroke-width="4" stroke-linecap="round"/>'
            f'<path d="M{x + 34} {y}H{x + 34 + (w - 34) * at}" stroke="{MARIGOLD}" stroke-width="4" stroke-linecap="round"/><circle cx="{x + 34 + (w - 34) * at}" cy="{y}" r="9" fill="{MARIGOLD}"/>')


def shell(w, h, body):
    return (f'<rect x="1" y="1" width="{w - 2}" height="{h - 2}" rx="18" fill="{DEEP}" stroke="#2B5148" stroke-width="2"/>'
            + mark(36, 30, 11, CHALK, MARIGOLD) + text("GrandMath", 60, 37, 19, CHALK, weight=500)
            + text("Design concept, not a screenshot", w - 24, 37, 18, MARIGOLD, anchor="end") + f'<path d="M1 60H{w - 1}" stroke="#2B5148" stroke-width="2"/>' + body)


LABEL = "Design concept of the GrandMath window: a Lean definition of squaring in the editor, beside a picture of the plane being squared."
b = f'<path d="M256 60V699M748 60V699" stroke="#2B5148" stroke-width="2"/>'
b += text("Repositories", 24, 98, 18, SUB, weight=500)
for i, (t, s) in enumerate((("openai/math", "Lean and papers"), ("constantterm/gln", "Lean"))):
    b += text(t, 24, 142 + i * 64, 18, CHALK, weight=500) + text(s, 24, 166 + i * 64, 16, SUB)
b += text("+ Add a repository", 24, 274, 18, MARIGOLD)
b += text("Lessons", 24, 346, 18, SUB, weight=500)
for i, t in enumerate(("Unit circle", "Squaring the plane", "Primes and residues")):
    if i == 1:
        b += f'<rect x="12" y="{360 + i * 38}" width="232" height="36" rx="8" fill="{CHALK}" fill-opacity=".1"/>'
    b += text(t, 24, 384 + i * 38, 18, CHALK if i == 1 else SUB)
b += text("Squaring.lean", 282, 98, 18, CHALK, weight=500) + code(282, 150, 17, 31)
b += f'<path d="M257 494H747" stroke="#2B5148" stroke-width="2"/>' + text("Ask", 282, 534, 18, SUB, weight=500)
b += text("Show what squaring does to the grid,", 282, 576, 19, CHALK) + text("and why two points land together.", 282, 604, 19, CHALK)
b += f'<rect x="282" y="634" width="440" height="42" rx="10" fill="none" stroke="#3D6A60" stroke-width="2"/>' + text("Claude, OpenAI or OpenRouter", 300, 661, 17, SUB)
b += text("Animation", 774, 98, 18, CHALK, weight=500) + plane(968, 372, 138) + scrub(782, 666, 386, 1.0)
save("concept", 1200, 700, shell(1200, 700, b), LABEL)
b = text("Squaring.lean", 28, 104, 24, CHALK, weight=500) + code(28, 156, 21, 38)
b += '<path d="M1 540H639" stroke="#2B5148" stroke-width="2"/>' + text("Animation", 28, 584, 24, CHALK, weight=500) + plane(320, 850, 124) + scrub(36, 1146, 568, 1.0)
save("concept-narrow", 640, 1190, shell(640, 1190, b), LABEL)

# ---------------------------------------------------------------- architecture, from SPECS.md section 3
APP = ("Desktop app", "linked with Zed, GPL", (("GrandMath", "grandmath"), ("Panels", "gm_panel"), ("Zed's editor", "pinned crates")))
LAYERS = (
    ("Views", "draw a scene", (("Native view", "gm_native"), ("Web view", "gm_web_host"), ("Studio, browser", "run without the editor"))),
    ("Scene, version 1", "One file. Every view computes the same frame from it.", None),
    ("Authoring", "makes scenes", (("Scene author", "gm_author"), ("Layout", "gm_layout"), ("AI drafting", "gm_ai"), ("Proof gate", "gm_verify"))),
    ("Reading", "understands code", (("Library index", "gm_index"), ("Lean extractor", "gm_extract"), ("Rust to Lean", "gm_rust2lean"), ("Repositories", "gm_repos"))),
    ("Libraries", "any Git repository", (("openai/math", "Lean"), ("constantterm/gln", "Lean"), ("Your own", "Lean or Rust"))),
)
ARCH = ("Architecture in layers. Libraries are read by the index, the Lean extractor and the Rust to Lean translator. Authoring turns them into scenes. "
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
                b += text(t, bx + 16, by + bh * .43, fs, c["ink"], weight=500)
                b += text(code_name, bx + 16, by + bh * .78, cs, c["teal"], "code" if "_" in code_name or "/" in code_name or code_name == "grandmath" else "ui")
        y += h
        if n < len(LAYERS):
            b += arrow(f"M{W / 2} {y + 35}V{y + 9}", c["accent"], (W / 2, y + 8), -90)
            y += 42
    save(f"architecture-{'narrow-' if narrow else ''}{c['name']}", W, y + 2, b, ARCH)


# ---------------------------------------------------------------- roadmap, from SPECS.md section 13
PHASES = (
    ("Design", "Specification, proofs of the design and this brand", "Under way"),
    ("0  Foundation", "Workspace, scene core, first link to Zed", "A GrandMath window opens on Zed's editor"),
    ("1  First stage", "Native player with a timeline", "Euclid's algorithm plays, scrubs and opens its code"),
    ("2  Lean route", "Lean support, repositories, library map", "A declaration from each first library opens as a scene"),
    ("3  React, AI, devices", "Web view, charts, AI drafting, GPU", "Both views match the same reference frames"),
    ("4  Rust and learning", "Charon and Aeneas, lesson paths, reviews", "A Rust function becomes a proof and a scene"),
    ("5  Release", "Windows and Linux, signed builds, accessibility", "Every required feature has a passing test"),
)


def roadmap(c, narrow):
    W = 640 if narrow else 1200
    step = 172 if narrow else 88
    y0 = 40 if narrow else 84
    b = "" if narrow else text("What gets built", 372, 30, 18, c["soft"]) + text("It ends when", 790, 30, 18, c["soft"])
    last = y0 + step * (len(PHASES) - 1)
    b += f'<path d="M24 {y0}V{last}" stroke="{c["line"]}" stroke-width="3"/>'
    for i, (name, what, gate) in enumerate(PHASES):
        y = y0 + i * step
        b += (f'<circle cx="24" cy="{y}" r="14" fill="{MARIGOLD}"/>' if i == 0 else
              f'<circle cx="24" cy="{y}" r="10" fill="{c["paper"]}" stroke="{c["line"]}" stroke-width="3"/>')
        if narrow:
            b += text(name, 62, y + 10, 29, c["ink"], weight=600)
            b += text(what, 62, y + 48, 22, c["soft"]) + para(f"Done when: {gate[0].lower() + gate[1:] if gate[:5] != 'Eucli' else gate}" if i else gate, 62, y + 80, W - 70, 22, c["accent"], 1.25)[0]
        else:
            b += text(name, 62, y + 8, 24, c["ink"], weight=600)
            for s_, x, lim, col in ((what, 372, 390, c["soft"]), (gate, 790, 405, c["ink"])):
                n = len(wrap(s_, lim, 20))
                b += para(s_, x, y + 7 - (n - 1) * 13, lim, 20, col, 1.3)[0]
            if i:
                b += f'<path d="M62 {y - step / 2}H{W}" stroke="{c["line"]}" stroke-width="1" stroke-opacity=".6"/>'
    save(f"roadmap-{'narrow-' if narrow else ''}{c['name']}", W, last + (126 if narrow else 40), b,
         "Roadmap. Design is under way. Then: " + "; ".join(f"{n.replace('  ', ' ')}, done when: {g}" for n, _, g in PHASES[1:]) + ".")


for theme in (LIGHT, DARK):
    for narrow in (False, True):
        architecture(theme, narrow)
        roadmap(theme, narrow)
    routes(theme)
    routes_narrow(theme)

# The picture GitHub shows when the repository is linked elsewhere (Settings > Social preview)
import subprocess  # noqa: E402

subprocess.run(["node", str(ROOT / "brand/src/render.js"), "1", f"{OUT / 'hero.svg'},{OUT / 'social-preview.png'},1280,640"], check=True)
