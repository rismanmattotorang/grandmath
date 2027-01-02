//! The graphics card gives the same bits as the processor (`GM-CMP-3`). Without any card or
//! software driver the test says so and passes, unless GRANDMATH_REQUIRE_GPU is set.
#![cfg(feature = "gpu")]
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use gm_compute::{Backend, Cpu, Gpu, Job, UNIT, Wave};

#[test]
fn every_device_gives_the_same_bits() {
    let gpu = match Gpu::new(true) {
        Ok(gpu) => gpu,
        Err(error) if std::env::var_os("GRANDMATH_REQUIRE_GPU").is_none() => {
            eprintln!("skipped: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    eprintln!("compared with {}", gpu.name());
    let mut state = 1_u32;
    let mut next = || {
        // Numbers by Marsaglia's xorshift.
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    for (waves, columns, rows) in [
        (1, 1, 1),
        (3, 65, 1),
        (200, 1000, 1),
        (50, 127, 33),
        (0, 5, 2),
    ] {
        let waves = (0..waves)
            .map(|_| Wave {
                amplitude: (next() % (2 * UNIT as u32 + 1)) as i32 - UNIT,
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
        assert_eq!(
            gpu.run(&job).unwrap(),
            Cpu.run(&job).unwrap(),
            "{columns} by {rows}"
        );
    }
}
