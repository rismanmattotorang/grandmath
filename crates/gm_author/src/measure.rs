//! How much room a text needs, without a font system. Widths are in milli-units and lean
//! to the large side, so that a text that fits here fits on the screen.

/// Advance widths of Lexend Regular for the characters from space to `~`, per mille of the
/// text size. Read from `brand/fonts/Lexend-Regular.ttf`.
const LEXEND: [i64; 95] = [
    280, 236, 412, 678, 624, 839, 739, 205, 366, 366, 387, 591, 267, 394, 228, 557, 607, 500, 548,
    529, 620, 568, 557, 542, 579, 551, 228, 262, 524, 566, 524, 511, 965, 700, 681, 679, 748, 614,
    602, 766, 761, 478, 642, 732, 599, 864, 793, 782, 634, 782, 695, 624, 576, 740, 715, 996, 685,
    660, 659, 403, 557, 403, 579, 690, 500, 633, 630, 535, 634, 586, 393, 649, 595, 278, 265, 568,
    251, 921, 595, 615, 631, 630, 403, 479, 384, 605, 573, 800, 562, 581, 484, 411, 231, 411, 510,
];
/// Characters that Lexend does not have come from another font.
const OTHER: i64 = 800;
/// Code fonts give every character the same width. Lilex has 600.
const CODE: i64 = 602;

/// The height of a line, per mille of the text size. The renderers use the same.
pub(crate) const TEXT_LINE: i32 = 1250;
pub(crate) const CODE_LINE: i32 = 1500;

/// `value` times `per_mille`, rounded down.
pub(crate) fn share(value: i32, per_mille: i32) -> i32 {
    narrow((i64::from(value) * i64::from(per_mille)).div_euclid(1000))
}

pub(crate) fn narrow(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

pub(crate) fn count(length: usize) -> i32 {
    i32::try_from(length).unwrap_or(i32::MAX)
}

/// The width of one line in the interface font.
pub(crate) fn text_width(text: &str, size: i32) -> i32 {
    let units: i64 = text
        .chars()
        .map(|character| {
            usize::try_from(u32::from(character))
                .ok()
                .and_then(|code| code.checked_sub(32))
                .and_then(|index| LEXEND.get(index))
                .copied()
                .unwrap_or(OTHER)
        })
        .sum();
    narrow((units * i64::from(size)).div_euclid(1000))
}

pub(crate) fn code_width(characters: usize, size: i32) -> i32 {
    narrow((i64::from(count(characters)) * CODE * i64::from(size)).div_euclid(1000))
}

/// Breaks a text into lines of at most `width`. A word that is longer is cut.
pub(crate) fn wrap(text: &str, size: i32, width: i32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let longer = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if text_width(&longer, size) <= width {
                line = longer;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            line = shorten(word, size, width);
        }
        lines.push(line);
    }
    lines
}

/// The text, or its start with `…` so that it fits.
pub(crate) fn shorten(text: &str, size: i32, width: i32) -> String {
    if text_width(text, size) <= width {
        return text.to_owned();
    }
    let mut kept = text.to_owned();
    while kept.pop().is_some() {
        let shown = format!("{kept}…");
        if text_width(&shown, size) <= width {
            return shown;
        }
    }
    String::new()
}

/// Width and height of a formula, or nothing if it has a mistake.
#[allow(
    clippy::float_arithmetic,
    clippy::cast_possible_truncation,
    reason = "RaTeX measures with floats; the result is rounded up to an integer"
)]
pub(crate) fn formula_size(tex: &str, size: i32) -> Option<[i32; 2]> {
    let parsed = ratex_parser::parser::parse(tex).ok()?;
    let boxed = ratex_layout::layout(&parsed, &ratex_layout::LayoutOptions::default());
    let list = ratex_layout::to_display_list(&boxed);
    let scaled = |length: f64| (length * f64::from(size)).ceil() as i32;
    Some([scaled(list.width), scaled(list.total_height())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_fit_and_keep_every_word() {
        let text = "Every natural number has a prime factor, unless it is one";
        let lines = wrap(text, 24_000, 300_000);
        assert!(lines.len() > 2);
        assert!(lines.iter().all(|line| text_width(line, 24_000) <= 300_000));
        assert_eq!(lines.join(" "), text);
    }

    #[test]
    fn a_long_word_is_cut() {
        let line = shorten("RiemannHypothesis.verylongname", 20_000, 150_000);
        assert!(line.ends_with('…') && text_width(&line, 20_000) <= 150_000);
    }

    #[test]
    fn a_formula_has_a_size() {
        let [width, height] = formula_size(r"\frac{a}{b}", 1000).unwrap();
        assert!(width > 400 && height > 1000, "{width} {height}");
        assert_eq!(formula_size(r"\frac{", 1000), None);
    }
}
