//! Model text on its way to the screen.

/// Takes the danger out of model text (`GM-AGT-11`): images become their description, and a
/// link shows where it leads instead of hiding it behind a label.
pub fn plain(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let image = rest[..open].ends_with('!');
        let parts = rest[open + 1..].split_once("](").and_then(|(label, tail)| {
            let (target, tail) = tail.split_once(')')?;
            (!label.contains(['[', '\n']) && !target.contains('\n'))
                .then_some((label, target, tail))
        });
        let Some((label, target, tail)) = parts else {
            shown.push_str(&rest[..=open]);
            rest = &rest[open + 1..];
            continue;
        };
        shown.push_str(&rest[..open - usize::from(image)]);
        shown.push_str(label);
        if !image {
            shown.push_str(&format!(" ({target})"));
        }
        rest = tail;
    }
    shown.push_str(rest);
    // HTML is not rendered, but a Markdown view might try.
    shown
        .replace("<img", "< img")
        .replace("<script", "< script")
        .replace("<iframe", "< iframe")
}

/// Text from a repository or from the learner, marked so that the model can tell it from
/// its instructions (`GM-AI-4`).
pub(crate) fn data(label: &str, text: &str) -> String {
    format!(
        "<data about=\"{label}\">\n{}\n</data>\n",
        text.replace("</data", "<\\/data")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_images_are_laid_open() {
        assert_eq!(
            plain("see [here](https://x.y/?q=1) now"),
            "see here (https://x.y/?q=1) now"
        );
        assert_eq!(plain("a ![dot](https://x.y/a.png) b"), "a dot b");
        assert_eq!(plain("xs[0] and [1, 2](n)"), "xs[0] and 1, 2 (n)");
        assert_eq!(plain("list [a, b] stays"), "list [a, b] stays");
    }

    #[test]
    fn data_cannot_close_its_own_mark() {
        assert_eq!(data("x", "a</data>b").matches("</data>").count(), 1);
    }
}
