//! Cost of evaluating one track, for `GM-PERF-2`: at most 20 ns.
#![allow(clippy::float_arithmetic, reason = "times are reported, not evaluated")]

use std::hint::black_box;
use std::time::Instant;

use gm_scene::{Ease, Key, sample};

fn main() {
    println!("tracks,keys,median_ns_per_track");
    for keys_per_track in [2, 8, 64] {
        let count = 50_000;
        let tracks: Vec<Vec<Key>> = (0..count)
            .map(|track| {
                (0..keys_per_track)
                    .map(|index| Key {
                        t: index * 97 + track % 89,
                        v: (track * 7919 + index * 104_729) % 1_000_000,
                        ease: Ease::Smooth,
                    })
                    .collect()
            })
            .collect();
        let mut times: Vec<f64> = (0..51)
            .map(|round| {
                let tick = black_box(round * keys_per_track * 2);
                let start = Instant::now();
                let sum: i64 = tracks
                    .iter()
                    .map(|keys| i64::from(sample(keys, tick)))
                    .sum();
                black_box(sum);
                start.elapsed().as_secs_f64() * 1e9 / f64::from(count)
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!("{count},{keys_per_track},{:.2}", times[25]);
    }
}
