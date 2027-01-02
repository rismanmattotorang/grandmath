//! Proofs that were accepted here, to begin with when a goal like them comes again
//! (`GM-LOC-9`). Code writes this memory, and only what passed the gate gets into it, so that
//! no mistake of a model is ever remembered. It stays on this computer: a cloud provider never
//! sees any of it.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::settings::write_whole;

/// Older ones are forgotten.
const MOST: usize = 2_000;
/// The least that two goals share, in hundredths of their words, to be called alike.
const ALIKE: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Remembered {
    /// As Lean printed it.
    pub goal: String,
    pub proof: String,
}

/// A file with one accepted proof to a line.
#[derive(Clone, Debug)]
pub struct Memory {
    path: PathBuf,
}

impl Memory {
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Everything remembered, the oldest first. A line that cannot be read is left out.
    pub fn all(&self) -> Vec<Remembered> {
        let text = std::fs::read_to_string(&self.path).unwrap_or_default();
        text.lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    pub fn remember(&self, goal: &str, proof: &str) -> io::Result<()> {
        let mut all = self.all();
        all.retain(|known| known.goal != goal);
        all.push(Remembered {
            goal: goal.to_owned(),
            proof: proof.to_owned(),
        });
        let start = all.len().saturating_sub(MOST);
        let mut text = String::new();
        for known in &all[start..] {
            text += &serde_json::to_string(known)?;
            text.push('\n');
        }
        write_whole(&self.path, text.as_bytes())
    }

    /// Forgets everything.
    pub fn forget(&self) -> io::Result<()> {
        match std::fs::remove_file(&self.path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Goals like this one, the most alike first. The same goal comes before all others.
    pub fn like(&self, goal: &str, most: usize) -> Vec<Remembered> {
        let asked = words(goal);
        let mut found: Vec<(usize, Remembered)> = self
            .all()
            .into_iter()
            .filter_map(|known| {
                let other = words(&known.goal);
                let shared = asked.intersection(&other).count();
                let all = asked.union(&other).count().max(1);
                let alike = if known.goal == goal {
                    101
                } else {
                    shared * 100 / all
                };
                (alike >= ALIKE).then_some((alike, known))
            })
            .collect();
        // Newer ones first among equals.
        found.reverse();
        found.sort_by_key(|(alike, _)| std::cmp::Reverse(*alike));
        found.truncate(most);
        found.into_iter().map(|(_, known)| known).collect()
    }
}

/// Names and signs. Names of one letter are variables and say nothing.
fn words(goal: &str) -> BTreeSet<&str> {
    let pieces = goal.split(|sign: char| sign.is_whitespace() || "()[]{},:".contains(sign));
    pieces
        .filter(|word| {
            let mut letters = word.chars();
            letters.next().is_some_and(|first| !first.is_alphanumeric()) || letters.next().is_some()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_goal_like_an_old_one_brings_its_proof_back() {
        let folder = tempfile::tempdir().unwrap();
        let memory = Memory::at(folder.path().join("proofs.jsonl"));
        assert!(memory.like("⊢ total xs = 0", 3).is_empty());
        memory
            .remember("xs : List Nat\n⊢ total (xs ++ []) = total xs", "simp")
            .unwrap();
        memory
            .remember("n : Nat\n⊢ 2 ∣ n * (n + 1)", "omega")
            .unwrap();
        let found = memory.like("ys : List Nat\n⊢ total (ys ++ ys) = 2 * total ys", 3);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].proof, "simp");
        memory
            .remember("n : Nat\n⊢ 2 ∣ n * (n + 1)", "grind")
            .unwrap();
        assert_eq!(memory.all().len(), 2);
        assert_eq!(
            memory.like("n : Nat\n⊢ 2 ∣ n * (n + 1)", 1)[0].proof,
            "grind"
        );
        memory.forget().unwrap();
        memory.forget().unwrap();
        assert!(memory.all().is_empty());
    }
}
