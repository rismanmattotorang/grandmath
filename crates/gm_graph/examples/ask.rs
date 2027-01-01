//! Shows what a question finds, to see why: `… --example ask <lean folder> <question>`
#![allow(clippy::unwrap_used)]

use gm_graph::Graph;
use gm_index::Library;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let graph = Graph::of(&Library::scan(arguments[0].as_ref()).unwrap()).unwrap();
    for idea in gm_graph::ideas_in(&arguments[1]) {
        println!("idea: {} {:?}", idea.id, idea.lean);
    }
    for (place, found) in graph
        .search(&arguments[1], &[], true, 300)
        .iter()
        .enumerate()
    {
        let name = &graph.node(found.node).unwrap().declaration.name;
        if place < 12 || arguments[2..].contains(name) {
            println!("{place:>4} {:>7.2} {name}", found.score);
        }
    }
}
