//! Evaluation with integers. The reference is `spec/check_scene.py`; the Lean model is
//! `proofs/GrandMath/Timeline.lean`. Change all of them together.

use crate::model::{Ease, Key};

/// Maps progress in `0..=1000` to eased progress in `0..=1000`.
pub fn ease(kind: Ease, progress: i64) -> i64 {
    match kind {
        Ease::Hold => 0,
        Ease::Linear => progress,
        Ease::Smooth => (progress * progress * (3000 - 2 * progress)).div_euclid(1_000_000),
    }
}

/// The value of `keys` at `tick`. Keys must be in increasing order of time, which
/// validation guarantees. Without keys the value is 0.
pub fn sample(keys: &[Key], tick: i32) -> i32 {
    let next = keys.partition_point(|key| key.t <= tick);
    let Some(from) = next.checked_sub(1).and_then(|index| keys.get(index)) else {
        return keys.first().map_or(0, |key| key.v);
    };
    let Some(to) = keys.get(next) else {
        return from.v;
    };
    let (start, end, now) = (i64::from(from.t), i64::from(to.t), i64::from(tick));
    let eased = ease(from.ease, (1000 * (now - start)).div_euclid(end - start));
    let mixed = (i64::from(from.v) * (1000 - eased) + i64::from(to.v) * eased).div_euclid(1000);
    // The mix lies between the two key values (theorem `lerp_bounds`), so it always fits.
    i32::try_from(mixed).unwrap_or(to.v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(t: i32, v: i32, ease: Ease) -> Key {
        Key { t, v, ease }
    }

    #[test]
    fn holds_the_first_and_last_value_outside_the_keys() {
        let keys = [key(100, 7, Ease::Linear), key(200, -7, Ease::Linear)];
        assert_eq!(sample(&keys, 0), 7);
        assert_eq!(sample(&keys, 100), 7);
        assert_eq!(sample(&keys, 200), -7);
        assert_eq!(sample(&keys, i32::MAX), -7);
    }

    #[test]
    fn rounds_towards_negative_infinity() {
        let keys = [key(0, 0, Ease::Linear), key(1000, -1, Ease::Linear)];
        assert_eq!(sample(&keys, 1), -1);
    }

    #[test]
    fn hold_changes_only_at_the_next_key() {
        let keys = [key(0, 3, Ease::Hold), key(10, 9, Ease::Smooth)];
        assert_eq!(sample(&keys, 9), 3);
        assert_eq!(sample(&keys, 10), 9);
    }

    #[test]
    fn stays_between_the_keys_at_the_extremes_of_the_format() {
        for kind in [Ease::Hold, Ease::Linear, Ease::Smooth] {
            let keys = [
                key(0, i32::MIN, kind),
                key(i32::MAX, i32::MAX, Ease::Smooth),
            ];
            let mut last = i32::MIN;
            for tick in (0..i32::MAX).step_by(20_000_003) {
                let value = sample(&keys, tick);
                assert!(value >= last, "{kind:?} went backwards at {tick}");
                last = value;
            }
        }
    }

    #[test]
    fn without_keys_the_value_is_zero() {
        assert_eq!(sample(&[], 5), 0);
    }
}
