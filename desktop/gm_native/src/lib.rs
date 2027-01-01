//! The native renderer: paints a scene with GPUI (`SPECS.md`, section 6.1).
//!
//! [`Drawing::new`] does the work that does not depend on time, such as laying out
//! formulas. [`Drawing::frame`] then says where everything is at a tick, from `(scene,
//! tick)` alone (`GM-SCENE-2`), and [`paint`] puts that frame on the screen.

mod code;
mod composite;
mod formula;
mod frame;
mod geometry;
mod paint;

pub use code::Piece;
pub use frame::{Align, Drawing, Face, Frame, NotDrawn, Placed};
pub use geometry::{Affine, Outline, Segment, Vector};
pub use paint::{Fonts, Palette, inline_formula, on_screen, paint};
