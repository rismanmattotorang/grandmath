//! Measures the search on questions with known answers, set by set.
//!
//! `cargo run --release -p gm_graph --example measure <lean folder> <questions.json>...`
#![allow(
    clippy::unwrap_used,
    clippy::float_arithmetic,
    clippy::cast_precision_loss
)]

use std::collections::BTreeMap;
use std::time::Instant;

use gm_graph::{Edge, Graph};
use gm_index::Library;
use serde_json::{Value, json};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let library = Library::scan(arguments[0].as_ref()).unwrap();
    let start = Instant::now();
    let graph = Graph::of(&library).unwrap();
    let built = start.elapsed().as_millis();
    let start = Instant::now();
    drop(Graph::of_names(&library));
    let names = start.elapsed().as_millis();
    let mut sets: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for path in &arguments[1..] {
        let questions: Vec<Value> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        for question in questions {
            let set = question["set"].as_str().unwrap_or("task set").to_owned();
            sets.entry(set).or_default().push(question);
        }
    }
    let mut results = Vec::new();
    for (set, questions) in &sets {
        for (ways, ideas) in [("words", false), ("words and ideas", true)] {
            let start = Instant::now();
            let places: Vec<Option<usize>> = questions
                .iter()
                .map(|question| {
                    let asked = question["question"].as_str().unwrap();
                    let answers = question["answers"].as_array().unwrap();
                    let found = graph.search(asked, &[], ideas, 150);
                    let found = graph.without_copies(asked, found);
                    found.iter().take(50).position(|found| {
                        let name = &graph.node(found.node).unwrap().declaration.name;
                        answers.iter().any(|answer| answer == name)
                    })
                })
                .collect();
            if ideas && std::env::var_os("SHOW").is_some() {
                for (question, place) in questions.iter().zip(&places) {
                    if place.is_none_or(|at| at > 4) {
                        let asked = question["question"].as_str().unwrap();
                        let found =
                            graph.without_copies(asked, graph.search(asked, &[], ideas, 30));
                        let names = found.iter().take(4);
                        let names: Vec<&str> = names
                            .map(|it| graph.node(it.node).unwrap().declaration.name.as_str())
                            .collect();
                        eprintln!("{place:?} {asked} {} {names:?}", question["answers"]);
                    }
                }
            }
            let took = start.elapsed().as_micros() / questions.len() as u128;
            let within = |most: usize| places.iter().flatten().filter(|at| **at < most).count();
            results.push(json!({
                "set": set, "ways": ways, "questions": questions.len(), "microseconds": took as u64,
                "first": within(1), "in5": within(5), "in10": within(10), "in50": within(50),
            }));
        }
    }
    let count = |kind: Edge| graph.edges().iter().filter(|edge| edge.2 == kind).count();
    let facts = json!({
        "declarations": graph.nodes().len(),
        "ideas": gm_graph::ideas().len(),
        "namedInStatements": count(Edge::States),
        "namedInProofs": count(Edge::Uses),
        "builtInMilliseconds": built as u64,
        "fromNamesInMilliseconds": names as u64,
        "results": results,
    });
    println!("{}", serde_json::to_string_pretty(&facts).unwrap());
}
