//! The proof gate (`SPECS.md`, section 8.2).
//!
//! Lean code from a model is a program: `#eval`, macros and `initialize` run while it is
//! compiled. So it is compiled in a [`Sandbox`] without network and without a view of the
//! learner's files (`GM-AGT-9`), and a separate process, which runs none of its code, then
//! decides with Lean's kernel whether the goal was proved (`GM-AGT-24`).

mod lean;
mod project;
mod sandbox;
pub mod text;

pub use lean::{
    Lean, Limits, Message, Position, Problem, Proved, Report, Severity, Verdict, VerifyError,
};
pub use project::{Project, ProjectError};
pub use sandbox::{Sandbox, SandboxUnavailable};
