//! Source text set so that it fits its place, and where each part of it lands.

use std::ops::Range;

use gm_scene::{Kind, Node};

use crate::Language;
use crate::measure::{CODE_LINE, code_width, count, share};
use crate::picture::node;

/// Code broken into lines that fit.
pub(crate) struct Listing {
    lines: Vec<Line>,
    pub size: i32,
    /// Lines that did not fit and are left out.
    pub hidden: usize,
}

struct Line {
    indent: usize,
    /// The bytes of the source on this line, without the indent.
    from: Range<usize>,
    text: String,
}

const LARGEST: i32 = 40_000;
/// Above this size no line may be broken: short code is set large, and long code is not
/// torn apart to make it larger.
const LARGEST_BROKEN: i32 = 28_000;
const SMALLEST: i32 = 17_000;

impl Listing {
    /// Sets `code` as large as it fits into `width` by `height`.
    pub fn new(code: &str, width: i32, height: i32) -> Self {
        let mut size = LARGEST;
        loop {
            let columns = usize::try_from(width / code_width(1, size))
                .unwrap_or(1)
                .max(20);
            let rows = usize::try_from(height / share(size, CODE_LINE))
                .unwrap_or(1)
                .max(1);
            let mut lines = broken(code, columns);
            let whole = size <= LARGEST_BROKEN || lines.len() <= code.lines().count();
            let fits = lines.len() <= rows && whole;
            if fits || size <= SMALLEST {
                let hidden = lines.len().saturating_sub(rows);
                lines.truncate(rows);
                return Self {
                    lines,
                    size,
                    hidden,
                };
            }
            size -= 1_000;
        }
    }

    pub fn height(&self) -> i32 {
        count(self.lines.len()) * share(self.size, CODE_LINE)
    }

    pub fn node(&self, id: &str, at: [i32; 2], width: i32, language: Language) -> Node {
        let text: Vec<String> = self
            .lines
            .iter()
            .map(|line| format!("{}{}", " ".repeat(line.indent), line.text))
            .collect();
        Node {
            x: Some(at[0]),
            y: Some(at[1]),
            w: Some(width),
            size: Some(self.size),
            lang: Some(language.name().to_owned()),
            text: Some(text.join("\n")),
            ..node(id, Kind::Code)
        }
    }

    /// The box around a part of the source: `[x, y, w, h]` from the corner of the listing.
    pub fn around(&self, part: &Range<usize>) -> Option<[i32; 4]> {
        let covered: Vec<(usize, &Line)> = self
            .lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.from.start < part.end && part.start < line.from.end)
            .collect();
        let (first, last) = (covered.first()?.0, covered.last()?.0);
        let mut left = usize::MAX;
        let mut right = 0;
        for (_, line) in &covered {
            let column = |byte: usize| {
                let inside = byte.clamp(line.from.start, line.from.end) - line.from.start;
                line.indent
                    + line
                        .text
                        .get(..inside)
                        .map_or(0, |text| text.chars().count())
            };
            left = left.min(column(part.start));
            right = right.max(column(part.end));
        }
        let row = share(self.size, CODE_LINE);
        let space = self.size / 5;
        Some([
            code_width(left, self.size) - space,
            count(first) * row,
            code_width(right - left, self.size) + space * 2,
            count(last + 1 - first) * row,
        ])
    }
}

/// Breaks long lines at spaces and indents what follows by four more.
fn broken(code: &str, columns: usize) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut start = 0;
    for source in code.split('\n') {
        let end = start + source.len();
        let mut indent = source.len() - source.trim_start().len();
        let mut from = start + indent;
        let last = start + source.trim_end().len();
        let mut wrapped = false;
        loop {
            let room = columns.saturating_sub(indent).max(10);
            let rest = code.get(from..last).unwrap_or_default();
            let cut = rest.char_indices().nth(room).map(|(at, _)| at);
            let length = match cut {
                None => rest.len(),
                Some(cut) => rest[..cut].rfind(' ').filter(|at| *at > 0).unwrap_or(cut),
            };
            lines.push(Line {
                indent,
                from: from..from + length,
                text: rest[..length].to_owned(),
            });
            from += length;
            from += code
                .get(from..last)
                .map_or(0, |rest| rest.len() - rest.trim_start().len());
            if from >= last {
                break;
            }
            if !wrapped {
                indent += 4;
                wrapped = true;
            }
        }
        start = end + 1;
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_is_broken_at_spaces_and_no_word_is_lost() {
        let code =
            "theorem t (a : Nat) (b : Nat) :\n    a + b = b + a ∧ something else that is long";
        let lines = broken(code, 30);
        assert!(
            lines
                .iter()
                .all(|line| line.indent + line.text.chars().count() <= 30)
        );
        let words = |text: &str| {
            text.split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let all: String = lines.iter().map(|line| format!("{} ", line.text)).collect();
        assert_eq!(words(&all), words(code));
    }

    #[test]
    fn the_box_follows_the_text() {
        let code = "theorem t\n  (α : Nat) : α = α";
        let listing = Listing::new(code, 900_000, 400_000);
        let part = code.find("(α").unwrap()..code.find(" : α").unwrap();
        let [x, y, w, h] = listing.around(&part).unwrap();
        let row = share(listing.size, CODE_LINE);
        let space = listing.size / 5;
        assert_eq!((x, y, h), (code_width(2, listing.size) - space, row, row));
        assert_eq!(w, code_width(9, listing.size) + 2 * space);
        assert_eq!(listing.around(&(500..501)), None);
    }

    #[test]
    fn too_much_code_is_cut_and_counted() {
        let code = "x\n".repeat(100);
        let listing = Listing::new(&code, 900_000, 300_000);
        assert!(listing.height() <= 300_000 && listing.hidden > 50);
    }
}
