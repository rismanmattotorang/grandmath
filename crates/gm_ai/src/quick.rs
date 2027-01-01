//! Short proofs to try before anyone is asked. What they settle costs nothing.

/// Settles easy statements by calculation.
pub(crate) const PROVE: &str = "first | decide | omega | (simp; done)";

/// Refutes easy statements, and general ones that fail at a small number.
pub(crate) fn refute() -> String {
    let small = ["0", "1", "2", "3"];
    let pairs = small
        .iter()
        .flat_map(|a| small.iter().map(move |b| format!("{a} {b}")));
    let cases: String = small
        .iter()
        .map(ToString::to_string)
        .chain(pairs)
        .map(|arguments| {
            format!(" | (intro every; have one := every {arguments}; revert one; decide)")
        })
        .collect();
    format!("{PROVE}{cases}")
}
