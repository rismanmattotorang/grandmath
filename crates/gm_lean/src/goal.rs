//! Reads the goals that Lean prints, such as `case succ\nn : ℕ\nh : 0 < n\n⊢ n ≠ 0`.

/// One goal: what is given and what has to be shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Goal {
    pub case: Option<String>,
    pub given: Vec<Hypothesis>,
    pub target: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hypothesis {
    /// One or more names, such as `m n`.
    pub names: String,
    pub statement: String,
    /// For `x : ℕ := 3`, the value.
    pub value: Option<String>,
}

impl Goal {
    pub fn parse(text: &str) -> Self {
        let mut goal = Self::default();
        // A longer entry goes on in the next lines, which are indented.
        let mut entries: Vec<String> = Vec::new();
        for line in text.trim_end().lines() {
            match entries.last_mut() {
                Some(last) if line.starts_with(char::is_whitespace) => {
                    last.push('\n');
                    last.push_str(line);
                }
                _ => entries.push(line.to_owned()),
            }
        }
        for entry in entries {
            if let Some(name) = entry.strip_prefix("case ") {
                goal.case = Some(name.to_owned());
            } else if let Some(target) = entry.strip_prefix('⊢') {
                goal.target = target.trim_start().to_owned();
            } else if let Some((names, rest)) = entry.split_once(" : ") {
                let (statement, value) = match rest.split_once(" := ") {
                    Some((statement, value)) => (statement, Some(value.to_owned())),
                    None => (rest, None),
                };
                goal.given.push(Hypothesis {
                    names: names.to_owned(),
                    statement: statement.to_owned(),
                    value,
                });
            } else if goal.target.is_empty() {
                // `conv` mode marks the term with a bar.
                goal.target = entry.trim_start_matches("| ").to_owned();
            }
        }
        goal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_goal_is_read_in_parts() {
        let goal = Goal::parse(
            "case succ\nm n : ℕ\nx : ℕ := 3\nh : ∀ k,\n    k < n\n⊢ m + n =\n    n + m\n",
        );
        assert_eq!(goal.case.as_deref(), Some("succ"));
        let names: Vec<&str> = goal.given.iter().map(|known| &*known.names).collect();
        assert_eq!(names, ["m n", "x", "h"]);
        assert_eq!(goal.given[1].value.as_deref(), Some("3"));
        assert_eq!(goal.given[2].statement, "∀ k,\n    k < n");
        assert_eq!(goal.target, "m + n =\n    n + m");
    }
}
