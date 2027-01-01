//! What an editor needs to support Lean, without an editor: Unicode input, goals, finding
//! the right version, and a relay to Lean's language server (`SPECS.md`, section 4.2).

mod abbreviation;
mod goal;
mod relay;
mod tools;

pub use abbreviation::{Replacement, replacement};
pub use goal::{Goal, Hypothesis};
pub use relay::{BUILD, relay};
pub use tools::{Readiness, project, readiness};
