//! Computes one sum and writes its whole numbers, for `research/pjrt_experiment.py`.
//!
//! usage: sum `<waves>` `<columns>` `<rows>`; the sums go to the standard output as 32-bit
//! little-endian numbers, and the seconds to the error output.

use std::io::Write as _;
use std::time::Instant;

use gm_compute::{Backend as _, Cpu, Job, UNIT, Wave};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let sizes: Result<Vec<u32>, _> = std::env::args().skip(1).map(|word| word.parse()).collect();
    let [waves, columns, rows] = sizes?[..] else {
        return Err("usage: sum <waves> <columns> <rows>".into());
    };
    // The same generator is in the script.
    let mut state = 1_u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        state
    };
    let waves = (0..waves)
        .map(|_| Wave {
            amplitude: i32::try_from(next() >> 15).unwrap_or(0) % (2 * UNIT + 1) - UNIT,
            phase: next(),
            across: next(),
            down: next(),
        })
        .collect();
    let job = Job {
        waves,
        columns,
        rows,
    };
    Cpu.run(&job)?;
    let started = Instant::now();
    let sums = Cpu.run(&job)?;
    eprintln!("{}", started.elapsed().as_secs_f64());
    let bytes: Vec<u8> = sums.iter().flat_map(|sum| sum.to_le_bytes()).collect();
    std::io::stdout().write_all(&bytes)?;
    Ok(())
}
