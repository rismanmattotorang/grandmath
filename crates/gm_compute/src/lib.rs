//! Heavy sums for pictures, on the processor or on the graphics card (`SPECS.md`, section
//! 10). There is one kernel: a sum of waves, sampled along a line or over a grid. It is the
//! sum that turns the zeros of the zeta function into the primes, and a wavy surface.
//!
//! Everything is a whole number, so every device gives the same bits and a picture never
//! depends on where it was computed (`GM-CMP-3`).

mod calibrate;
mod cosine;
mod cpu;
#[cfg(feature = "gpu")]
mod gpu;

pub use calibrate::{Calibration, Cost, Dispatcher};
pub use cosine::{COSINE, UNIT, cosine};
pub use cpu::Cpu;
#[cfg(feature = "gpu")]
pub use gpu::Gpu;

/// One wave. At column `c` and row `r` it adds
/// `amplitude * cos(phase + c * across + r * down)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wave {
    /// At most [`UNIT`] in size.
    pub amplitude: i32,
    /// Angles are shares of a turn: `2^32` is a whole turn, and more wraps around.
    pub phase: u32,
    pub across: u32,
    pub down: u32,
}

/// A sum of waves to sample at `columns * rows` places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub waves: Vec<Wave>,
    pub columns: u32,
    pub rows: u32,
}

/// More waves than this could leave the range of the result.
pub const MOST_WAVES: usize = 1 << 15;
pub const MOST_SAMPLES: u64 = 1 << 22;

impl Job {
    /// Refuses sums whose result would not fit.
    pub fn check(&self) -> Result<(), ComputeError> {
        let samples = u64::from(self.columns) * u64::from(self.rows);
        if self.waves.len() > MOST_WAVES || samples > MOST_SAMPLES {
            return Err(ComputeError::TooLarge);
        }
        if self
            .waves
            .iter()
            .any(|wave| wave.amplitude.unsigned_abs() > UNIT.unsigned_abs())
        {
            return Err(ComputeError::Amplitude);
        }
        Ok(())
    }

    pub fn samples(&self) -> usize {
        usize::try_from(u64::from(self.columns) * u64::from(self.rows)).unwrap_or(usize::MAX)
    }

    /// How many times a wave is looked up.
    pub fn work(&self) -> u64 {
        u64::from(self.columns) * u64::from(self.rows) * self.waves.len() as u64
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ComputeError {
    #[error("the sum has too many waves or places")]
    TooLarge,
    #[error("a wave is taller than the unit")]
    Amplitude,
    #[error("the graphics card failed: {0}")]
    Device(String),
}

/// Something that can compute a [`Job`].
pub trait Backend: Send + Sync {
    /// A name that stays the same between starts.
    fn name(&self) -> &str;
    /// One sum for each place, row by row.
    fn run(&self, job: &Job) -> Result<Vec<i32>, ComputeError>;
}
