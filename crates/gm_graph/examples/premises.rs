//! How many of the theorems that a proof uses are found from its statement alone. The theorem
//! and its links are left out of the graph.
//!
//! `cargo run --release -p gm_graph --example premises <lean folder>`
#![allow(
    clippy::unwrap_used,
    clippy::float_arithmetic,
    clippy::cast_precision_loss
)]

use std::collections::{HashMap, HashSet};

use gm_graph::{Edge, Graph};
use gm_index::{Kind, Library};
use rayon::prelude::*;
use serde_json::json;

fn main() {
    let folder = std::env::args().nth(1).unwrap();
    let library = Library::scan(folder.as_ref()).unwrap();
    let graph = Graph::of(&library).unwrap();
    let theorem = |at: u32| {
        let kind = graph.node(at).unwrap().declaration.kind;
        matches!(kind, Kind::Theorem | Kind::Lemma)
    };
    let mut used: HashMap<u32, HashSet<u32>> = HashMap::new();
    let mut stated: HashMap<u32, Vec<&str>> = HashMap::new();
    for (from, to, edge) in graph.edges() {
        if *edge == Edge::Uses && theorem(*from) && theorem(*to) {
            used.entry(*from).or_default().insert(*to);
        } else if *edge == Edge::States {
            stated
                .entry(*from)
                .or_default()
                .push(&graph.node(*to).unwrap().declaration.name);
        }
    }
    let mut goals: Vec<(u32, HashSet<u32>)> = used.into_iter().collect();
    goals.sort_unstable_by_key(|(at, _)| *at);
    // Every third is enough, and leaves no module out.
    let goals: Vec<_> = goals.into_iter().step_by(3).collect();
    for links in [false, true] {
        let recalls: Vec<[f64; 3]> = goals
            .par_iter()
            .map(|(at, used)| {
                let declaration = &graph.node(*at).unwrap().declaration;
                let statement = library.excerpt(declaration).unwrap().unwrap().statement;
                // Without its name, which would give the answer away.
                let goal = statement.replacen(declaration.name.rsplit('.').next().unwrap(), "", 1);
                let names = stated.get(at).map_or(&[][..], Vec::as_slice);
                let found = graph.for_goal(&goal, names, Some(*at), links, 50);
                [5, 10, 50].map(|most| {
                    let hits = found.iter().take(most).filter(|it| used.contains(&it.node));
                    hits.count() as f64 / used.len() as f64
                })
            })
            .collect();
        let mean = |at: usize| {
            let sum: f64 = recalls.iter().map(|recall| recall[at]).sum();
            (sum / recalls.len() as f64 * 1000.0).round() / 1000.0
        };
        println!(
            "{}",
            json!({ "links": links, "theorems": goals.len(), "recallAt5": mean(0), "recallAt10": mean(1), "recallAt50": mean(2) })
        );
    }
}
