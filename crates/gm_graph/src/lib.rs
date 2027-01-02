//! A library as a graph with types, and search through it (`SPECS.md`, section 15.4).
//!
//! Nodes are declarations, modules and mathematical ideas. Edges say how two of them belong
//! together: named in a statement, used in a proof, written in a module, about an idea. A
//! search starts with words, is widened by an ontology that knows how Lean names ideas, and
//! then follows the edges.
//!
//! The approach comes from the knowledge base of Nafs-Aql
//! (<https://github.com/rismanmattotorang/nafsaql>, Apache-2.0): an ontology that types what
//! is extracted, several rankings fused into one, and communities of what belongs together.
//! `louvain.rs`, `topics.rs`, `export.rs`, `web.rs`, `place.rs` and `view.rs` are its code,
//! changed for Lean libraries.
#![allow(
    clippy::float_arithmetic,
    reason = "scores, which order results, and places, which are rounded before they leave the crate"
)]

mod draw;
mod export;
mod graph;
mod louvain;
mod ontology;
mod place;
mod rank;
mod scope;
mod topics;
mod view;
mod web;
mod words;

pub use draw::{GROUPS, OTHERS, bend, head};
pub use export::{Dump, Entity, Format, RULES, Relation, Rule, Type};
pub use graph::{Edge, Found, Graph, Node};
pub use ontology::{Idea, ideas, ideas_in};
pub use rank::fuse;
pub use scope::{READ_IN_FULL, Scope};
pub use topics::Topic;
pub use view::{ANYWHERE, About, Group, Label, Modules, Thing, Tie, View};
pub use web::Web;
