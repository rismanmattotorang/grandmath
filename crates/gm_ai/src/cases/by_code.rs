//! Proofs that code finds without a model (`GM-LOC-10`). Lean's own tactics settle many of
//! the goals that learners meet, in a second and for nothing. What they find still has to
//! pass the gate.

use std::time::Duration;

use gm_verify::text::Hole;
use gm_verify::{Report, Severity};

use tokio::time::timeout;

use super::finish::in_tactics;
use crate::desk::Checker;
use crate::library::{Declaration, scan};

/// How many lemmas and how many variables are tried. Each makes the file longer.
const LEMMAS: usize = 8;
const VARIABLES: usize = 4;
/// A way that takes longer is not worth waiting for: a model could have answered.
const PATIENCE: Duration = Duration::from_secs(30);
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
    let works = async |ways: &[String]| first(lean, source, hole, ways).await;
    // The plain ones first: they are the easiest to read.
    if let Some(found) = works(&groups.plain).await {
        return Some(placed(source, hole, &found));
    }
    let library = vec!["exact?".to_owned()];
    // Each in a process of its own, so that one that runs out of time takes no other along.
    let apart = witnesses(goal);
    let (induction, search, lemmas, witness) = tokio::join!(
        works(&groups.induction),
        works(&library),
        works(&groups.lemmas),
        works(&apart)
    );
    // A single lemma teaches the most, and an induction more than a search.
    let found = search.or(witness).or(induction).or(lemmas)?;
    Some(placed(source, hole, &found))
}

/// The first of these ways that closes the goal, found in one run of Lean.
pub(super) async fn first(
    lean: &dyn Checker,
    source: &str,
    hole: &Hole,
    ways: &[String],
) -> Option<String> {
    if ways.is_empty() {
        return None;
    }
    let file = attempt(source, hole, ways);
    let report = timeout(PATIENCE, lean.compile(&file)).await.ok()?.ok()?;
    winner(&report, ways)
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

/// Proofs that something exists, from things that are known to exist: take those apart, and
/// try what can be made of them. Statements about even numbers and multiples are like this.
fn witnesses(goal: &str) -> Vec<String> {
    let Some((known, wanted)) = goal.split_once("⊢") else {
        return Vec::new();
    };
    if !wanted.trim_start().starts_with("∃ ") {
        return Vec::new();
    }
    let mut apart = String::new();
    let mut names: Vec<String> = Vec::new();
    for line in known.lines() {
        if let Some((name, claim)) = line.split_once(" : ")
            && claim.starts_with("∃ ")
            && !name.contains(['✝', ' '])
            && names.len() < 2
        {
            let new = ["x", "y"][names.len()];
            apart += &format!("obtain ⟨{new}, {new}_is⟩ := {name}; ");
            names.push(new.to_owned());
        }
    }
    if names.is_empty() {
        names = variables(goal).into_iter().take(2).collect();
    }
    let made: Vec<String> = match names.as_slice() {
        [] => Vec::new(),
        [x] => [
            "{x}",
            "{x} + 1",
            "2 * {x}",
            "2 * {x} + 1",
            "{x} * {x}",
            "2 * {x} * {x}",
            "2 * {x} * {x} + 2 * {x}",
            "{x} - 1",
        ]
        .iter()
        .map(|form| form.replace("{x}", x))
        .collect(),
        [x, y, ..] => [
            "{x} + {y}",
            "{x} + {y} + 1",
            "{x} * {y}",
            "{x} - {y}",
            "{x}",
            "{y}",
            "2 * {x} * {y}",
            "2 * {x} * {y} + {x} + {y}",
        ]
        .iter()
        .map(|form| form.replace("{x}", x).replace("{y}", y))
        .collect(),
    };
    let end = |end: &'static str| {
        let apart = apart.clone();
        move |made: &String| format!("{apart}exact ⟨{made}, by {end}⟩")
    };
    let linear = made.iter().map(end("omega"));
    linear.chain(made.iter().map(end("grind"))).collect()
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
    fn what_exists_is_made_of_what_is_known_to_exist() {
        let goal = "a b : Nat\nha : ∃ k, a = 2 * k\nhb : ∃ k, b = 2 * k\n⊢ ∃ k, a + b = 2 * k";
        let ways = witnesses(goal);
        assert_eq!(
            ways[0],
            "obtain ⟨x, x_is⟩ := ha; obtain ⟨y, y_is⟩ := hb; exact ⟨x + y, by omega⟩"
        );
        assert!(witnesses("n : Nat\n⊢ ∃ m, n < m")[1].contains("⟨n + 1, by omega⟩"));
        assert!(witnesses("n : Nat\n⊢ n = n").is_empty());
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
