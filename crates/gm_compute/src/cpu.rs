use rayon::prelude::*;

use crate::{Backend, ComputeError, Job, cosine};

/// The processor. It is always there, and every other device falls back to it.
pub struct Cpu;

/// Below this much work the other cores are not worth waking.
const ALONE: u64 = 1 << 15;

impl Backend for Cpu {
    fn name(&self) -> &str {
        "processor"
    }

    fn run(&self, job: &Job) -> Result<Vec<i32>, ComputeError> {
        job.check()?;
        let columns = job.columns as usize;
        let mut sums = vec![0; job.samples()];
        if sums.is_empty() {
            return Ok(sums);
        }
        let fill = |(row, line): (usize, &mut [i32])| {
            for (column, sum) in line.iter_mut().enumerate() {
                *sum = at(job, column as u32, row as u32);
            }
        };
        if job.work() < ALONE {
            sums.chunks_mut(columns).enumerate().for_each(fill);
        } else if job.rows == 1 {
            sums.par_iter_mut()
                .enumerate()
                .for_each(|(column, sum)| *sum = at(job, column as u32, 0));
        } else {
            sums.par_chunks_mut(columns).enumerate().for_each(fill);
        }
        Ok(sums)
    }
}

/// The kernel. `gpu.wgsl` is the same function; change both together.
fn at(job: &Job, column: u32, row: u32) -> i32 {
    job.waves
        .iter()
        .map(|wave| {
            let angle = wave
                .phase
                .wrapping_add(wave.across.wrapping_mul(column))
                .wrapping_add(wave.down.wrapping_mul(row));
            (wave.amplitude * cosine(angle)) >> 15
        })
        .sum()
}
