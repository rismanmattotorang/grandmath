//! Putting several rankings together.

use std::collections::HashMap;

/// Fuses rankings by the places in them, so that their scores need not be comparable
/// (reciprocal rank fusion, Cormack et al. 2009). Each comes with a weight. Gives nodes with
/// their score, the best first; equal ones in the order of their numbers.
pub fn fuse(rankings: &[(f32, &[u32])]) -> Vec<(u32, f32)> {
    /// Softens the difference between the first places. The paper takes 60; 10 finds more of
    /// the theorems that a proof uses (`examples/premises.rs`).
    const SOFT: f32 = 10.0;
    let mut scores: HashMap<u32, f32> = HashMap::new();
    for (weight, ranking) in rankings {
        let mut place = SOFT;
        for node in *ranking {
            place += 1.0;
            *scores.entry(*node).or_default() += weight / place;
        }
    }
    let mut all: Vec<(u32, f32)> = scores.into_iter().collect();
    sort(&mut all);
    all
}

pub(crate) fn sort(scored: &mut [(u32, f32)]) {
    scored.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
}

/// The best of a sparse list of scores.
pub(crate) fn best(scores: HashMap<u32, f32>, count: usize) -> Vec<(u32, f32)> {
    let mut all: Vec<(u32, f32)> = scores.into_iter().collect();
    if all.len() > count && count > 0 {
        all.select_nth_unstable_by(count - 1, |a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        all.truncate(count);
    }
    sort(&mut all);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_two_rankings_agree_on_wins() {
        let fused = fuse(&[(1.0, &[1, 2, 3]), (1.0, &[4, 2, 5])]);
        assert_eq!(fused[0].0, 2);
    }
}
