//! Reads the form of a Lean statement from its text: what is given, and what follows. This
//! knows brackets, not types. What it cannot read it shows as written.

use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub given: Vec<Given>,
    /// After the last colon outside brackets. For a definition, its type.
    pub conclusion: Option<Range<usize>>,
}

/// One group in brackets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    /// The bytes of the group in the statement, with its brackets.
    pub at: Range<usize>,
    pub names: Vec<String>,
    /// The type as written, in one line.
    pub of: String,
    /// In square brackets: a structure that Lean finds by itself.
    pub is_structure: bool,
}

impl Given {
    /// Says something that has to hold, and not what a thing is.
    pub fn is_assumption(&self) -> bool {
        const SIGNS: [&str; 15] = [
            "=", "<", ">", "≤", "≥", "≠", "∣", "∈", "∀", "∃", "∧", "∨", "¬", "↔", "⊆",
        ];
        if self.is_structure {
            return false;
        }
        let name_says_so = self.names.iter().all(|name| {
            let mut letters = name.chars();
            letters.next() == Some('h')
                && letters
                    .next()
                    .is_none_or(|second| !second.is_ascii_lowercase() || name.contains('_'))
        });
        // `→` alone is a function. In braces the signs make a subtype.
        name_says_so
            || (!self.of.starts_with('{') && SIGNS.iter().any(|sign| self.of.contains(sign)))
    }

    /// In words, as far as the type is a common one.
    pub fn words(&self) -> String {
        if self.is_structure {
            return structure(&self.of);
        }
        let names = listed(&self.names);
        if self.is_assumption() {
            return format!("Assume {}", self.of);
        }
        let several = self.names.len() > 1;
        match thing(&self.of, several) {
            Some(thing) if several => format!("{names} are {thing}"),
            Some(thing) => format!("{names} is {thing}"),
            None if several => format!("{names} have type {}", self.of),
            None => format!("{names} has type {}", self.of),
        }
    }
}

fn listed(names: &[String]) -> String {
    match names {
        [] => "It".to_owned(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// A common type in words, for one or several things.
pub(crate) fn thing(of: &str, several: bool) -> Option<String> {
    let of = of.trim();
    let word = match of {
        "ℕ" | "Nat" => "natural number",
        "ℤ" | "Int" => "integer",
        "ℚ" | "Rat" => "rational number",
        "ℝ" | "Real" => "real number",
        "ℂ" | "Complex" => "complex number",
        "Prop" if several => "statement",
        "Prop" => return Some("a statement, true or false".into()),
        "Bool" => "truth value",
        "String" => "text",
        "Type" | "Type*" | "Type _" => "type",
        _ if of.starts_with("Type ") || of.starts_with("Sort ") => "type",
        _ => {
            for (head, word) in [
                ("List ", "list"),
                ("Array ", "array"),
                ("Set ", "set"),
                ("Finset ", "finite set"),
                ("Multiset ", "multiset"),
            ] {
                if let Some(inner) = of.strip_prefix(head) {
                    let inner = thing(inner, true).unwrap_or_else(|| inner.to_owned());
                    return Some(counted(&format!("{word} of {inner}"), word, several));
                }
            }
            let (from, to) = outer_arrow(of)?;
            return Some(counted(
                &format!("function from {from} to {to}"),
                "function",
                several,
            ));
        }
    };
    Some(counted(word, word, several))
}

/// Puts `a` or `an` before one, or an `s` after the noun of several.
fn counted(words: &str, noun: &str, several: bool) -> String {
    if several {
        let rest = &words[noun.len()..];
        return format!("{noun}s{rest}");
    }
    let article = if noun.starts_with(['a', 'e', 'i', 'o']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {words}")
}

/// `A → B` with only one arrow, and that one outside brackets.
fn outer_arrow(of: &str) -> Option<(&str, &str)> {
    let (from, to) = of.split_once(" → ")?;
    let simple = |text: &str| !text.contains(['→', '(', ')', '[', ']', '{', '}', ',']);
    (simple(from) && simple(to)).then_some((from, to))
}

fn structure(of: &str) -> String {
    const KNOWN: [(&str, &str); 24] = [
        ("Group", "a group"),
        ("CommGroup", "a commutative group"),
        ("AddGroup", "a group, written with +"),
        ("AddCommGroup", "a commutative group, written with +"),
        ("Monoid", "a monoid"),
        ("CommMonoid", "a commutative monoid"),
        ("Semiring", "a semiring"),
        ("Ring", "a ring"),
        ("CommRing", "a commutative ring"),
        ("CommSemiring", "a commutative semiring"),
        ("IsDomain", "a domain: it has no zero divisors"),
        ("Field", "a field"),
        ("DivisionRing", "a division ring"),
        ("NumberField", "a number field"),
        ("TopologicalSpace", "a topological space"),
        ("MetricSpace", "a metric space"),
        ("NormedField", "a field with a norm"),
        ("CompactSpace", "compact"),
        (
            "T2Space",
            "Hausdorff: different points have separate surroundings",
        ),
        ("Fintype", "finite"),
        ("Finite", "finite"),
        ("Nonempty", "not empty"),
        ("LinearOrder", "ordered in a line"),
        ("PartialOrder", "partially ordered"),
    ];
    let of = of.split_once(" : ").map_or(of, |(_, of)| of).trim();
    let mut words = of.split_whitespace();
    let head = words.next().unwrap_or_default();
    let rest: Vec<&str> = words.collect();
    if let [of] = rest.as_slice()
        && let Some((_, words)) = KNOWN.iter().find(|(name, _)| *name == head)
    {
        return format!("{of} is {words}");
    }
    if let ("DecidableEq", [of]) = (head, rest.as_slice()) {
        return format!("Equality on {of} can be decided");
    }
    format!("With the structure {of}")
}

/// Reads a statement that starts with its keyword and name, such as [`gm_index::Excerpt`]
/// gives.
pub fn read(statement: &str) -> Reading {
    let mut given = Vec::new();
    let mut depth = 0_usize;
    let mut opened = 0;
    for (at, character) in statement.char_indices() {
        match character {
            '(' | '[' | '{' | '⦃' | '⟨' => {
                if depth == 0 {
                    opened = at;
                }
                depth += 1;
            }
            ')' | ']' | '}' | '⦄' | '⟩' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let at = opened..at + character.len_utf8();
                    given.extend(group(&statement[at.clone()], at));
                }
            }
            ':' if depth == 0 => {
                let rest = &statement[at + 1..];
                let start = at + 1 + (rest.len() - rest.trim_start().len());
                let end = at + 1 + rest.trim_end().len();
                return Reading {
                    given,
                    conclusion: (start < end).then_some(start..end),
                };
            }
            _ => {}
        }
    }
    Reading {
        given,
        conclusion: None,
    }
}

fn group(text: &str, at: Range<usize>) -> Option<Given> {
    let mut inside = text.chars();
    let bracket = inside.next()?;
    inside.next_back()?;
    let inside = one_line(inside.as_str());
    if bracket == '[' {
        return Some(Given {
            at,
            names: Vec::new(),
            of: inside,
            is_structure: true,
        });
    }
    // Brackets without a colon, such as the `.{u}` of a universe, give nothing.
    let (names, of) = inside
        .split_once(" : ")
        .or_else(|| inside.split_once(':'))?;
    // A default value, as in `(n : Nat := 0)`, is not part of the type.
    let of = of.split_once(":=").map_or(of, |(of, _)| of).trim();
    Some(Given {
        at,
        names: names.split_whitespace().map(str::to_owned).collect(),
        of: of.to_owned(),
        is_structure: false,
    })
}

pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(statement: &str) -> Vec<String> {
        read(statement).given.iter().map(Given::words).collect()
    }

    #[test]
    fn reads_what_is_given_and_what_follows() {
        let statement = "theorem Nat.gcd_le {G : Type*} [Group G] (m n : ℕ)\n    (hn : 0 < n) (f : ℕ → ℝ) (s : Finset ℕ) (x : Foo) :\n    gcd m n ≤ n";
        assert_eq!(
            words(statement),
            [
                "G is a type",
                "G is a group",
                "m and n are natural numbers",
                "Assume 0 < n",
                "f is a function from ℕ to ℝ",
                "s is a finite set of natural numbers",
                "x has type Foo",
            ]
        );
        let conclusion = read(statement).conclusion.unwrap();
        assert_eq!(&statement[conclusion], "gcd m n ≤ n");
    }

    #[test]
    fn a_statement_may_give_nothing() {
        let reading = read("theorem riemannHypothesis : RiemannHypothesis");
        assert!(reading.given.is_empty() && reading.conclusion.is_some());
        assert_eq!(read("structure Point").conclusion, None);
    }

    #[test]
    fn names_that_start_with_h_are_not_always_assumptions() {
        assert_eq!(
            words("def f (height : ℕ) (h : P) := 1"),
            ["height is a natural number", "Assume P"]
        );
    }
}
