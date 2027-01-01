# GrandMath brand

![GrandMath app icon](zed-overlay/crates/zed/resources/app-icon.png)

## The mark

The G is a unit circle. Its first quadrant is left open, and the bar is the radius at angle 0. The marigold point sits on the circle at 45 degrees, the middle of the open quadrant. Set the point moving and its height draws a sine curve, which is what the README banner does.

Keep the point on the circle at 45 degrees in any still image. Leave clear space of at least the point's diameter around the mark.

| File | Use |
|---|---|
| `logo/mark.svg`, `logo/mark.pdf` | The mark on light backgrounds |
| `logo/mark-reversed.svg` | The mark on dark backgrounds |
| `logo/mark-mono.svg` | One colour only |
| `logo/lockup.svg`, `logo/lockup.pdf`, `logo/lockup-reversed.svg` | The mark with the name |
| `app-icon/` | Icon sources for each release channel, and `GrandMath.icns` and `GrandMath.ico` |

## Colour and type

| Name | Hex | Role |
|---|---|---|
| Board green | `#0E3B34` | Ground, and the mark on light |
| Chalk | `#F4F7F2` | Text and the mark on dark |
| Marigold | `#FFB627` | The point, and whatever is moving or selected |
| Rust | `#D9542B` | Supporting |
| Teal | `#2A8C82` | Supporting |

Marigold is too light for text on white. Use `#B87400` for lines there.

Names and interface text are set in Lexend, mathematics in STIX Two Text Italic, and code in Fira Code. All three use the SIL Open Font License.

## Replacing Zed's icons

`zed-overlay/` has the same paths and pixel sizes as the Zed source tree (checked against Zed commit `a83ce671`). From a Zed checkout:

```sh
cp -R path/to/grandmath/brand/zed-overlay/. .
```

This replaces the app icons for the stable, preview, nightly and dev channels, the Windows `.ico` files, the macOS document icon, and the logo on the welcome screen. It does not change the app's name, bundle identifiers, or the small `zed_*` icons in `assets/icons`.

## Rebuilding

Needs Python 3 with `uharfbuzz` and `pillow`, and Node with Playwright.

```sh
brand/src/fetch_fonts.sh
python3 brand/src/make_logo.py
python3 brand/src/make_readme.py
```
