//! TeX to outlines. RaTeX lays formulas out with KaTeX's metrics, so the React stage,
//! which uses KaTeX itself, shows the same formula.

use ratex_font::{FontId, katex_ttf_glyph_char};
use ratex_layout::{LayoutOptions, layout, to_display_list, validate_layout};
use ratex_types::display_item::DisplayItem;
use ratex_types::path_command::PathCommand;
use ttf_parser::{Face, OutlineBuilder};

use crate::geometry::{Affine, Outline, Segment, Vector};

/// A formula in units of its font size, with the top left corner at the origin.
#[derive(Clone, Debug)]
pub struct Formula {
    pub outline: Outline,
    pub width: f32,
    pub height: f32,
}

impl Formula {
    pub fn new(tex: &str) -> Result<Self, String> {
        let parsed = ratex_parser::parser::parse(tex).map_err(|error| error.to_string())?;
        let layout = layout(&parsed, &LayoutOptions::default());
        validate_layout(&layout).map_err(|error| error.to_string())?;
        let list = to_display_list(&layout);
        let mut outline = Outline::default();
        for item in &list.items {
            add(item, &mut outline)?;
        }
        Ok(Self {
            outline,
            width: list.width as f32,
            height: list.total_height() as f32,
        })
    }
}

fn add(item: &DisplayItem, outline: &mut Outline) -> Result<(), String> {
    let at = |x: f64, y: f64| Vector::new(x as f32, y as f32);
    match item {
        DisplayItem::GlyphPath {
            x,
            y,
            scale,
            font,
            char_code,
            ..
        } => {
            let glyph = glyph(font, *char_code)?;
            let place = Affine::place(at(*x, *y), 0., *scale as f32);
            outline.0.extend(glyph.transformed(&place).0);
        }
        DisplayItem::Line {
            x,
            y,
            width,
            thickness,
            ..
        } => bar(at(*x, y - thickness / 2.), at(*width, *thickness), outline),
        DisplayItem::Rect {
            x,
            y,
            width,
            height,
            ..
        } => bar(at(*x, *y), at(*width, *height), outline),
        DisplayItem::Path {
            x,
            y,
            commands,
            fill: true,
            ..
        } => {
            let point = |px: f64, py: f64| at(x + px, y + py);
            outline
                .0
                .extend(commands.iter().map(|command| match *command {
                    PathCommand::MoveTo { x, y } => Segment::Move(point(x, y)),
                    PathCommand::LineTo { x, y } => Segment::Line(point(x, y)),
                    PathCommand::QuadTo { x1, y1, x, y } => {
                        Segment::Quadratic(point(x1, y1), point(x, y))
                    }
                    PathCommand::CubicTo {
                        x1,
                        y1,
                        x2,
                        y2,
                        x,
                        y,
                    } => Segment::Cubic(point(x1, y1), point(x2, y2), point(x, y)),
                    PathCommand::Close => Segment::Close,
                }));
        }
        DisplayItem::Path { fill: false, .. } => {
            return Err("this formula uses a stroked shape".into());
        }
    }
    Ok(())
}

fn bar(at: Vector, size: Vector, outline: &mut Outline) {
    let place = Affine::place(at, 0., 1.);
    let bar = Outline::rectangle(size.x, size.y).transformed(&place);
    outline.0.extend(bar.0);
}

/// The outline of one character, one unit per em, with the baseline at 0 and y down.
fn glyph(font: &str, code: u32) -> Result<Outline, String> {
    let missing = || format!("no font has the character U+{code:04X} ({font})");
    let id = FontId::parse(font).ok_or_else(missing)?;
    let bytes = ratex_katex_fonts::ttf_bytes(&format!("KaTeX_{font}.ttf")).ok_or_else(missing)?;
    let face = Face::parse(&bytes, 0).map_err(|error| error.to_string())?;
    let index = face
        .glyph_index(katex_ttf_glyph_char(id, code))
        .ok_or_else(missing)?;
    let mut pen = Pen {
        scale: 1. / f32::from(face.units_per_em()),
        outline: Outline::default(),
    };
    // Spaces have no outline.
    face.outline_glyph(index, &mut pen);
    Ok(pen.outline)
}

struct Pen {
    scale: f32,
    outline: Outline,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> Vector {
        Vector::new(x * self.scale, -y * self.scale)
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.outline.0.push(Segment::Move(self.at(x, y)));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.outline.0.push(Segment::Line(self.at(x, y)));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let segment = Segment::Quadratic(self.at(x1, y1), self.at(x, y));
        self.outline.0.push(segment);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let segment = Segment::Cubic(self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.outline.0.push(segment);
    }

    fn close(&mut self) {
        self.outline.0.push(Segment::Close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_what_lessons_use() {
        for tex in [
            r"\gcd(48,18)=\gcd(18,12)=\gcd(12,6)=6",
            r"\frac{a}{b}+\sqrt{x^2+y^2}",
            r"\sum_{n=1}^{\infty}\frac{1}{n^s}=\prod_p\frac{1}{1-p^{-s}}",
            r"\begin{pmatrix}a&b\\c&d\end{pmatrix}\in\mathrm{GL}_2(\mathbb{F}_p)",
            r"\forall x\in\mathbb{R},\ \exists n\in\mathbb{N}",
        ] {
            let formula = Formula::new(tex).unwrap_or_else(|error| panic!("{tex}: {error}"));
            assert!(formula.width > 1. && formula.height > 0.5, "{tex}");
            // Ink stays within the box, give or take the overhang of a slanted letter.
            for corner in formula
                .outline
                .0
                .iter()
                .filter_map(|segment| match segment {
                    Segment::Move(to) | Segment::Line(to) => Some(to),
                    _ => None,
                })
            {
                assert!(corner.x > -0.2 && corner.x < formula.width + 0.2, "{tex}");
                assert!(corner.y > -0.2 && corner.y < formula.height + 0.2, "{tex}");
            }
        }
    }

    #[test]
    fn explains_a_mistake() {
        assert!(Formula::new(r"\frac{1}").is_err());
        assert!(Formula::new(r"\notacommand").is_err());
    }
}
