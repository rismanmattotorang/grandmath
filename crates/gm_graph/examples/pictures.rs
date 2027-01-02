//! Measures the analysis and the pictures of a library, in milliseconds.
//!
//! `cargo run --release -p gm_graph --example pictures <lean folder> [<name>...]`
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use gm_graph::{ANYWHERE, About, Graph, Modules};
use gm_index::Library;
use serde_json::{Map, Value, json};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut results = Map::new();
    let mut time = |what: &str, work: &mut dyn FnMut() -> Value| {
        let start = Instant::now();
        let found = work();
        let took = u64::try_from(start.elapsed().as_micros()).unwrap();
        let took = format!("{}.{}", took / 1000, took / 100 % 10);
        results.insert(
            what.to_owned(),
            json!({"milliseconds": took, "found": found}),
        );
    };
    let library = Arc::new(Library::scan(arguments[0].as_ref()).unwrap());
    let none = HashMap::new();
    let mut graph = None;
    time("graph", &mut || {
        graph = Some(Graph::of(&library).unwrap());
        json!({"declarations": library.statistics().declarations})
    });
    let graph = graph.unwrap();
    time("importance", &mut || {
        let parts = graph.importance();
        let mut best: Vec<u32> = (0..u32::try_from(parts.len()).unwrap()).collect();
        best.sort_by(|a, b| parts[*b as usize].total_cmp(&parts[*a as usize]));
        let first = best.iter().take(8);
        let names = first.map(|at| &graph.node(*at).unwrap().declaration.name);
        json!(names.collect::<Vec<_>>())
    });
    let mut picture = |what: String, about: About, most: usize| {
        time(&what, &mut || {
            let view = graph.view(about, most, &none);
            json!({"things": view.things.len(), "links": view.links.len(), "groups": view.groups.len()})
        });
    };
    for most in [90, 300, 1000, 3000] {
        picture(format!("whole {most}"), About::Whole, most);
    }
    for name in &arguments[1..] {
        picture(
            format!("about {name}"),
            About::One(graph.at(name).unwrap()),
            90,
        );
    }
    let big = graph.view(About::Whole, 1000, &none);
    time("labels 1000", &mut || {
        json!(big.labels(12.0, 0.5, ANYWHERE, &[], |_| true).len())
    });
    time("modules", &mut || {
        let view = Modules::of(library.clone()).view(About::Whole, 90, &none);
        json!({"of": view.of, "things": view.things.len()})
    });
    println!("{}", serde_json::to_string_pretty(&results).unwrap());
}
