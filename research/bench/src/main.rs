//! Frame-budget measurement behind the design: cost per node of evaluating tweened
//! tracks plus viewport culling, serial and with scoped threads. Painting is excluded.
use std::{hint::black_box, thread, time::Instant};

#[derive(Clone, Copy)]
struct Track { from: [f32; 4], to: [f32; 4], start: u32, dur: u32 }

fn rng(s: &mut u64) -> f32 {
    *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17;
    (*s >> 40) as f32 / (1u64 << 24) as f32
}

fn eval(tracks: &[Track], out: &mut [[f32; 4]], tick: u32) -> usize {
    let mut visible = 0;
    for (t, o) in tracks.iter().zip(out) {
        let k = tick.saturating_sub(t.start).min(t.dur) as f32 / t.dur as f32;
        let e = k * k * (3.0 - 2.0 * k);
        for i in 0..4 { o[i] = t.from[i] * (1.0 - e) + t.to[i] * e; }
        visible += (o[0] >= 0.0 && o[0] <= 0.5 && o[1] >= 0.0 && o[1] <= 0.5) as usize;
    }
    visible
}

fn median(mut f: impl FnMut()) -> f64 {
    let mut v: Vec<f64> = (0..31).map(|_| { let s = Instant::now(); f(); s.elapsed().as_secs_f64() * 1e6 }).collect();
    v.sort_by(f64::total_cmp);
    v[15]
}

fn main() {
    let workers = thread::available_parallelism().map_or(1, |n| n.get());
    println!("workers={workers}\nnodes,serial_us,parallel_us,serial_ns_per_node");
    let mut s = 0x9E3779B97F4A7C15u64;
    for n in [1_000usize, 4_000, 16_000, 64_000, 256_000, 1_024_000] {
        let tracks: Vec<Track> = (0..n).map(|_| Track {
            from: std::array::from_fn(|_| rng(&mut s)), to: std::array::from_fn(|_| rng(&mut s)),
            start: (rng(&mut s) * 500.0) as u32, dur: 1 + (rng(&mut s) * 1000.0) as u32 }).collect();
        let mut out = vec![[0f32; 4]; n];
        let a = median(|| { black_box(eval(black_box(&tracks), &mut out, 600)); });
        let size = n.div_ceil(workers);
        let b = median(|| thread::scope(|sc| {
            for (t, o) in tracks.chunks(size).zip(out.chunks_mut(size)) { sc.spawn(move || black_box(eval(t, o, 600))); }
        }));
        println!("{n},{a:.1},{b:.1},{:.2}", a * 1000.0 / n as f64);
    }
}
