//! What the assistant works with (`GM-AGT-7`, `GM-AGT-18`): [`Indexed`] lets it look things
//! up in a library of any size, and [`Templates`] turns its storyboards into scenes. The
//! command line and the app use the same two.

mod library;
mod templates;

pub use library::Indexed;
pub use templates::{Templates, Tracer};
