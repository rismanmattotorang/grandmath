//! The words of names, statements and questions.

/// The parts of a Lean name: `Nat.gcd_dvd_left` gives nat, gcd, dvd, left, and `mulAssoc`
/// gives mul, assoc.
pub(crate) fn of_name(name: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut before = ' ';
    for letter in name.chars() {
        let starts = letter.is_uppercase() && before.is_lowercase();
        if (starts || !letter.is_alphanumeric()) && !word.is_empty() {
            words.push(stem(&std::mem::take(&mut word)));
        }
        if letter.is_alphanumeric() {
            word.extend(letter.to_lowercase());
        }
        before = letter;
    }
    if !word.is_empty() {
        words.push(stem(&word));
    }
    words
}

/// What a sign is called in the names of theorems.
fn sign(letter: char) -> Option<&'static str> {
    Some(match letter {
        '+' => "add",
        '-' => "sub",
        '*' | '×' | '·' => "mul",
        '/' => "div",
        '%' => "mod",
        '^' => "pow",
        '∣' => "dvd",
        '≤' | '≥' => "le",
        '<' | '>' => "lt",
        '=' => "eq",
        '≠' => "ne",
        '¬' => "not",
        '∧' => "and",
        '∨' => "or",
        '↔' => "iff",
        '∃' => "exists",
        '∈' => "mem",
        '∪' => "union",
        '∩' => "inter",
        '⊆' => "subset",
        '∘' => "comp",
        '√' => "sqrt",
        '∑' => "sum",
        '∏' => "prod",
        '∅' => "empty",
        '⁻' => "inv",
        _ => return None,
    })
}

/// The words of Lean code or of prose, with signs under their names.
pub(crate) fn of_text(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for piece in text.split_whitespace() {
        words.extend(of_name(piece));
        words.extend(piece.chars().filter_map(sign).map(str::to_owned));
    }
    // Variables say nothing.
    words.retain(|word| word.chars().count() > 1 && !EMPTY.contains(&word.as_str()));
    words
}

/// Words that are in every question.
const EMPTY: [&str; 59] = [
    "the",
    "of",
    "to",
    "and",
    "is",
    "are",
    "be",
    "it",
    "in",
    "on",
    "at",
    "an",
    "as",
    "by",
    "if",
    "then",
    "that",
    "this",
    "these",
    "those",
    "which",
    "when",
    "what",
    "does",
    "do",
    "has",
    "have",
    "with",
    "for",
    "from",
    "not",
    "or",
    "than",
    "their",
    "there",
    "its",
    "every",
    "each",
    "any",
    "all",
    "some",
    "only",
    "also",
    "can",
    "say",
    "lemma",
    "theorem",
    "about",
    "show",
    "prove",
    "lean",
    "statement",
    "how",
    "why",
    "where",
    "will",
    "was",
    "were",
    "number",
];

/// Cuts the endings that differ between a question and a documentation comment: "mapping" and
/// "mapped" give "map", "reverse" and "reversing" give "revers".
pub(crate) fn stem(word: &str) -> String {
    if !word.is_ascii() || word.len() < 4 {
        return word.to_owned();
    }
    let plural = match word.strip_suffix("ies") {
        Some(start) if start.len() > 2 => format!("{start}y"),
        _ => match word.strip_suffix('s') {
            Some(start) if start.len() > 2 && !start.ends_with(['s', 'u', 'i']) => start.to_owned(),
            _ => word.to_owned(),
        },
    };
    let mut start = plural.as_str();
    for ending in ["ing", "ed"] {
        if let Some(cut) = start.strip_suffix(ending)
            && cut.len() > 2
            && cut.contains(['a', 'e', 'i', 'o', 'u'])
        {
            start = cut;
            let mut last = start.bytes().rev();
            if let (Some(one), Some(two)) = (last.next(), last.next())
                && one == two
                && !matches!(one, b'l' | b's' | b'd')
            {
                start = &start[..start.len() - 1];
            }
            break;
        }
    }
    match start.strip_suffix('e') {
        Some(cut) if cut.len() > 3 => cut.to_owned(),
        _ => start.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_statements_give_the_same_words() {
        assert_eq!(of_name("Nat.gcd_dvd_left"), ["nat", "gcd", "dvd", "left"]);
        assert_eq!(of_name("List.mulAssoc'"), ["list", "mul", "assoc"]);
        assert_eq!(of_text("m ∣ n → n%m = 0"), ["dvd", "mod", "eq"]);
        assert_eq!(
            of_text("the larger of two divisors"),
            ["larger", "two", "divisor"]
        );
    }
}
