//! What mathematicians say, and what Lean calls it.
//!
//! Names of theorems follow a convention: "a product does not depend on the order" is
//! `mul_comm`. Whoever does not know it cannot search by name. Each idea has a type, the
//! parts of names that stand for it, and the ways people say it. The list is ordinary data
//! that a person can read and extend.

use std::sync::LazyLock;

use serde::Deserialize;

use crate::words;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Idea {
    pub id: String,
    /// Parts of Lean names, the most telling first.
    pub lean: Vec<String>,
    /// Words and phrases of a question or a documentation comment.
    pub says: Vec<String>,
    /// Law, operation, relation, object, property, logic or method.
    pub kind: String,
}

struct Ontology {
    ideas: Vec<Idea>,
    /// The words of each phrase, with the idea it belongs to.
    phrases: Vec<(Vec<String>, usize)>,
}

static ONTOLOGY: LazyLock<Ontology> = LazyLock::new(|| {
    let mut ideas: Vec<Idea> = serde_json::from_str(include_str!("ideas.json")).unwrap_or_default();
    for part in ideas.iter_mut().flat_map(|idea| &mut idea.lean) {
        // In the form that names are cut to.
        *part = words::stem(part);
    }
    let phrases = ideas
        .iter()
        .enumerate()
        .flat_map(|(at, idea)| idea.says.iter().map(move |says| (words::of_name(says), at)))
        .collect();
    Ontology { ideas, phrases }
});

pub fn ideas() -> &'static [Idea] {
    &ONTOLOGY.ideas
}

/// The ideas that a text speaks of.
pub fn ideas_in(text: &str) -> Vec<&'static Idea> {
    spoken_in(text).into_iter().map(|(idea, _)| idea).collect()
}

/// The ideas that a text speaks of, each with the words that do so. A longer phrase hides the
/// shorter ones in it: "zero product" is one idea, and not also zero and a product.
pub(crate) fn spoken_in(text: &str) -> Vec<(&'static Idea, &'static [String])> {
    let words = words::of_name(text);
    let ontology = &*ONTOLOGY;
    let mut hits: Vec<(usize, &'static [String], usize)> = Vec::new();
    for (phrase, idea) in &ontology.phrases {
        if phrase.is_empty() {
            continue;
        }
        let places = words.windows(phrase.len()).enumerate();
        hits.extend(
            places
                .filter(|(_, part)| *part == phrase.as_slice())
                .map(|(start, _)| (start, phrase.as_slice(), *idea)),
        );
    }
    let mut found: Vec<(usize, &'static [String])> = hits
        .iter()
        .filter(|(start, phrase, _)| {
            !hits.iter().any(|(other, longer, _)| {
                longer.len() > phrase.len()
                    && other <= start
                    && start + phrase.len() <= other + longer.len()
            })
        })
        .map(|(_, phrase, idea)| (*idea, *phrase))
        .collect();
    found.sort_unstable();
    found.dedup_by_key(|(idea, _)| *idea);
    found
        .into_iter()
        .filter_map(|(idea, phrase)| Some((ontology.ideas.get(idea)?, phrase)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_can_be_read_and_names_each_idea_once() {
        let mut ids: Vec<&str> = ideas().iter().map(|idea| idea.id.as_str()).collect();
        assert!(ids.len() > 80);
        ids.sort_unstable();
        let all = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), all);
        for idea in ideas() {
            assert!(
                !idea.lean.is_empty() && !idea.says.is_empty(),
                "{}",
                idea.id
            );
        }
    }

    #[test]
    fn what_people_say_leads_to_what_lean_calls_it() {
        let found = ideas_in("The greatest common divisor does not depend on the order.");
        let ids: Vec<&str> = found.iter().map(|idea| idea.id.as_str()).collect();
        assert!(ids.contains(&"greatest common divisor") && ids.contains(&"commutativity"));
    }
}
