//! GrandMath's AI assistant (`SPECS.md`, section 8).
//!
//! One loop serves every use case ([`Task::converse`], `GM-AGT-1`). A use case gives it
//! instructions, tools and the shape of the answer, and judges each answer with ordinary
//! code. The model proposes; Lean, the scene checker or the learner decides.
//!
//! Nothing here writes into a learner's files: every result is a proposal (`GM-AGT-8`).

pub mod cases;
pub mod cloud;
mod desk;
mod keys;
pub mod library;
pub mod mcp;
mod memory;
mod message;
mod provider;
mod quick;
mod record;
mod schema;
mod settings;
mod shown;
pub mod storyboard;
mod task;
mod tools;
mod transport;

pub use desk::{Checker, Desk, LocalFuture};
pub use keys::{KeyError, KeyStore, Secret, SystemKeys};
pub use memory::{Memory, Remembered};
pub use message::{Item, Reply, Request, Stop, ToolCall, ToolResult, ToolSpec, Usage};
pub use provider::Notice;
pub use settings::{
    BEST_LOCAL, Effort, Limits, LocalSettings, Price, ProviderId, RunOn, Settings, SettingsError,
};
pub use shown::plain;
pub use task::{Assistant, Brief, Ending, Event, Judgement, StartError, State, Task, block_on};
pub use tools::{Output, Tools};
pub use transport::{HttpCall, HttpReply, Transport, TransportError, Web};
