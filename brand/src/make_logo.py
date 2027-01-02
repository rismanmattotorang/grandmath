"""Builds the logo files, the app icons and the Zed overlay. Run fetch_fonts.sh first."""
import pathlib
import subprocess
import tempfile

from PIL import Image

from gm import *

BRAND = ROOT / "brand"
LOGO, ICON, ZED = BRAND / "logo", BRAND / "app-icon", BRAND / "zed-overlay"
RES = ZED / "crates/zed/resources"
for d in (LOGO, ICON, RES / "windows", ZED / "assets/images"):
    d.mkdir(parents=True, exist_ok=True)


def render(scale, *jobs):
    subprocess.run(["node", str(BRAND / "src/render.cjs"), str(scale), *[",".join(map(str, j)) for j in jobs]], check=True)


# Logo files
for name, ink, dot in (("mark", BOARD, MARIGOLD), ("mark-reversed", CHALK, MARIGOLD), ("mark-mono", "#000000", "#000000")):
    (LOGO / f"{name}.svg").write_text(svg(96, 96, mark(48, 48, 34, ink, dot), "GrandMath"))
for name, ink in (("lockup", BOARD), ("lockup-reversed", CHALK)):
    w = round(108 + width("GrandMath", 58, weight=600) + 8)
    (LOGO / f"{name}.svg").write_text(svg(w, 96, mark(48, 48, 34, ink, MARIGOLD) + text("GrandMath", 104, 68.5, 58, ink, weight=600), "GrandMath"))
render(1, (LOGO / "mark.svg", LOGO / "mark.pdf", 96, 96), (LOGO / "lockup.svg", LOGO / "lockup.pdf", w, 96))

# App icons, one per Zed release channel
CHANNELS = {  # ground top, ground bottom, letter, point, construction lines
    "": ("#15524A", "#0A2E28", CHALK, MARIGOLD, CHALK),
    "-preview": ("#FFC44D", "#F5A100", BOARD, CHALK, BOARD),
    "-nightly": ("#22302D", "#0A1110", CHALK, "#62C4B9", CHALK),
    "-dev": ("#FAFCF9", "#DCE6E0", BOARD, RUST, BOARD),
}


def icon(channel, full_bleed=False):
    top, bottom, ink, dot, line = CHANNELS[channel]
    a, r = (512, 290) if full_bleed else (412, 232)
    shape = squircle(512, 512, a)
    grid = f"M512 {512 - a}V{512 + a}M{512 - a} 512H{512 + a}"
    if channel == "-dev":
        grid += "".join(f"M{512 + k * r / 2} {512 - a}V{512 + a}M{512 - a} {512 + k * r / 2}H{512 + a}" for k in (-3, -2, -1, 1, 2, 3))
    defs = (f'<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient>'
            f'<clipPath id="c"><path d="{shape}"/></clipPath>'
            '<filter id="s" x="-10%" y="-10%" width="120%" height="125%"><feDropShadow dx="0" dy="10" stdDeviation="9" flood-opacity=".32"/></filter></defs>')
    body = (f'<path d="{shape}" fill="url(#g)"{"" if full_bleed else " filter=" + chr(34) + "url(#s)" + chr(34)}/>'
            f'<g clip-path="url(#c)" fill="none" stroke="{line}" stroke-opacity=".17" stroke-width="3"><path d="{grid}"/><circle cx="512" cy="512" r="{r}"/></g>'
            + mark(512, 512, r, ink, dot))
    return svg(1024, 1024, body, "GrandMath app icon", defs)


def small(channel):
    """16 to 48 px: no construction lines and a larger letter, so it stays legible."""
    top, bottom, ink, dot, _ = CHANNELS[channel]
    return svg(1024, 1024, f'<path d="{squircle(512, 512, 512)}" fill="{bottom if channel in ("", "-nightly") else top}"/>' + mark(512, 512, 330, ink, dot), "GrandMath app icon")


SIZES = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 96, 128, 256]  # the sizes in Zed's own .ico
with tempfile.TemporaryDirectory() as tmp:
    tmp = pathlib.Path(tmp)
    for ch in CHANNELS:
        src = ICON / f"grandmath{ch}.svg"
        src.write_text(icon(ch))
        (tmp / "full.svg").write_text(icon(ch, True))
        (tmp / "small.svg").write_text(small(ch))
        render(1, (src, RES / f"app-icon{ch}@2x.png", 1024, 1024), (src, RES / f"app-icon{ch}.png", 512, 512),
               *[(tmp / ("small.svg" if s <= 48 else "full.svg"), tmp / f"{s}.png", s, s) for s in SIZES])
        frames = [Image.open(tmp / f"{s}.png").convert("RGBA") for s in SIZES]
        frames[-1].save(RES / f"windows/app-icon{ch}.ico", sizes=[(s, s) for s in SIZES], append_images=frames[:-1])
    Image.open(RES / "app-icon@2x.png").convert("RGBA").save(ICON / "GrandMath.icns")

    # Document icon: a chalk page, folded at the corner
    page = "M232 76H650L850 276V908Q850 948 810 948H232Q192 948 192 908V116Q192 76 232 76Z"
    doc = svg(1024, 1024, f'<path d="{page}" fill="{CHALK}" filter="url(#s)"/><path d="M650 76V236Q650 276 690 276H850Z" fill="#CFDCD5"/>'
              + mark(521, 590, 170, BOARD, MARIGOLD), "GrandMath document",
              '<defs><filter id="s" x="-10%" y="-10%" width="120%" height="125%"><feDropShadow dx="0" dy="8" stdDeviation="9" flood-opacity=".35"/></filter></defs>')
    (ICON / "document.svg").write_text(doc)
    render(1, (ICON / "document.svg", tmp / "doc.png", 1024, 1024))
    Image.open(tmp / "doc.png").convert("RGBA").save(RES / "Document.icns")

# In-app logo: Zed tints this file with one colour and draws it square, at 96 units
(ZED / "assets/images/zed_logo.svg").write_text(
    '<svg width="96" height="96" viewBox="0 0 96 96" fill="none" xmlns="http://www.w3.org/2000/svg">' + mark(48, 48, 39, "black", "black") + "</svg>\n")
