//! The use cases A1 to A14 (`SPECS.md`, section 8.6). Each gives the shared loop its
//! instructions, tools and answer, and judges the answer with ordinary code.
//!
//! Call them inside [`Task::run`](crate::Task::run), which applies the time limit and lets
//! the learner stop:
//!
//! ```ignore
//! task.run(async |task| cases::find(task, &desk, "commuting a sum").await).await
//! ```

mod ask;
mod by_code;
mod changes;
mod draw;
mod explain;
mod finish;
mod guess;
mod long_proof;
mod statement;
mod teach;

pub use ask::{Checked, Example, Question, Reply, Turn, ask};
pub use changes::{Change, ChangeKind, ChangeNote, describe_changes, differences};
pub use draw::{Drawing, draw};
pub use explain::{
    Claim, ClaimFacts, Explanation, Level, Link, OutsideCheck, Place, Sentence, Subject, explain,
    read_claim,
};
pub use finish::{Find, Finished, FoundLemma, find, finish, goals};
pub use guess::{Guess, test_guess};
pub use long_proof::{Blueprint, Lemma, LemmaState, Progress, work_on};
pub use statement::{
    Confirmation, Draft, Instance, Reading, RustFunction, draft_specification, draft_statement,
};
pub use teach::{
    Exercise, Feedback, Hint, HintLevel, Learned, LearningPath, PathError, Topic, TopicKind, Tutor,
    explain_back, plan_path,
};

use std::sync::Arc;

use crate::desk::{Checker, Desk};
use crate::{Ending, Judgement};

/// The Lean checker, or the reason why this use case cannot run here.
fn lean(desk: &Desk) -> Result<Arc<dyn Checker>, Ending> {
    desk.lean.clone().ok_or_else(|| {
        Ending::failed("This needs Lean in a sandbox, and this computer does not offer one that GrandMath can use.")
    })
}

/// The answer's own "I cannot do this", if it has one.
fn unable<T>(unable: &Option<String>) -> Option<Judgement<T>> {
    let why = unable
        .as_deref()
        .map(str::trim)
        .filter(|why| !why.is_empty())?;
    Some(Judgement::GiveUp(crate::plain(why)))
}
