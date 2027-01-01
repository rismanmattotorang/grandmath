//! A table of cosines in whole numbers. It is computed with whole numbers too, because the
//! cosine of the standard library may differ in its last bit from one system to the next.

use std::sync::LazyLock;

/// One, in the table and in amplitudes.
pub const UNIT: i32 = 1 << 15;
const SIZE: usize = 4096;

/// `round(UNIT * cos(2 pi i / 4096))`.
pub static COSINE: LazyLock<[i32; SIZE]> =
    LazyLock::new(|| std::array::from_fn(|at| entry(at as i64)));

/// The cosine of `angle`, where `2^32` is a whole turn.
pub fn cosine(angle: u32) -> i32 {
    COSINE[(angle >> 20) as usize]
}

/// Taylor's series in units of `2^-30`, after folding the angle into the first eighth.
fn entry(at: i64) -> i32 {
    const QUARTER: i64 = SIZE as i64 / 4;
    /// `2 pi / 4096` in units of `2^-40`.
    const STEP: i128 = 1_686_629_713;
    let (quarter, rest) = (at / QUARTER, at % QUARTER);
    let sine = |rest: i64| series(i128::from(rest) * STEP, true);
    let cosine = |rest: i64| series(i128::from(rest) * STEP, false);
    let value = match quarter {
        0 => cosine(rest),
        1 => -sine(rest),
        2 => -cosine(rest),
        _ => sine(rest),
    };
    // From 2^-40 to 2^-15, to the nearest.
    i32::try_from((value + (1 << 24)) >> 25).unwrap_or(0)
}

fn series(angle: i128, sine: bool) -> i128 {
    let mut term = if sine { angle } else { 1 << 40 };
    let mut sum = term;
    let mut n = i128::from(!sine) ^ 1;
    for _ in 0..12 {
        term = -((((term * angle) >> 40) * angle) >> 40) / ((n + 1) * (n + 2));
        n += 2;
        sum += term;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(
        clippy::float_arithmetic,
        reason = "the floating cosine is the judge here"
    )]
    fn the_table_is_the_rounded_cosine() {
        for (at, found) in COSINE.iter().enumerate() {
            let exact = (at as f64 / 4096. * std::f64::consts::TAU).cos() * f64::from(UNIT);
            assert!(
                (f64::from(*found) - exact).abs() < 0.51,
                "{at}: {found} and {exact}"
            );
        }
    }
}
