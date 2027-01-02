//! Prints the first 30 answers to each question of a file, for `research/search_by_meaning.py`:
//! `… --example candidates <lean folder> <questions.json>`
#![allow(clippy::unwrap_used)]

use gm_graph::Graph;
use gm_index::Library;
use serde_json::{Value, json};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let library = Library::scan(arguments[0].as_ref()).unwrap();
    let graph = Graph::of(&library).unwrap();
    let questions = std::fs::read(&arguments[1]).unwrap();
    for question in serde_json::from_slice::<Vec<Value>>(&questions).unwrap() {
        let text = question["question"].as_str().unwrap();
        let found = graph.without_copies(text, graph.search(text, true, 300));
        let found: Vec<Value> = found
            .iter()
            .take(30)
            .map(|found| {
                let declaration = &graph.node(found.node).unwrap().declaration;
                let path = library.module_path(declaration.module);
                json!([declaration.name, path, declaration.line])
            })
            .collect();
        println!(
            "{}",
            json!({ "set": question["set"], "question": text, "answers": question["answers"], "found": found })
        );
    }
}
