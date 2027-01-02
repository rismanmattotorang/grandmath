//! Logarithms, powers and turns in whole numbers, so that a picture has the same bytes on
//! every computer (`GM-AUT-2`). Fractions are in units of `2^-30`, called `Fixed` here.

use gm_compute::{UNIT, cosine};

pub type Fixed = i64;
pub const ONE: Fixed = 1 << 30;
/// The natural logarithm of 2, of 10 and of `2 pi`.
const LN_2: Fixed = 744_261_118;
pub const LN_10: Fixed = 2_472_381_918;
pub const LN_TWO_PI: Fixed = 1_973_405_474;
/// `2 pi`.
pub const TWO_PI: Fixed = 6_746_518_852;

pub fn times(a: Fixed, b: Fixed) -> Fixed {
    narrow((i128::from(a) * i128::from(b)) >> 30)
}

/// `a / b`, and 0 if `b` is 0.
pub fn over(a: i64, b: i64) -> Fixed {
    (i128::from(a) * i128::from(ONE))
        .checked_div(i128::from(b))
        .map_or(0, narrow)
}

/// Brings a fraction to thousandths of a unit, such as a length on the canvas.
pub fn milli(value: Fixed, unit: i32) -> i32 {
    to_i32((i128::from(value) * i128::from(unit) + i128::from(ONE / 2)) >> 30)
}

/// The natural logarithm of a positive fraction. 0 for the others.
pub fn ln(value: Fixed) -> Fixed {
    if value <= 0 {
        return 0;
    }
    let shift = i64::from(value.ilog2()) - 30;
    let mantissa = if shift >= 0 {
        value >> shift
    } else {
        value << -shift
    };
    let y = over(mantissa - ONE, mantissa + ONE);
    let square = times(y, y);
    let (mut power, mut sum) = (y, 0);
    for n in 0..16 {
        sum += power / (2 * n + 1);
        power = times(power, square);
    }
    shift * LN_2 + 2 * sum
}

/// `e` to the power `value`. Too large results stop at the largest number.
pub fn exp(value: Fixed) -> Fixed {
    let whole = value.div_euclid(LN_2);
    let rest = value.rem_euclid(LN_2);
    let (mut term, mut sum) = (ONE, ONE);
    for n in 1..16 {
        term = times(term, rest) / n;
        sum += term;
    }
    match whole {
        33.. => i64::MAX,
        0..=32 => sum << whole,
        -62..=-1 => sum >> -whole,
        _ => 0,
    }
}

/// An angle as a share of a turn, where `2^32` is the whole turn.
pub fn turn(part: i64, whole: i64) -> u32 {
    let share = (i128::from(part) << 32)
        .checked_div(i128::from(whole))
        .unwrap_or(0);
    (share & 0xffff_ffff) as u32
}

/// An angle in radians as a share of a turn.
pub fn radians(angle: Fixed) -> u32 {
    turn(angle, TWO_PI)
}

pub const QUARTER: u32 = 1 << 30;

/// The cosine and the sine of a share of a turn.
pub fn wheel(angle: u32) -> [Fixed; 2] {
    let scale = ONE / i64::from(UNIT);
    // Between two entries of the table, along the line.
    let value = |angle: u32| {
        let (before, after) = (
            i64::from(cosine(angle)),
            i64::from(cosine(angle.wrapping_add(1 << 20))),
        );
        before * scale + (((after - before) * i64::from(angle & 0xf_ffff) * scale) >> 20)
    };
    [value(angle), value(angle.wrapping_sub(QUARTER))]
}

/// A point on a circle, counted against the clock from the right, with `y` down.
pub fn around(centre: [i32; 2], radius: i32, angle: u32) -> [i32; 2] {
    let [cos, sin] = wheel(angle);
    [
        centre[0] + milli(cos, radius),
        centre[1] - milli(sin, radius),
    ]
}

pub fn to_i32(value: i128) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

fn narrow(value: i128) -> i64 {
    i64::try_from(value).unwrap_or(if value < 0 { i64::MIN } else { i64::MAX })
}

/// A number with `digits` digits after the point, from units of `10^-digits`.
pub fn decimal(value: i64, digits: u32) -> String {
    let unit = 10_i64.pow(digits);
    let sign = if value < 0 { "−" } else { "" };
    let (whole, rest) = (value.abs() / unit, value.abs() % unit);
    if digits == 0 {
        return format!("{sign}{whole}");
    }
    format!("{sign}{whole}.{rest:0width$}", width = digits as usize)
}

/// A fraction with `digits` digits after the point.
pub fn written(value: Fixed, digits: u32) -> String {
    let unit = i128::from(10_i64.pow(digits));
    decimal(
        narrow((i128::from(value) * unit + i128::from(ONE / 2)) >> 30),
        digits,
    )
}

pub fn gcd(a: i32, b: i32) -> i32 {
    if b == 0 {
        a.abs()
    } else {
        gcd(b, a.rem_euclid(b))
    }
}

/// The primes up to `limit`.
pub fn primes(limit: usize) -> Vec<usize> {
    let mut composite = vec![false; limit + 1];
    let mut found = Vec::new();
    for n in 2..=limit {
        if !composite[n] {
            found.push(n);
            for multiple in (n * n..=limit).step_by(n) {
                composite[multiple] = true;
            }
        }
    }
    found
}

#[cfg(test)]
#[allow(
    clippy::float_arithmetic,
    reason = "floating numbers are the judge here"
)]
mod tests {
    use super::*;

    fn float(value: Fixed) -> f64 {
        value as f64 / ONE as f64
    }

    #[test]
    fn agrees_with_floating_numbers() {
        for x in [0.001, 0.5, 1., 2., 3.7, 1000., 1e6] {
            let fixed = (x * ONE as f64) as i64;
            assert!((float(ln(fixed)) - f64::ln(x)).abs() < 1e-5, "ln {x}");
        }
        for x in [-8., -0.3, 0., 0.5, 1., 5.] {
            let found = float(exp((x * ONE as f64) as i64));
            assert!(
                (found - f64::exp(x)).abs() < 1e-6 * f64::exp(x).max(1.),
                "exp {x}"
            );
        }
        for (constant, value) in [
            (LN_2, 2_f64.ln()),
            (LN_10, 10_f64.ln()),
            (LN_TWO_PI, std::f64::consts::TAU.ln()),
            (TWO_PI, std::f64::consts::TAU),
        ] {
            assert!((float(constant) - value).abs() < 2e-9);
        }
        for degrees in [0., 33.3, 90., 200., 359.] {
            let [cos, sin] = wheel((degrees / 360. * 4_294_967_296.) as u32);
            let angle = f64::to_radians(degrees);
            assert!(
                (float(cos) - angle.cos()).abs() < 1e-4 && (float(sin) - angle.sin()).abs() < 1e-4
            );
        }
    }

    #[test]
    fn writes_numbers() {
        assert_eq!(decimal(-1234, 2), "−12.34");
        assert_eq!(decimal(5, 3), "0.005");
        assert_eq!(written(ONE / 3, 3), "0.333");
        assert_eq!(primes(20), [2, 3, 5, 7, 11, 13, 17, 19]);
    }
}
