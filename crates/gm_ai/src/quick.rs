//! Short proofs to try before anyone is asked. What they settle costs nothing.

/// Settles easy statements by calculation.
pub(crate) const PROVE: &str = "first | decide | omega | (simp; done)";

/// Refutes a statement about all numbers at one small case, at one pair or at three numbers.
pub(crate) fn at_small_numbers() -> impl Iterator<Item = (String, String)> {
    const SMALL: [&str; 4] = ["0", "1", "2", "3"];
    let pairs = SMALL
        .iter()
        .flat_map(|a| SMALL.iter().map(move |b| format!("{a} {b}")));
    // Three numbers go to 2 only, because there are so many of them.
    let threes = (0..27).map(|case| format!("{} {} {}", case / 9, case / 3 % 3, case % 3));
    let all = SMALL.iter().map(ToString::to_string).chain(pairs);
    all.chain(threes).map(|case| {
        let proof = format!("intro every; have one := every {case}; revert one; decide");
        (case, proof)
    })
}

/// Refutes easy statements, and general ones that fail at a small number.
pub(crate) fn refute() -> String {
    at_small_numbers().fold(PROVE.to_owned(), |all, (_, proof)| {
        format!("{all} | ({proof})")
    })
}
