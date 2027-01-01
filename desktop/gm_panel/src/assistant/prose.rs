//! Text of the model, shown as text, mathematics and code. Images and addresses in it stay
//! the letters that they are (`GM-AGT-11`).

use gpui::{AnyElement, App, px};
use ui::prelude::*;

#[derive(Debug, PartialEq, Eq)]
enum Piece<'a> {
    Word(&'a str),
    Code(&'a str),
    Formula(&'a str),
}

/// Splits at spaces, but not inside `$…$` and backticks. A mark without its partner is a
/// letter like any other. The flag says whether a space follows.
fn pieces(text: &str) -> Vec<(Piece<'_>, bool)> {
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(['$', '`']) {
        let (before, marked) = rest.split_at(start);
        let (mark, inside) = marked.split_at(1);
        // TeX marks a formula on a line of its own with two dollars.
        let mark = if marked.starts_with("$$") { "$$" } else { mark };
        let inside = &inside[mark.len() - 1..];
        let Some(end) = inside.find(mark).filter(|end| *end > 0) else {
            let (word, after) = rest.split_at(start + 1);
            words(word, &mut pieces);
            rest = after;
            continue;
        };
        words(before, &mut pieces);
        rest = &inside[end + mark.len()..];
        let marked = &inside[..end];
        let piece = if mark == "`" {
            Piece::Code(marked)
        } else {
            Piece::Formula(marked)
        };
        pieces.push((piece, rest.starts_with(char::is_whitespace)));
    }
    words(rest, &mut pieces);
    pieces
}

fn words<'a>(text: &'a str, pieces: &mut Vec<(Piece<'a>, bool)>) {
    let ends_in_space = text.ends_with(char::is_whitespace);
    pieces.extend(
        text.split_whitespace()
            .map(|word| (Piece::Word(word), true)),
    );
    if let Some((Piece::Word(_), space)) = pieces.last_mut()
        && !text.trim().is_empty()
    {
        *space = ends_in_space;
    }
}

/// A paragraph that wraps.
pub(crate) fn prose(text: &str, cx: &App) -> AnyElement {
    let colors = cx.theme().colors();
    let size = TextSize::Default.rems(cx).to_pixels(px(16.));
    let row = pieces(text).into_iter().map(|(piece, space)| {
        div()
            .flex_none()
            .max_w_full()
            .when(space, |piece| piece.mr_1())
            .child(match piece {
                Piece::Word(word) => Label::new(word.to_owned()).into_any_element(),
                Piece::Code(code) => div()
                    .px_0p5()
                    .rounded_sm()
                    .bg(colors.element_background)
                    .text_ui_sm(cx)
                    .font_buffer(cx)
                    .child(code.to_owned())
                    .into_any_element(),
                Piece::Formula(tex) => match gm_native::inline_formula(tex, size, colors.text) {
                    Ok(formula) => formula.into_any_element(),
                    // What TeX does not understand is still readable as it was written.
                    Err(_) => Label::new(tex.to_owned()).into_any_element(),
                },
            })
    });
    h_flex().flex_wrap().children(row).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_come_in_pairs() {
        use Piece::{Code, Formula, Word};
        assert_eq!(
            pieces("If $a + b$ is `Nat.add a b`, good"),
            [
                (Word("If"), true),
                (Formula("a + b"), true),
                (Word("is"), true),
                (Code("Nat.add a b"), false),
                (Word(","), true),
                (Word("good"), false)
            ]
        );
        assert_eq!(
            pieces("costs 5$ now"),
            [
                (Word("costs"), true),
                (Word("5$"), false),
                (Word("now"), false)
            ]
        );
        assert_eq!(pieces("$$x$$"), [(Formula("x"), false)]);
        assert_eq!(pieces(""), []);
    }
}
