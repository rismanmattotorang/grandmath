// Copyright 2026 Dirac R&D Team (https://dirac.id)
// SPDX-License-Identifier: Apache-2.0
// From Nafs-Aql, `rust/crates/nafs-kb/src/graph.rs`, commit 30b3d65974439eda49e88f3911f84728dac3c8a5.
// grandmath: a file of its own; flat arrays instead of maps, about five times faster with the same groups.
//! Groups of nodes that belong together more than chance would have it.

use std::cmp::Reverse;

/// Louvain community detection (Blondel et al. 2008) on an undirected weighted graph of `n` nodes. Returns a community
/// index per node, numbered from 0 by size (largest first). Deterministic: nodes are visited in index order.
pub fn louvain(n: usize, edges: &[(usize, usize, f64)]) -> Vec<usize> {
    // `node_of[i]`: the current super-node of original node i.
    let mut node_of: Vec<usize> = (0..n).collect();
    let mut level_edges: Vec<(usize, usize, f64)> = edges
        .iter()
        .filter(|e| e.0 < n && e.1 < n)
        .copied()
        .collect();
    let mut m = n;
    loop {
        let (comm, distinct) = one_level(m, &level_edges);
        for x in &mut node_of {
            *x = comm[*x];
        }
        if distinct == m {
            break;
        }
        // Aggregate: communities become nodes, edge weights summed (self-loops keep internal weight).
        for (a, b, _) in &mut level_edges {
            let (x, y) = (comm[*a], comm[*b]);
            (*a, *b) = (x.min(y), x.max(y));
        }
        // Stable, so that equal weights are summed in the same order every time.
        level_edges.sort_by_key(|e| (e.0, e.1));
        level_edges.dedup_by(|next, kept| {
            let same = (next.0, next.1) == (kept.0, kept.1);
            if same {
                kept.2 += next.2;
            }
            same
        });
        m = distinct;
    }
    // Renumber by size, largest first.
    let mut size = vec![0_usize; m];
    for c in &node_of {
        size[*c] += 1;
    }
    let mut order: Vec<usize> = (0..m).collect();
    order.sort_by_key(|c| (Reverse(size[*c]), *c));
    let mut rank = vec![0; m];
    for (i, c) in order.into_iter().enumerate() {
        rank[c] = i;
    }
    node_of.into_iter().map(|c| rank[c]).collect()
}

/// One Louvain pass: local moves until no node improves modularity; communities numbered 0..k densely, and k.
fn one_level(n: usize, edges: &[(usize, usize, f64)]) -> (Vec<usize>, usize) {
    // Neighbours of node i: `near[start[i]..start[i + 1]]`.
    let mut start = vec![0_usize; n + 1];
    let mut k = vec![0.0_f64; n];
    let mut m2 = 0.0;
    for &(a, b, w) in edges {
        k[a] += w;
        k[b] += w;
        m2 += 2.0 * w;
        if a != b {
            start[a + 1] += 1;
            start[b + 1] += 1;
        }
    }
    let mut comm: Vec<usize> = (0..n).collect();
    if m2 == 0.0 {
        return (comm, n);
    }
    for i in 0..n {
        start[i + 1] += start[i];
    }
    let mut free = start.clone();
    let mut near = vec![(0_usize, 0.0_f64); start[n]];
    for &(a, b, w) in edges {
        if a != b {
            near[free[a]] = (b, w);
            free[a] += 1;
            near[free[b]] = (a, w);
            free[b] += 1;
        }
    }
    let mut tot = k.clone();
    // The weight from the node at hand to each community beside it. Zero means not beside it.
    let mut w_to = vec![0.0_f64; n];
    let mut beside: Vec<usize> = Vec::new();
    for _ in 0..50 {
        let mut improved = false;
        for i in 0..n {
            let ci = comm[i];
            for &(j, w) in &near[start[i]..start[i + 1]] {
                let c = comm[j];
                if w_to[c] == 0.0 {
                    beside.push(c);
                }
                w_to[c] += w;
            }
            tot[ci] -= k[i];
            let gain = |c: usize| w_to[c] - tot[c] * k[i] / m2;
            let mut best = (ci, gain(ci));
            beside.sort_unstable();
            for &c in &beside {
                let g = gain(c);
                if g > best.1 + 1e-12 {
                    best = (c, g);
                }
            }
            for c in beside.drain(..) {
                w_to[c] = 0.0;
            }
            tot[best.0] += k[i];
            if best.0 != ci {
                comm[i] = best.0;
                improved = true;
            }
        }
        if !improved {
            break;
        }
    }
    let mut ids = vec![usize::MAX; n];
    let mut count = 0;
    for c in &mut comm {
        if ids[*c] == usize::MAX {
            ids[*c] = count;
            count += 1;
        }
        *c = ids[*c];
    }
    (comm, count)
}

#[cfg(test)]
mod tests {
    use super::louvain;

    #[test]
    fn rings_of_cliques_fall_apart_into_their_cliques_whatever_the_order() {
        let (cliques, each) = (12_usize, 5_usize);
        let mut edges = Vec::new();
        for clique in 0..cliques {
            let first = clique * each;
            for a in 0..each {
                edges.extend((a + 1..each).map(|b| (first + a, first + b, 1.0)));
            }
            edges.push((first, (first + each) % (cliques * each), 0.5));
        }
        let groups = louvain(cliques * each, &edges);
        for (at, group) in groups.iter().enumerate() {
            assert_eq!(*group, groups[at / each * each], "node {at}");
        }
        assert_eq!(groups.iter().max(), Some(&(cliques - 1)));
        edges.reverse();
        assert_eq!(groups, louvain(cliques * each, &edges));
    }

    #[test]
    fn nothing_to_join_leaves_each_alone() {
        assert_eq!(louvain(3, &[]), [0, 1, 2]);
        assert_eq!(louvain(0, &[]), Vec::<usize>::new());
        // An edge that leads nowhere is left out.
        assert_eq!(louvain(2, &[(0, 7, 1.0)]), [0, 1]);
    }
}
