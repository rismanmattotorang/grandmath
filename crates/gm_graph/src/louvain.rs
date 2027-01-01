// Copyright 2026 Dirac R&D Team (https://dirac.id)
// SPDX-License-Identifier: Apache-2.0
// From Nafs-Aql, `rust/crates/nafs-kb/src/graph.rs`, commit 30b3d65974439eda49e88f3911f84728dac3c8a5.
// grandmath: split into a file of its own; indexing and names are unchanged.
//! Groups of nodes that belong together more than chance would have it.

use std::collections::HashMap;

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
        let comm = one_level(m, &level_edges);
        let distinct = {
            let mut c = comm.clone();
            c.sort_unstable();
            c.dedup();
            c.len()
        };
        for x in node_of.iter_mut() {
            *x = comm[*x];
        }
        if distinct == m {
            break;
        }
        // Aggregate: communities become nodes, edge weights summed (self-loops keep internal weight).
        let mut agg: HashMap<(usize, usize), f64> = HashMap::new();
        for &(a, b, w) in &level_edges {
            let (x, y) = (comm[a].min(comm[b]), comm[a].max(comm[b]));
            *agg.entry((x, y)).or_default() += w;
        }
        level_edges = agg.into_iter().map(|((a, b), w)| (a, b, w)).collect();
        level_edges.sort_by_key(|e| (e.0, e.1));
        m = distinct;
    }
    // Renumber by size, largest first.
    let mut size: HashMap<usize, usize> = HashMap::new();
    for &c in &node_of {
        *size.entry(c).or_default() += 1;
    }
    let mut order: Vec<(usize, usize)> = size.into_iter().collect();
    order.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let rank: HashMap<usize, usize> = order
        .iter()
        .enumerate()
        .map(|(i, (c, _))| (*c, i))
        .collect();
    node_of.into_iter().map(|c| rank[&c]).collect()
}

/// One Louvain pass: local moves until no node improves modularity; communities numbered 0..k densely.
fn one_level(n: usize, edges: &[(usize, usize, f64)]) -> Vec<usize> {
    let mut adj: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
    let mut k = vec![0.0f64; n];
    let mut m2 = 0.0;
    for &(a, b, w) in edges {
        if a == b {
            k[a] += 2.0 * w;
            m2 += 2.0 * w;
            adj[a].push((a, 2.0 * w));
            continue;
        }
        adj[a].push((b, w));
        adj[b].push((a, w));
        k[a] += w;
        k[b] += w;
        m2 += 2.0 * w;
    }
    let mut comm: Vec<usize> = (0..n).collect();
    if m2 == 0.0 {
        return comm;
    }
    let mut tot = k.clone();
    let mut improved = true;
    let mut rounds = 0;
    while improved && rounds < 50 {
        improved = false;
        rounds += 1;
        for i in 0..n {
            let ci = comm[i];
            let mut w_to: HashMap<usize, f64> = HashMap::new();
            for &(j, w) in &adj[i] {
                if j != i {
                    *w_to.entry(comm[j]).or_default() += w;
                }
            }
            tot[ci] -= k[i];
            let gain = |c: usize, wic: f64| wic - tot[c] * k[i] / m2;
            let mut best = (ci, gain(ci, *w_to.get(&ci).unwrap_or(&0.0)));
            let mut cands: Vec<(usize, f64)> = w_to.into_iter().collect();
            cands.sort_by_key(|x| x.0);
            for (c, wic) in cands {
                let g = gain(c, wic);
                if g > best.1 + 1e-12 {
                    best = (c, g);
                }
            }
            tot[best.0] += k[i];
            if best.0 != ci {
                comm[i] = best.0;
                improved = true;
            }
        }
    }
    let mut ids: HashMap<usize, usize> = HashMap::new();
    comm.iter()
        .map(|c| {
            let l = ids.len();
            *ids.entry(*c).or_insert(l)
        })
        .collect()
}
