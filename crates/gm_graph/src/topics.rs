// Copyright 2026 Dirac R&D Team (https://dirac.id)
// SPDX-License-Identifier: Apache-2.0
// From Nafs-Aql, `FastGraph::themes` in `rust/crates/nafs-kb/src/index.rs`, commit 30b3d65974439eda49e88f3911f84728dac3c8a5.
// grandmath: groups declarations by what they name instead of terms by shared passages; labels them with ideas.
//! What a library is about, found without a model: the groups of declarations that belong
//! together, each with the ideas in its names and the declarations that most others use.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::{Graph, ontology};

/// A group of declarations that name each other more than they name others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Topic {
    pub group: u32,
    /// How many declarations belong to it.
    pub size: usize,
    /// The ideas that its names speak of more than those of other groups do.
    pub ideas: Vec<&'static str>,
    /// What the others in the group use most, by node.
    pub central: Vec<u32>,
}

/// Two declarations that name each other are not yet a topic.
const LEAST: usize = 3;

impl Graph {
    /// The topics of the library, the largest first: at most `most`, each with up to `shown`
    /// ideas and declarations.
    pub fn topics(&self, most: usize, shown: usize) -> Vec<Topic> {
        let mut members: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (at, node) in (0_u32..).zip(self.nodes()) {
            members.entry(node.group).or_default().push(at);
        }
        let mut users = vec![0_usize; self.nodes().len()];
        for (from, to, _) in self.edges() {
            let group = |at: u32| self.node(at).map(|node| node.group);
            // Use from elsewhere says how known it is, not what this group is about.
            if group(*from) == group(*to) {
                users[*to as usize] += 1;
            }
        }
        let spoken: Vec<Vec<&'static ontology::Idea>> = (0_u32..)
            .zip(self.nodes())
            .map(|(at, _)| self.ideas_of(at))
            .collect();
        let mut everywhere: HashMap<&str, usize> = HashMap::new();
        for idea in spoken.iter().flatten() {
            *everywhere.entry(idea.id.as_str()).or_default() += 1;
        }
        // Groups are numbered by size.
        let large = members
            .into_iter()
            .filter(|(_, members)| members.len() >= LEAST);
        large
            .take(most)
            .map(|(group, mut members)| {
                let mut here: BTreeMap<&'static str, usize> = BTreeMap::new();
                for idea in members.iter().flat_map(|at| &spoken[*at as usize]) {
                    *here.entry(idea.id.as_str()).or_default() += 1;
                }
                let size = members.len();
                let mut ideas: Vec<(&'static str, f64)> = here
                    .into_iter()
                    .filter(|(_, often)| *often > 1)
                    .map(|(id, often)| {
                        let all = everywhere.get(id).copied().unwrap_or(often);
                        (id, weight(often, all, self.nodes().len()))
                    })
                    .collect();
                ideas.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
                members.sort_by_key(|at| (std::cmp::Reverse(users[*at as usize]), *at));
                members.truncate(shown);
                Topic {
                    group,
                    size,
                    ideas: ideas.into_iter().take(shown).map(|(id, _)| id).collect(),
                    central: members,
                }
            })
            .collect()
    }

    /// The ideas that the name of a declaration speaks of.
    pub(crate) fn ideas_of(&self, at: u32) -> Vec<&'static ontology::Idea> {
        let words = self.words_of(at);
        ontology::ideas()
            .iter()
            .filter(|idea| {
                let first = idea.lean.first();
                first.is_some_and(|part| words.contains(part))
            })
            .collect()
    }
}

/// How often an idea is here, and how rare it is in the library.
#[expect(
    clippy::cast_precision_loss,
    reason = "the size of a library is enough"
)]
fn weight(here: usize, everywhere: usize, all: usize) -> f64 {
    here as f64 * (1.0 + all as f64 / everywhere as f64).ln()
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_names_each_other_is_a_topic_with_its_ideas() {
        let text = "\
theorem Num.add_comm : a := b
theorem Num.add_assoc : a := Num.add_comm
theorem Num.add_left_comm : a := Num.add_comm Num.add_assoc
theorem Sets.union_empty : a := b
theorem Sets.union_self : a := Sets.union_empty
theorem Sets.subset_union : a := Sets.union_empty Sets.union_self
theorem Lone.zero : a := b
";
        let graph = crate::graph::tests::graph_of("topics", text).unwrap();
        let topics = graph.topics(10, 2);
        assert_eq!(topics.len(), 2, "one declaration alone is no topic");
        let first = |at: usize| {
            let central = topics[at].central[0];
            graph.node(central).unwrap().declaration.name.as_str()
        };
        let mut names = [first(0), first(1)];
        names.sort_unstable();
        assert_eq!(names, ["Num.add_comm", "Sets.union_empty"]);
        let sets = topics.iter().find(|topic| topic.ideas.contains(&"sets"));
        assert!(sets.is_some_and(|topic| topic.size == 3), "{topics:?}");
    }
}
