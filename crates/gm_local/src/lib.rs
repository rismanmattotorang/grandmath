//! Local AI: the assistant without a provider (`SPECS.md`, section 15).
//!
//! Smiley Core, the engine of Nafs-Aql, runs the model in a process of its own. On a graphics
//! card llama.cpp does, if the learner has it.

mod catalog;
mod client;
mod grammar;
mod guide;
mod llama;
mod machine;
mod prompt;
mod store;
mod transport;
pub mod worker;

pub use catalog::{
    Engine, Fit, Job, Model, OLDEST_BUILD, Plan, Size, default_model, model, models, suited,
};
pub use client::{Activity, ENGINE_COMMAND, Launch, Local, LocalError, serve};
pub use llama::Program;
pub use machine::{Card, Machine};
pub use store::{Progress, Store, StoreError};
pub use tokio_util::sync::CancellationToken;
pub use transport::{Hybrid, LocalAi};
