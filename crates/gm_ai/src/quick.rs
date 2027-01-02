//! Short proofs to try before anyone is asked. What they settle costs nothing.

/// Settles easy statements by calculation.
pub(crate) const PROVE: &str = "first | decide | omega | (simp; done)";

/// Refutes a statement about all numbers at one small case, or at one pair.
pub(crate) fn at_small_numbers() -> impl Iterator<Item = (String, String)> {
    const SMALL: [&str; 4] = ["0", "1", "2", "3"];
    let pairs = SMALL
        .iter()
        .flat_map(|a| SMALL.iter().map(move |b| format!("{a} {b}")));
    let all = SMALL.iter().map(ToString::to_string).chain(pairs);
    all.map(|case| {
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
