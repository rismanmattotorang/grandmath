//! Puts a frame on the screen with GPUI.

use gm_scene::{Canvas, Role};
use gpui::{
    App, BorderStyle, Bounds, ContentMask, FillOptions, FillRule, Font, Hsla, IntoElement, LineCap,
    LineJoin, PathBuilder, PathStyle, Pixels, Point, StrokeOptions, Styled as _, TextAlign,
    TextRun, Window, canvas, point, px, quad, rgb, size,
};

use crate::composite::TEXT_LINE;
use crate::formula::Formula;
use crate::frame::{Align, Face, Frame, Placed};
use crate::geometry::{Outline, Segment, Vector};

/// The colour of each role. The values are GrandMath's brand colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub ink: Hsla,
    pub paper: Hsla,
    pub accent: Hsla,
    pub rust: Hsla,
    pub teal: Hsla,
    pub muted: Hsla,
    /// Letters are thin, so those in accent, rust, teal and muted need more contrast than
    /// shapes: 4.5 to 1 on paper (`GM-A11Y-3`). These are the colours of the editor theme.
    pub letters: [Hsla; 4],
}

impl Palette {
    pub fn light() -> Self {
        Self {
            ink: rgb(0x0E3B34).into(),
            paper: rgb(0xF4F7F2).into(),
            accent: rgb(0xFFB627).into(),
            rust: rgb(0xD9542B).into(),
            teal: rgb(0x2A8C82).into(),
            muted: rgb(0x5E7671).into(),
            letters: [0x7A5300, 0xA33A15, 0x1A655D, 0x4A625C].map(|colour| rgb(colour).into()),
        }
    }

    pub fn dark() -> Self {
        Self {
            ink: rgb(0xF4F7F2).into(),
            paper: rgb(0x0E3B34).into(),
            accent: rgb(0xFFB627).into(),
            rust: rgb(0xD9542B).into(),
            teal: rgb(0x2A8C82).into(),
            muted: rgb(0xA9BDB7).into(),
            letters: [0xFFC95C, 0xFFA685, 0x8EDACF, 0xB3C6C0].map(|colour| rgb(colour).into()),
        }
    }

    fn colour(&self, role: Role, opacity: f32) -> Option<Hsla> {
        let colour = match role {
            Role::Ink => self.ink,
            Role::Paper => self.paper,
            Role::Accent => self.accent,
            Role::Rust => self.rust,
            Role::Teal => self.teal,
            Role::Muted => self.muted,
            Role::None => return None,
        };
        Some(colour.opacity(opacity))
    }

    fn letter_colour(&self, role: Role, opacity: f32) -> Option<Hsla> {
        let [accent, rust, teal, muted] = self.letters;
        let colour = match role {
            Role::Accent => accent,
            Role::Rust => rust,
            Role::Teal => teal,
            Role::Muted => muted,
            Role::Ink | Role::Paper | Role::None => return self.colour(role, opacity),
        };
        Some(colour.opacity(opacity))
    }
}

/// Where the canvas sits: as large as fits in `bounds`, in the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    origin: Point<Pixels>,
    scale: f32,
}

impl Fit {
    fn new(canvas: Canvas, bounds: Bounds<Pixels>) -> Self {
        let (width, height) = (canvas.w as f32, canvas.h as f32);
        let scale = (f32::from(bounds.size.width) / width)
            .min(f32::from(bounds.size.height) / height)
            .max(0.);
        Self {
            origin: bounds.center() - point(px(width * scale / 2.), px(height * scale / 2.)),
            scale,
        }
    }

    fn point(&self, at: Vector) -> Point<Pixels> {
        self.origin + point(px(at.x * self.scale), px(at.y * self.scale))
    }
}

/// Where [`paint`] puts an area of the canvas: left, top, width and height.
pub fn on_screen(area: [i32; 4], canvas: Canvas, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    let fit = Fit::new(canvas, bounds);
    let [x, y, w, h] = area.map(|value| value as f32);
    Bounds::from_corners(
        fit.point(Vector { x, y }),
        fit.point(Vector { x: x + w, y: y + h }),
    )
}

/// The fonts of a picture. Code needs one where every character has the same width.
#[derive(Clone, Debug)]
pub struct Fonts {
    pub interface: Font,
    pub code: Font,
}

/// Paints `frame` into `bounds`.
pub fn paint(
    frame: &Frame,
    canvas: Canvas,
    palette: &Palette,
    fonts: &Fonts,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let fit = Fit::new(canvas, bounds);
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for run in frame.placed.chunk_by(|a, b| batch(a) == batch(b)) {
            let mut paint_run = |window: &mut Window| {
                for placed in run {
                    paint_one(placed, fit, palette, fonts, window, cx);
                }
            };
            // GPUI finds an order for every layer. Shapes of one kind keep the order in which
            // they are painted, so they can share a layer. Text mixes kinds and cannot.
            if batch(&run[0]) == Batch::Text {
                paint_run(window);
            } else {
                window.paint_layer(paint_run);
            }
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Batch {
    Quads,
    Paths,
    Text,
}

fn batch(placed: &Placed) -> Batch {
    match placed {
        Placed::Rectangle { .. } => Batch::Quads,
        Placed::Fill { .. } | Placed::Stroke { .. } => Batch::Paths,
        Placed::Text { .. } => Batch::Text,
    }
}

fn paint_one(
    placed: &Placed,
    fit: Fit,
    palette: &Palette,
    fonts: &Fonts,
    window: &mut Window,
    cx: &mut App,
) {
    match placed {
        Placed::Rectangle {
            at,
            size: extent,
            corner,
            fill,
            stroke,
            stroke_width,
            opacity,
        } => {
            let stroke = palette.colour(*stroke, *opacity);
            // GPUI draws a border inside the bounds; a stroke sits on the edge.
            let width = px(stroke.map_or(0., |_| stroke_width * fit.scale));
            let bounds = Bounds::new(
                fit.point(*at),
                size(px(extent.x * fit.scale), px(extent.y * fit.scale)),
            )
            .dilate(width / 2.);
            window.paint_quad(quad(
                bounds,
                if *corner > 0. {
                    px(corner * fit.scale) + width / 2.
                } else {
                    px(0.)
                },
                palette
                    .colour(*fill, *opacity)
                    .unwrap_or_else(gpui::transparent_black),
                width,
                stroke.unwrap_or_else(gpui::transparent_black),
                BorderStyle::Solid,
            ));
        }
        Placed::Fill {
            outline,
            role,
            letters,
            opacity,
        } => {
            let colour = if *letters {
                palette.letter_colour(*role, *opacity)
            } else {
                palette.colour(*role, *opacity)
            };
            let style = PathStyle::Fill(FillOptions {
                fill_rule: FillRule::NonZero,
            });
            paint_outline(outline, style, colour, fit, window);
        }
        Placed::Stroke {
            outline,
            role,
            width,
            opacity,
        } => {
            let style = PathStyle::Stroke(StrokeOptions {
                line_width: width * fit.scale,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..StrokeOptions::default()
            });
            paint_outline(outline, style, palette.colour(*role, *opacity), fit, window);
        }
        Placed::Text {
            text,
            at,
            size,
            align,
            face,
            colours,
            opacity,
        } => {
            let font = match face {
                Face::Interface => &fonts.interface,
                Face::Code => &fonts.code,
            };
            let size = px(size * fit.scale);
            let height = size * TEXT_LINE;
            for (row, line) in text.lines().enumerate() {
                let mut left = line.len();
                let runs: Vec<TextRun> = colours
                    .iter()
                    .map_while(|piece| {
                        let len = piece.length.min(left);
                        left -= len;
                        (len > 0).then(|| TextRun {
                            len,
                            font: font.clone(),
                            color: palette
                                .letter_colour(piece.role, *opacity)
                                .unwrap_or_else(gpui::transparent_black),
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        })
                    })
                    .collect();
                let shaped =
                    window
                        .text_system()
                        .shape_line(line.to_owned().into(), size, &runs, None);
                let before = match align {
                    Align::Left => px(0.),
                    Align::Centre => shaped.width / 2.,
                    Align::Right => shaped.width,
                };
                let origin = fit.point(*at) + point(-before, height * row as f32);
                // A line that cannot be painted leaves a gap; the rest still shows.
                let _ = shaped.paint(origin, height, TextAlign::Left, None, window, cx);
            }
        }
    }
}

/// A formula between words, as wide and high as it needs. The error says what TeX does not
/// understand.
pub fn inline_formula(
    tex: &str,
    size: Pixels,
    colour: Hsla,
) -> Result<impl IntoElement + use<>, String> {
    let formula = Formula::new(tex)?;
    let (width, height) = (size * formula.width, size * formula.height);
    let drawn = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let fit = Fit {
                scale: f32::from(size),
                origin: bounds.origin,
            };
            let style = PathStyle::Fill(FillOptions::default());
            paint_outline(&formula.outline, style, Some(colour), fit, window);
        },
    );
    Ok(drawn.w(width).h(height).flex_none())
}

fn paint_outline(
    outline: &Outline,
    style: PathStyle,
    colour: Option<Hsla>,
    fit: Fit,
    window: &mut Window,
) {
    let Some(colour) = colour else { return };
    let mut path = PathBuilder::default().with_style(style);
    for segment in &outline.0 {
        match *segment {
            Segment::Move(to) => path.move_to(fit.point(to)),
            Segment::Line(to) => path.line_to(fit.point(to)),
            Segment::Quadratic(control, to) => path.curve_to(fit.point(to), fit.point(control)),
            Segment::Cubic(first, second, to) => {
                path.cubic_bezier_to(fit.point(to), fit.point(first), fit.point(second));
            }
            Segment::Close => path.close(),
        }
    }
    // An outline without area, such as a line of length zero, paints nothing.
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_canvas_is_centred_and_keeps_its_shape() {
        let bounds = Bounds::new(point(px(10.), px(0.)), size(px(200.), px(50.)));
        let fit = Fit::new(Canvas { w: 1000, h: 500 }, bounds);
        assert_eq!(fit.point(Vector::new(0., 0.)), point(px(60.), px(0.)));
        assert_eq!(
            fit.point(Vector::new(1000., 500.)),
            point(px(160.), px(50.))
        );
    }
}
