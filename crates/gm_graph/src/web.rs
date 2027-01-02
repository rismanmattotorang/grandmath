// Copyright 2026 Dirac R&D Team (https://dirac.id)
// SPDX-License-Identifier: Apache-2.0
// From Nafs-Aql, `FastGraph` and `FastGraph::ppr` in `rust/crates/nafs-kb/src/index.rs`, commit 30b3d65974439eda49e88f3911f84728dac3c8a5.
// grandmath: who names whom instead of passages and terms; flat arrays; the walk of everyone as well as from seeds; chains.
//! Who names whom, in two flat arrays, and what can be counted on it: how much rests on each
//! node, what is related to one, and how one rests on another.

use std::collections::VecDeque;

/// The neighbours of node `i` are `to[start[i]..start[i + 1]]`, in order and each once.
#[derive(Clone, Debug, Default)]
struct Rows {
    start: Vec<u32>,
    to: Vec<u32>,
}

impl Rows {
    /// From pairs that are sorted and have no copies.
    fn new(count: usize, pairs: &[(u32, u32)]) -> Self {
        let mut start = vec![0_u32; count + 1];
        for (from, _) in pairs {
            start[*from as usize + 1] += 1;
        }
        for at in 0..count {
            start[at + 1] += start[at];
        }
        let to = pairs.iter().map(|(_, to)| *to).collect();
        Self { start, to }
    }

    fn of(&self, at: u32) -> &[u32] {
        let at = at as usize;
        match (self.start.get(at), self.start.get(at + 1)) {
            (Some(from), Some(end)) => &self.to[*from as usize..*end as usize],
            _ => &[],
        }
    }
}

/// How often a walk goes on instead of starting again.
const DAMPING: f32 = 0.85;
const ROUNDS: usize = 30;
/// A walk from seeds is short, so that it stays near them.
const NEAR: f32 = 0.5;
const NEAR_ROUNDS: usize = 12;

#[derive(Clone, Debug, Default)]
pub struct Web {
    names: Rows,
    named_by: Rows,
}

impl Web {
    /// `pairs` say who names whom. Copies, loops and nodes beyond `count` are left out.
    pub fn new(count: usize, pairs: impl Iterator<Item = (u32, u32)>) -> Self {
        let inside = |at: u32| (at as usize) < count;
        let mut pairs: Vec<(u32, u32)> = pairs
            .filter(|(from, to)| from != to && inside(*from) && inside(*to))
            .collect();
        pairs.sort_unstable();
        pairs.dedup();
        let names = Rows::new(count, &pairs);
        for (from, to) in &mut pairs {
            std::mem::swap(from, to);
        }
        pairs.sort_unstable();
        Self {
            names,
            named_by: Rows::new(count, &pairs),
        }
    }

    pub fn len(&self) -> usize {
        self.names.start.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// What a node names.
    pub fn names(&self, at: u32) -> &[u32] {
        self.names.of(at)
    }

    /// What names a node.
    pub fn named_by(&self, at: u32) -> &[u32] {
        self.named_by.of(at)
    }

    /// How much rests on each node, directly or through others (PageRank): someone reads a
    /// declaration, goes to one that it names, and now and then opens the library anywhere.
    /// The parts add up to one.
    pub fn importance(&self) -> Vec<f32> {
        let count = self.len();
        let each = 1.0 / real(count.max(1));
        let mut here = vec![each; count];
        let mut next = vec![0.0_f32; count];
        for _ in 0..ROUNDS {
            next.fill(0.0);
            // Who names nothing leads nowhere, and the next visit begins anywhere.
            let mut lost = 0.0;
            for (at, visits) in (0_u32..).zip(&here) {
                let to = self.names(at);
                if to.is_empty() {
                    lost += visits;
                    continue;
                }
                let share = visits / real(to.len());
                for to in to {
                    next[*to as usize] += share;
                }
            }
            let anywhere = (1.0 - DAMPING + DAMPING * lost) * each;
            for visits in &mut next {
                *visits = anywhere + DAMPING * *visits;
            }
            std::mem::swap(&mut here, &mut next);
        }
        here
    }

    /// What belongs to one node, the closest first, and never the node itself: a walk along
    /// names in both directions that keeps coming back (personalised PageRank). What is named
    /// by few says more than what everybody names.
    pub fn related(&self, center: u32, most: usize) -> Vec<(u32, f32)> {
        let count = self.len();
        if center as usize >= count {
            return Vec::new();
        }
        let rare: Vec<f32> = (0_u32..)
            .take(count)
            .map(|at| 1.0 / (2.0 + real(self.named_by(at).len())).ln())
            .collect();
        let sides = |at: u32| self.names(at).iter().chain(self.named_by(at));
        let mut here = vec![0.0_f32; count];
        here[center as usize] = 1.0;
        let mut next = vec![0.0_f32; count];
        // Only where someone is has to be looked at, which is little of a large library.
        let mut open = vec![center];
        let mut reached = Vec::new();
        for _ in 0..NEAR_ROUNDS {
            for at in open.drain(..) {
                let visits = std::mem::take(&mut here[at as usize]);
                let all: f32 = sides(at).map(|to| rare[*to as usize]).sum();
                // Traces too small to matter would spread over the whole library.
                if all <= 0.0 || visits < 1e-7 {
                    continue;
                }
                let share = NEAR * visits / all;
                for to in sides(at) {
                    let place = &mut next[*to as usize];
                    if *place == 0.0 {
                        reached.push(*to);
                    }
                    *place += share * rare[*to as usize];
                }
            }
            if next[center as usize] == 0.0 {
                reached.push(center);
            }
            next[center as usize] += 1.0 - NEAR;
            std::mem::swap(&mut here, &mut next);
            std::mem::swap(&mut open, &mut reached);
        }
        let mut found: Vec<(u32, f32)> = open
            .into_iter()
            .filter(|at| *at != center)
            .map(|at| (at, here[at as usize]))
            .collect();
        found.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        found.truncate(most);
        found
    }

    /// The shortest way from a node to one that it rests on: each names the next.
    pub fn chain(&self, from: u32, to: u32) -> Option<Vec<u32>> {
        let count = self.len();
        if from as usize >= count || to as usize >= count {
            return None;
        }
        let mut before: Vec<Option<u32>> = vec![None; count];
        before[from as usize] = Some(from);
        let mut open = VecDeque::from([from]);
        while let Some(at) = open.pop_front() {
            if at == to {
                let mut chain = vec![to];
                let mut at = to;
                while at != from {
                    at = before[at as usize]?;
                    chain.push(at);
                }
                chain.reverse();
                return Some(chain);
            }
            for next in self.names(at) {
                if before[*next as usize].is_none() {
                    before[*next as usize] = Some(at);
                    open.push_back(*next);
                }
            }
        }
        None
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the size of a library is enough"
)]
fn real(count: usize) -> f32 {
    count as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4 rests on 3 and 2, both on 1, all on 0. 5 stands alone.
    fn web() -> Web {
        let pairs = [
            (4, 3),
            (4, 2),
            (3, 1),
            (2, 1),
            (1, 0),
            (4, 3),
            (2, 2),
            (9, 0),
        ];
        Web::new(6, pairs.into_iter())
    }

    #[test]
    fn copies_loops_and_strangers_are_left_out() {
        let web = web();
        assert_eq!(web.len(), 6);
        assert_eq!(web.names(4), [2, 3]);
        assert_eq!(web.named_by(0), [1]);
        assert!(web.names(2) == [1] && web.names(77).is_empty());
    }

    #[test]
    fn what_all_rest_on_is_most_important_and_the_parts_add_up() {
        let parts = web().importance();
        let sum: f32 = parts.iter().sum();
        assert!((sum - 1.0).abs() < 1e-4, "{sum}");
        assert!(parts[0] > parts[1] && parts[1] > parts[3] && parts[3] > parts[4]);
        assert!(Web::default().importance().is_empty());
    }

    #[test]
    fn related_begins_beside_the_node_and_never_reaches_strangers() {
        let near: Vec<u32> = web().related(4, 10).into_iter().map(|(at, _)| at).collect();
        assert_eq!(near.len(), 4, "{near:?}");
        assert!(near[..2].contains(&2) && near[..2].contains(&3), "{near:?}");
        assert!(web().related(5, 10).is_empty());
        assert!(web().related(99, 10).is_empty());
    }

    #[test]
    fn a_chain_is_shortest_and_follows_the_names() {
        let web = Web::new(5, [(4, 3), (3, 2), (2, 0), (4, 1), (1, 0)].into_iter());
        assert_eq!(web.chain(4, 0), Some(vec![4, 1, 0]));
        assert_eq!(web.chain(0, 4), None);
        assert_eq!(web.chain(2, 2), Some(vec![2]));
        assert_eq!(web.chain(2, 9), None);
    }
}
