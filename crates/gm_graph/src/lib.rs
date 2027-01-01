//! A library as a graph with types, and search through it (`SPECS.md`, section 15.4).
//!
//! Nodes are declarations, modules and mathematical ideas. Edges say how two of them belong
//! together: named in a statement, used in a proof, written in a module, about an idea. A
//! search starts with words, is widened by an ontology that knows how Lean names ideas, and
//! then follows the edges.
//!
//! The approach comes from the knowledge base of Nafs-Aql
//! (<https://github.com/rismanmattotorang/nafsaql>, Apache-2.0): an ontology that types what
//! is extracted, several rankings fused into one, and communities found with Louvain's
//! method, whose code is in `louvain.rs`.
#![allow(
    clippy::float_arithmetic,
    reason = "scores of a search, which order results and reach no scene"
)]

mod graph;
mod louvain;
mod ontology;
mod rank;
mod words;

pub use graph::{Edge, Found, Graph, Node};
pub use ontology::{Idea, ideas, ideas_in};
pub use rank::fuse;
