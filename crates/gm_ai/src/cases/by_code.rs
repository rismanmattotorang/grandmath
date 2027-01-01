//! Proofs that code finds without a model (`GM-LOC-10`). Lean's own tactics settle many of
//! the goals that learners meet, in a second and for nothing. What they find still has to
//! pass the gate.

use gm_verify::text::Hole;
use gm_verify::{Report, Severity};

use super::finish::in_tactics;
use crate::desk::Checker;
use crate::library::{Declaration, scan};

/// How many lemmas and how many variables are tried. Each makes the file longer.
const LEMMAS: usize = 8;
const VARIABLES: usize = 4;
/// What the winning line says about itself.
const MARK: &str = "grandmath tactic ";

/// A proof for the hole, if one of the usual ways works.
pub(super) async fn proof(
    lean: &dyn Checker,
    source: &str,
    hole: &Hole,
    goal: &str,
    near: &[Declaration],
) -> Option<String> {
    let definitions: Vec<String> = scan("", source)
        .into_iter()
        .filter(|found| found.kind == "def")
        .map(|found| found.name)
        .collect();
    let names: Vec<&str> = near
        .iter()
        .take(LEMMAS)
        .map(|it| it.name.as_str())
        .collect();
    let groups = groups(&definitions, &variables(goal), &names);
    let works = async |ways: &[String]| -> Option<String> {
        let report = lean.compile(&attempt(source, hole, ways)).await.ok()?;
        winner(&report, ways)
    };
    // The plain ones first: they are the easiest to read.
    if let Some(found) = works(&groups.plain).await {
        return Some(placed(source, hole, &found));
    }
    let library = vec!["exact?".to_owned()];
    // Each in a process of its own, so that one that runs out of time takes no other along.
    let (induction, search, lemmas) = tokio::join!(
        works(&groups.induction),
        works(&library),
        works(&groups.lemmas)
    );
    // A single lemma teaches the most, and an induction more than a search.
    let found = search.or(induction).or(lemmas)?;
    Some(placed(source, hole, &found))
}

struct Groups {
    plain: Vec<String>,
    induction: Vec<String>,
    lemmas: Vec<String>,
}

fn groups(definitions: &[String], variables: &[String], lemmas: &[&str]) -> Groups {
    let defined = definitions.join(", ");
    let mut plain: Vec<String> = ["rfl", "assumption", "omega", "simp"]
        .map(Into::into)
        .into();
    if !definitions.is_empty() {
        plain.push(format!("simp [{defined}]"));
        plain.push(format!("simp only [{defined}] <;> omega"));
    }
    plain.push("decide".into());
    let mut induction = Vec::new();
    let arithmetic = ["Nat.mul_add", "Nat.add_mul"];
    let with = |more: &[&str]| {
        let all: Vec<&str> = definitions
            .iter()
            .map(String::as_str)
            .chain(more.iter().copied())
            .collect();
        if all.is_empty() {
            String::new()
        } else {
            format!(" [{}]", all.join(", "))
        }
    };
    for end in [
        format!("simp_all{}", with(&[])),
        format!("simp_all{} <;> omega", with(&arithmetic)),
        format!("grind{}", with(&[])),
    ] {
        induction.extend(
            variables
                .iter()
                .take(VARIABLES)
                .map(|variable| format!("induction {variable} <;> {end}")),
        );
    }
    let mut last = vec![
        format!("grind{}", with(&[])),
        format!("simp_all{}", with(&[])),
    ];
    for lemma in lemmas {
        last.push(format!("simp [{lemma}]"));
        last.push(format!("grind [{lemma}]"));
    }
    Groups {
        plain,
        induction,
        lemmas: last,
    }
}

/// The file with all ways in place of the `sorry`. The first that closes the goal says so.
fn attempt(source: &str, hole: &Hole, ways: &[String]) -> String {
    let lines: Vec<String> = ways
        .iter()
        .enumerate()
        .map(|(at, way)| format!("  | (({way}); done; trace \"{MARK}{at}\")"))
        .collect();
    let all = format!("first\n{}", lines.join("\n"));
    hole.fill(source, &placed(source, hole, &all))
}

fn placed(source: &str, hole: &Hole, tactic: &str) -> String {
    if in_tactics(source, hole) {
        tactic.to_owned()
    } else {
        format!("by {tactic}")
    }
}

fn winner(report: &Report, ways: &[String]) -> Option<String> {
    if !report.compiles() {
        return None;
    }
    let told = report
        .messages
        .iter()
        .filter(|message| message.severity == Severity::Information);
    let at: usize = told
        .clone()
        .find_map(|message| message.text.trim().strip_prefix(MARK)?.parse().ok())?;
    let way = ways.get(at)?;
    if way != "exact?" {
        return Some(way.clone());
    }
    // Lean says what it found, and that is the proof.
    told.clone().find_map(|message| {
        let (_, found) = message.text.split_once("Try this:")?;
        let found = found.trim();
        let found = found.strip_prefix("[apply]").unwrap_or(found).trim();
        found.starts_with("exact ").then(|| found.to_owned())
    })
}

/// The names in front of the goal whose type could be taken apart by induction.
fn variables(goal: &str) -> Vec<String> {
    let first = goal.split("⊢").next().unwrap_or_default();
    let mut found = Vec::new();
    for line in first.lines() {
        let Some((names, kind)) = line.split_once(" : ") else {
            continue;
        };
        // A hypothesis says something with signs, a type is made of names.
        let is_type = kind.starts_with(char::is_uppercase)
            && !kind.starts_with("Type")
            && !kind.starts_with("Prop")
            && kind
                .chars()
                .all(|sign| sign.is_alphanumeric() || " ._()".contains(sign));
        if is_type {
            found.extend(
                names
                    .split_whitespace()
                    .filter(|name| !name.contains('✝'))
                    .map(Into::into),
            );
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use gm_verify::text::holes;

    use super::*;

    #[test]
    fn variables_are_told_from_hypotheses() {
        let goal =
            "p : Prop\nxs ys : List Nat\nf : Nat → Nat\nn : Nat\nh : n = 2\nt : Tree\n⊢ n : Nat";
        assert_eq!(variables(goal), ["xs", "ys", "n", "t"]);
    }

    #[test]
    fn all_ways_stand_in_place_of_the_sorry() {
        let source = "theorem t : True := by\n  sorry\n";
        let file = attempt(
            source,
            &holes(source).remove(0),
            &["rfl".into(), "omega".into()],
        );
        assert!(
            file.contains("by\n  first\n    | ((rfl); done; trace \"grandmath tactic 0\")\n"),
            "{file}"
        );
        let source = "theorem t : True := sorry\n";
        assert_eq!(
            placed(source, &holes(source).remove(0), "trivial"),
            "by trivial"
        );
    }
}
