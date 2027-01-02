//! A view as an SVG picture, for a page, a document or a printer.

use std::fmt::Write as _;

use crate::view::{ANYWHERE, Tie, View};

/// Colours of groups that hold up next to each other for colour-blind readers, on a light and
/// on a dark page. What belongs to a smaller group is grey.
pub const GROUPS: [[u32; 2]; 6] = [
    [0x00_90_7C, 0x22_A8_94],
    [0xD9_54_2B, 0xE2_69_3F],
    [0x3B_6F_D1, 0x6C_97_F0],
    [0xBE_85_00, 0xBE_90_15],
    [0x7A_4F_D0, 0x9C_7B_EA],
    [0xD0_56_8F, 0xDE_5F_95],
];
/// Of all smaller groups.
pub const OTHERS: [u32; 2] = [0x8A_9A_95, 0x8F_A5_9F];

/// Lines bend a little, half of them to each side, so that two do not hide each other.
/// The point that a curve of second degree bends to, for the line with this number.
pub fn bend(from: [f32; 2], to: [f32; 2], number: usize) -> [f32; 2] {
    let (x, y) = (to[0] - from[0], to[1] - from[1]);
    let side = if number.is_multiple_of(2) {
        -0.12
    } else {
        0.12
    };
    [
        f32::midpoint(from[0], to[0]) - y * side,
        f32::midpoint(from[1], to[1]) + x * side,
    ]
}

/// Where the head of an arrow touches the circle it leads to, and its two other corners.
pub fn head(bend: [f32; 2], to: [f32; 2], radius: f32, size: f32) -> Option<[[f32; 2]; 3]> {
    let (x, y) = (to[0] - bend[0], to[1] - bend[1]);
    let length = (x * x + y * y).sqrt();
    if length <= radius + size {
        return None;
    }
    let (x, y) = (x / length, y / length);
    let tip = [to[0] - x * radius, to[1] - y * radius];
    let back = [tip[0] - x * size, tip[1] - y * size];
    let half = size * 0.45;
    Some([
        tip,
        [back[0] - y * half, back[1] + x * half],
        [back[0] + y * half, back[1] - x * half],
    ])
}

const LETTERS: f32 = 13.0;

impl View {
    /// The picture as an SVG document. It follows the light or dark page that shows it.
    pub fn svg(&self, title: &str) -> String {
        let must: Vec<usize> = (0..self.things.len().min(1)).collect();
        let shown = self.labels(LETTERS, 1.0, ANYWHERE, &must, |_| true);
        let [left, top, width, height] = self.area().map(units);
        let (mut low, mut high) = (left, left + width);
        for label in &shown {
            let thing = &self.things[label.thing];
            let letters: f32 = thing.short().chars().map(|_| LETTERS * 0.62).sum();
            let start = units(thing.at[0]) + label.from_middle[0];
            low = low.min(start);
            high = high.max(start + letters);
        }
        let edge = 16.0;
        let mut out = String::new();
        let _ = write!(
            out,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{:.0} {:.0} {:.0} {:.0}" role="img" font-family="Inter, system-ui, sans-serif" font-size="{LETTERS}"><title>{}</title><style>"#,
            low - edge,
            top - edge,
            high - low + edge * 2.0,
            height + edge * 2.0,
            escaped(title),
        );
        for (dark, [ink, page]) in [(0, ["#0E3B34", "#F4F7F2"]), (1, ["#F4F7F2", "#0E3B34"])] {
            if dark == 1 {
                out.push_str("@media(prefers-color-scheme:dark){");
            }
            let _ = write!(
                out,
                "text{{fill:{ink};stroke:{page};stroke-width:3;paint-order:stroke}}circle{{stroke:{page};stroke-width:2}}.l{{fill:none;stroke:{ink};stroke-opacity:.28}}.p{{stroke-dasharray:4 4}}.h{{fill:{ink};fill-opacity:.4}}.o{{fill:#{:06x}}}",
                OTHERS[dark]
            );
            for (group, colours) in GROUPS.iter().enumerate() {
                let _ = write!(out, ".g{group}{{fill:#{:06x}}}", colours[dark]);
            }
            if dark == 1 {
                out.push('}');
            }
        }
        out.push_str("</style><g>");
        let place = |at: usize| self.things[at].at.map(units);
        for (
            number,
            Tie {
                from,
                to,
                in_statement,
            },
        ) in self.links.iter().enumerate()
        {
            let (a, b) = (place(*from), place(*to));
            let c = bend(a, b, number);
            let _ = write!(
                out,
                r#"<path class="{}" d="M{:.1} {:.1}Q{:.1} {:.1} {:.1} {:.1}"/>"#,
                if *in_statement { "l" } else { "l p" },
                a[0],
                a[1],
                c[0],
                c[1],
                b[0],
                b[1]
            );
            if let Some([tip, one, two]) = head(c, b, units(self.things[*to].radius) + 2.0, 7.0) {
                let _ = write!(
                    out,
                    r#"<path class="h" d="M{:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}z"/>"#,
                    tip[0], tip[1], one[0], one[1], two[0], two[1]
                );
            }
        }
        out.push_str("</g><g>");
        for thing in &self.things {
            let ([x, y], r) = (thing.at.map(units), units(thing.radius));
            let class = if thing.group < GROUPS.len() {
                format!("g{}", thing.group)
            } else {
                "o".to_owned()
            };
            let _ = write!(
                out,
                r#"<circle class="{class}" cx="{x:.1}" cy="{y:.1}" r="{r:.1}"><title>{} {}</title></circle>"#,
                thing.kind,
                escaped(&thing.name)
            );
        }
        out.push_str("</g><g>");
        for label in shown {
            let thing = &self.things[label.thing];
            let [x, y] = thing.at.map(units);
            let _ = write!(
                out,
                r#"<text x="{:.1}" y="{:.1}">{}</text>"#,
                x + label.from_middle[0],
                // The line that letters stand on.
                y + label.from_middle[1] + LETTERS * 0.95,
                escaped(&thing.short())
            );
        }
        out.push_str("</g></svg>\n");
        out
    }
}

#[expect(clippy::cast_precision_loss, reason = "a place in a picture")]
fn units(thousandths: i32) -> f32 {
    thousandths as f32 / 1000.0
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::{Group, Thing};

    #[test]
    fn a_picture_names_its_things_and_lets_no_name_be_markup() {
        let thing = |name: &str, x: i32, group| Thing {
            node: 0,
            name: name.into(),
            kind: "theorem",
            group,
            named_by: 1,
            names: 1,
            at: [x, 100_000],
            radius: 9_000,
        };
        let view = View {
            things: vec![thing("«a<b>»", 50_000, 0), thing("c", 400_000, 9)],
            links: vec![Tie {
                from: 0,
                to: 1,
                in_statement: true,
            }],
            groups: vec![Group {
                name: "c".into(),
                size: 2,
            }],
            size: [500_000, 200_000],
            ..View::default()
        };
        let svg = view.svg("a & b");
        assert!(svg.contains("<title>a &amp; b</title>"));
        assert!(svg.contains("«a&lt;b&gt;»</text>") && !svg.contains("<b>"));
        assert!(svg.contains(r#"class="g0""#) && svg.contains(r#"class="o""#));
        assert_eq!(svg.matches(r#"class="h""#).count(), 1);
    }

    #[test]
    fn an_arrow_ends_at_the_edge_of_its_circle() {
        let [tip, ..] = head([0.0, 0.0], [100.0, 0.0], 10.0, 6.0).unwrap();
        assert!((tip[0] - 90.0).abs() < 1e-3);
        assert!(head([0.0, 0.0], [10.0, 0.0], 10.0, 6.0).is_none());
    }
}
