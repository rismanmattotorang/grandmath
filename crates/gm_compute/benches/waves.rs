//! Times of the processor and the graphics card: `cargo bench -p gm_compute --features gpu`.
#![allow(
    clippy::unwrap_used,
    clippy::float_arithmetic,
    reason = "a measurement"
)]

use std::time::Instant;

use gm_compute::{Backend, Cpu, Job, Wave};

fn main() {
    #[allow(unused_mut, reason = "without a graphics card the list stays short")]
    let mut backends: Vec<Box<dyn Backend>> = vec![Box::new(Cpu)];
    #[cfg(feature = "gpu")]
    match gm_compute::Gpu::new(true) {
        Ok(gpu) => backends.push(Box::new(gpu)),
        Err(error) => eprintln!("{error}"),
    }
    println!("device,waves,places,milliseconds");
    for (waves, columns, rows) in [
        (20, 400, 1),
        (100, 2000, 1),
        (100, 256, 256),
        (1000, 512, 512),
    ] {
        let wave = |at: u32| Wave {
            amplitude: 900,
            phase: at * 977,
            across: at * 65_537,
            down: at * 131,
        };
        let job = Job {
            waves: (0..waves).map(wave).collect(),
            columns,
            rows,
        };
        for backend in &backends {
            let best = (0..5)
                .map(|_| {
                    let start = Instant::now();
                    std::hint::black_box(backend.run(&job).unwrap());
                    start.elapsed()
                })
                .min()
                .unwrap();
            println!(
                "{},{waves},{},{:.3}",
                backend.name(),
                job.samples(),
                best.as_secs_f64() * 1000.
            );
        }
    }
}
