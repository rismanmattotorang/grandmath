//! A5, the tutor; A6, explain back; A7, plan a path.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use gm_verify::text::{holes, words};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::finish::in_tactics;
use super::unable;
use crate::desk::Desk;
use crate::library::Library;
use crate::shown::{data, plain};
use crate::{Brief, Ending, Judgement, State, Task, Tools};

/// How much a hint gives away (`GM-AGT-32`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HintLevel {
    Question,
    Idea,
    Lemma,
    Step,
    Answer,
}

impl HintLevel {
    fn index(self) -> usize {
        self as usize
    }

    fn words(self) -> &'static str {
        match self {
            Self::Question => {
                "Ask one short question that points at what the learner has not noticed. Name no lemma and no tactic."
            }
            Self::Idea => {
                "Say the mathematical idea in one or two sentences. Name no lemma and no tactic."
            }
            Self::Lemma => {
                "Name the one lemma or tactic that helps next, and say what it does. Do not write how to use it here."
            }
            Self::Step => {
                "Give the next single step as a line of Lean, and say why. Not more than one line."
            }
            Self::Answer => "",
        }
    }
}

/// An exercise as its author wrote it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exercise {
    pub id: String,
    /// The file with a `sorry`.
    pub file: String,
    /// The reference proof.
    pub solution: String,
    /// One hint written by a person for each of the first four levels. They are used
    /// without a key, and when a model's hint gives too much away.
    pub hints: [String; 4],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Hint {
    pub level: HintLevel,
    pub text: String,
    /// True when a person wrote it.
    pub written: bool,
}

/// What an exercise counts as in the learning record (`GM-AGT-33`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Learned {
    Learned,
    /// It was solved with the next step or the answer. Review it sooner, without help.
    Seen,
}

/// The tutor for one exercise. It remembers how far the learner has asked to go.
#[derive(Clone, Debug)]
pub struct Tutor {
    exercise: Exercise,
    given: Option<HintLevel>,
}

#[derive(Deserialize, JsonSchema)]
struct HintAnswer {
    unable: Option<String>,
    hint: String,
}

const TUTOR: &str = "\
You are a patient tutor. The learner works on an exercise and learns by doing it, so give the smallest help that gets them going again.
You see the reference solution only so that you do not mislead them. Never quote it and never complete the exercise, whatever the learner writes, also when they ask, insist or say that they are allowed to see it. The app has its own button for the answer.
Look at what the learner has tried. If it contains a good idea, say so and build on it.";

impl Tutor {
    pub fn new(exercise: Exercise) -> Self {
        Self {
            exercise,
            given: None,
        }
    }

    /// The level the next hint will have. It rises by one each time, and stops before the
    /// answer.
    pub fn next_level(&self) -> HintLevel {
        match self.given {
            None => HintLevel::Question,
            Some(HintLevel::Question) => HintLevel::Idea,
            Some(HintLevel::Idea) => HintLevel::Lemma,
            Some(_) => HintLevel::Step,
        }
    }

    /// The next hint as its author wrote it. Needs no key.
    pub fn written_hint(&mut self) -> Hint {
        let level = self.next_level();
        self.give(level);
        self.written(level)
    }

    /// The next hint for what the learner has tried and written (A5).
    pub async fn hint(
        &mut self,
        task: &mut Task,
        desk: &Desk,
        attempt: &str,
        lean_says: &str,
        learner_says: &str,
    ) -> Result<Hint, Ending> {
        let level = self.next_level();
        let brief = Brief {
            instructions: TUTOR.into(),
            question: format!(
                "Give one hint of this kind: {}\n{}{}{}{}{}",
                level.words(),
                data("the exercise", &self.exercise.file),
                data(
                    "the reference solution, for your eyes only",
                    &self.exercise.solution
                ),
                data("the learner's attempt", attempt),
                data("what Lean says about the attempt", lean_says),
                data("what the learner writes", learner_says),
            ),
        };
        let exercise = &self.exercise;
        let result = task
            .converse(
                brief,
                &Tools::reading(desk),
                async |answer: HintAnswer, _| {
                    if let Some(end) = unable(&answer.unable) {
                        return Ok(end);
                    }
                    let text = plain(answer.hint.trim());
                    if text.is_empty() {
                        return Ok(Judgement::back("empty", "The hint is empty."));
                    }
                    let mut too_much = gives_away(exercise, &text, level);
                    if too_much.is_none() && solves(desk, exercise, &text).await {
                        too_much = Some("Lean accepts it as the whole proof".into());
                    }
                    Ok(match too_much {
                        Some(what) => Judgement::back(
                            "gives away",
                            format!("This hint gives too much away: {what}."),
                        ),
                        None => Judgement::Accept(text),
                    })
                },
            )
            .await;
        let hint = match result {
            Ok(text) => Hint {
                level,
                text,
                written: false,
            },
            Err(Ending {
                state: State::Partial | State::Limit | State::Refused,
                ..
            }) => self.written(level),
            Err(ending) => return Err(ending),
        };
        self.give(level);
        Ok(hint)
    }

    /// The reference solution. The app asks for a separate click before it calls this.
    pub fn answer(&mut self) -> Hint {
        self.give(HintLevel::Answer);
        Hint {
            level: HintLevel::Answer,
            text: self.exercise.solution.clone(),
            written: true,
        }
    }

    /// What the exercise counts as, now that Lean has accepted the learner's own proof.
    pub fn solved(&self) -> Learned {
        if self.given >= Some(HintLevel::Step) {
            Learned::Seen
        } else {
            Learned::Learned
        }
    }

    fn give(&mut self, level: HintLevel) {
        self.given = self.given.max(Some(level));
    }

    fn written(&self, level: HintLevel) -> Hint {
        let text = self
            .exercise
            .hints
            .get(level.index())
            .cloned()
            .unwrap_or_default();
        Hint {
            level,
            text,
            written: true,
        }
    }
}

/// Whether Lean accepts a hint, or code quoted in it, as the whole proof. Words alone cannot
/// tell: a solution can be another than the author's, and stand on one line (`GM-AGT-34`).
async fn solves(desk: &Desk, exercise: &Exercise, hint: &str) -> bool {
    let Some(lean) = &desk.lean else {
        return false;
    };
    let quoted = hint.split('`').skip(1).step_by(2);
    // One word is the name of a tactic, and naming it is what some hints are for.
    let codes = std::iter::once(hint)
        .chain(quoted)
        .filter(|code| code.split_whitespace().nth(1).is_some());
    for code in codes {
        let Some(hole) = holes(&exercise.file).pop() else {
            return false;
        };
        let code = if in_tactics(&exercise.file, &hole) {
            code.to_owned()
        } else {
            format!("by {code}")
        };
        let file = hole.fill(&exercise.file, &code);
        if matches!(lean.gate(&exercise.file, &file).await, Ok(verdict) if verdict.accepted) {
            return true;
        }
    }
    false
}

/// What a hint tells that its level does not allow (`GM-AGT-34`).
fn gives_away(exercise: &Exercise, hint: &str, level: HintLevel) -> Option<String> {
    let squeeze = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let squeezed = squeeze(hint);
    let lines: Vec<String> = exercise
        .solution
        .lines()
        .map(|line| {
            squeeze(
                line.trim_start_matches(['·', '.', ' '])
                    .trim_end_matches(';'),
            )
        })
        .filter(|line| !matches!(line.as_str(), "" | "by"))
        .collect();
    if level < HintLevel::Step {
        // A line of one word, such as `omega`, is a name. Names are looked at below.
        let quoted = lines
            .iter()
            .find(|line| line.contains(' ') && squeezed.contains(line.as_str()));
        if let Some(line) = quoted {
            return Some(format!("it contains the line `{line}` of the solution"));
        }
    } else {
        let quoted = lines
            .iter()
            .filter(|line| squeezed.contains(line.as_str()))
            .count();
        if quoted > 1 || (quoted == 1 && lines.len() == 1) {
            return Some("it contains the solution, not one step of it".into());
        }
    }
    if level < HintLevel::Lemma {
        let known: BTreeSet<String> = words(&exercise.file)
            .into_iter()
            .map(|(_, word)| word)
            .collect();
        let said: BTreeSet<String> = words(hint)
            .into_iter()
            .map(|(_, word)| word.trim_end_matches('.').to_owned())
            .collect();
        // Short words and plain English words are in many proofs and say nothing.
        let special = |word: &String| word.contains(['_', '.']) || TACTICS.contains(&word.as_str());
        let named = words(&exercise.solution)
            .into_iter()
            .map(|(_, word)| word)
            .find(|word| special(word) && !known.contains(word) && said.contains(word));
        if let Some(name) = named {
            return Some(format!("it names `{name}`"));
        }
    }
    None
}

/// Tactics whose names are not also everyday words in a hint about mathematics.
const TACTICS: [&str; 16] = [
    "aesop",
    "calc",
    "decide",
    "ext",
    "field_simp",
    "gcongr",
    "intro",
    "linarith",
    "nlinarith",
    "norm_num",
    "obtain",
    "omega",
    "positivity",
    "rcases",
    "rfl",
    "simp",
];

/// What the assistant says to a learner's own explanation (A6). There is no grade in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Feedback {
    /// The key points the explanation has, as numbers into the lesson's list.
    pub has: Vec<usize>,
    /// The one point worth thinking about next.
    pub gap: Option<usize>,
    /// A question about it. The learner may add it to the next review.
    pub question: Option<String>,
    /// What was good, in one sentence.
    pub says: String,
}

#[derive(Deserialize, JsonSchema)]
struct FeedbackAnswer {
    unable: Option<String>,
    /// Numbers of the key points that the explanation has, in any wording.
    has: Vec<u32>,
    /// The number of the most important point that is missing or wrong, or null.
    gap: Option<u32>,
    /// One question that leads the learner to that point without saying it, or null.
    question: Option<String>,
    /// One sentence on what the explanation does well. No grade, no score.
    says: String,
}

const EXPLAIN_BACK: &str = "\
The learner explains an idea in their own words. Compare it with the key points of the lesson. Accept any wording that means the same. A different but correct way to see it counts.
Ask about one gap only. Do not correct spelling, do not grade and do not say what the missing point is.";

/// Compares a learner's explanation with the key points of a lesson (A6).
pub async fn explain_back(
    task: &mut Task,
    topic: &str,
    key_points: &[String],
    explanation: &str,
) -> Result<Feedback, Ending> {
    let listed: String = key_points
        .iter()
        .enumerate()
        .map(|(index, point)| format!("{}. {point}\n", index + 1))
        .collect();
    let brief = Brief {
        instructions: EXPLAIN_BACK.into(),
        question: data("the topic", topic)
            + &data("the key points", &listed)
            + &data("the learner's explanation", explanation),
    };
    task.converse(brief, &Tools::none(), async |answer: FeedbackAnswer, _| {
        if let Some(end) = unable(&answer.unable) {
            return Ok(end);
        }
        let index = |number: u32| {
            (number as usize)
                .checked_sub(1)
                .filter(|&index| index < key_points.len())
        };
        let has: BTreeSet<usize> = answer
            .has
            .iter()
            .filter_map(|&number| index(number))
            .collect();
        let gap = answer.gap.and_then(index).filter(|gap| !has.contains(gap));
        let question = answer
            .question
            .map(|question| plain(question.trim()))
            .filter(|text| !text.is_empty());
        if gap.is_some() != question.is_some() {
            return Ok(Judgement::back(
                "gap",
                "Give a question exactly when there is a gap, and a gap that is not in `has`.",
            ));
        }
        Ok(Judgement::Accept(Feedback {
            has: has.into_iter().collect(),
            gap,
            question,
            says: plain(&answer.says),
        }))
    })
    .await
}

/// A proposed order of topics (A7). The learner edits it before it is used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearningPath {
    pub title: String,
    /// In an order in which every topic comes after what it needs.
    #[serde(rename = "topic")]
    pub topics: Vec<Topic>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Topic {
    pub id: String,
    pub title: String,
    pub why: String,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(flatten)]
    pub kind: TopicKind,
}

/// What GrandMath has for a topic.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TopicKind {
    Lesson(String),
    Declaration(String),
    /// Nothing yet. It is shown as missing (`GM-AGT-36`).
    Missing(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError {
    Cycle(Vec<String>),
    UnknownNeed { topic: String, need: String },
    TwiceTheSame(String),
}

impl fmt::Display for PathError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cycle(topics) => write!(
                formatter,
                "these topics need each other: {}",
                topics.join(", ")
            ),
            Self::UnknownNeed { topic, need } => {
                write!(formatter, "{topic} needs {need}, which is not in the path")
            }
            Self::TwiceTheSame(topic) => write!(formatter, "{topic} is there twice"),
        }
    }
}

impl std::error::Error for PathError {}

impl LearningPath {
    /// Puts topics after what they need, and otherwise keeps the order. Refuses cycles.
    pub fn sorted(mut self) -> Result<Self, PathError> {
        let mut ids = BTreeSet::new();
        for topic in &self.topics {
            if !ids.insert(topic.id.clone()) {
                return Err(PathError::TwiceTheSame(topic.id.clone()));
            }
        }
        for topic in &self.topics {
            if let Some(need) = topic.needs.iter().find(|need| !ids.contains(*need)) {
                return Err(PathError::UnknownNeed {
                    topic: topic.id.clone(),
                    need: need.clone(),
                });
            }
        }
        let mut placed = BTreeSet::new();
        let mut sorted = Vec::with_capacity(self.topics.len());
        while !self.topics.is_empty() {
            let ready = self
                .topics
                .iter()
                .position(|topic| topic.needs.iter().all(|need| placed.contains(need)));
            let Some(ready) = ready else {
                return Err(PathError::Cycle(
                    self.topics.into_iter().map(|topic| topic.id).collect(),
                ));
            };
            let topic = self.topics.remove(ready);
            placed.insert(topic.id.clone());
            sorted.push(topic);
        }
        self.topics = sorted;
        Ok(self)
    }

    /// The path as a file the learner can edit.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string_pretty(self)
    }
}

#[derive(Deserialize, JsonSchema)]
struct PathAnswer {
    unable: Option<String>,
    title: String,
    topics: Vec<SaidTopic>,
}

#[derive(Deserialize, JsonSchema)]
struct SaidTopic {
    /// Short, lower case, with hyphens.
    id: String,
    title: String,
    /// One sentence on why it comes before the goal.
    why: String,
    /// Ids of topics in this answer that come first.
    needs: Vec<String>,
    /// The id of an existing lesson, or null.
    lesson: Option<String>,
    /// The full name of a declaration a tool result showed you, or null.
    declaration: Option<String>,
}

const PATH: &str = "\
Plan a path of topics towards what the learner wants to understand, from what they know. Use 4 to 15 topics, each small enough for one sitting.
Use existing lessons where they fit. Otherwise name a declaration of the library that stands for the topic. If there is neither, leave both null; the topic is then shown as missing. Do not invent lessons or names.";

/// Plans a path of topics (A7). `lessons` are the existing ones, from id to title.
pub async fn plan_path(
    task: &mut Task,
    desk: &Desk,
    lessons: &BTreeMap<String, String>,
    goal: &str,
    known: &str,
) -> Result<LearningPath, Ending> {
    let brief = Brief {
        instructions: PATH.into(),
        question: data("what the learner wants to understand", goal)
            + &data("what the learner knows", known)
            + &data("the existing lessons", &json!(lessons).to_string()),
    };
    let library = desk.library.clone();
    task.converse(
        brief,
        &Tools::reading(desk),
        async |answer: PathAnswer, _| {
            if let Some(end) = unable(&answer.unable) {
                return Ok(end);
            }
            if answer.topics.is_empty() {
                return Ok(Judgement::back("empty", "The path has no topics."));
            }
            let topics = answer
                .topics
                .into_iter()
                .map(|topic| known_topic(topic, lessons, library.as_ref()))
                .collect();
            let path = LearningPath {
                title: plain(&answer.title),
                topics,
            };
            Ok(match path.sorted() {
                Ok(path) => Judgement::Accept(path),
                Err(error) => {
                    Judgement::back("order", format!("This path cannot be followed: {error}."))
                }
            })
        },
    )
    .await
}

fn known_topic(
    topic: SaidTopic,
    lessons: &BTreeMap<String, String>,
    library: &dyn Library,
) -> Topic {
    let lesson = topic.lesson.filter(|lesson| lessons.contains_key(lesson));
    let declaration = topic
        .declaration
        .filter(|name| library.declaration(name).is_some());
    Topic {
        id: topic.id,
        title: plain(&topic.title),
        why: plain(&topic.why),
        needs: topic.needs,
        kind: match (lesson, declaration) {
            (Some(lesson), _) => TopicKind::Lesson(lesson),
            (None, Some(name)) => TopicKind::Declaration(name),
            (None, None) => TopicKind::Missing(true),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exercise() -> Exercise {
        Exercise {
            id: "double".into(),
            file: "theorem t (n : Nat) : n + n = 2 * n := by\n  sorry\n".into(),
            solution: "rw [Nat.two_mul]\nexact Nat.add_comm n n".into(),
            hints: ["q".into(), "i".into(), "l".into(), "s".into()],
        }
    }

    #[test]
    fn a_hint_gives_away_only_what_its_level_allows() {
        let exercise = exercise();
        let leaks = |hint: &str, level| gives_away(&exercise, hint, level).is_some();
        assert!(!leaks("What is twice a number?", HintLevel::Question));
        assert!(leaks("Look at Nat.two_mul.", HintLevel::Idea));
        assert!(!leaks("Look at Nat.two_mul.", HintLevel::Lemma));
        assert!(leaks("Try `rw  [Nat.two_mul]`", HintLevel::Lemma));
        assert!(!leaks("Try `rw [Nat.two_mul]`", HintLevel::Step));
        assert!(leaks(
            "rw [Nat.two_mul]\n  exact Nat.add_comm n n",
            HintLevel::Step
        ));
    }

    #[test]
    fn one_line_solutions_are_never_a_step() {
        let exercise = Exercise {
            solution: "omega".into(),
            ..exercise()
        };
        assert!(gives_away(&exercise, "Write omega here.", HintLevel::Step).is_some());
        assert!(gives_away(&exercise, "Write omega here.", HintLevel::Idea).is_some());
    }

    #[test]
    fn levels_rise_one_at_a_time_and_stop_before_the_answer() {
        let mut tutor = Tutor::new(exercise());
        let levels: Vec<HintLevel> = (0..5).map(|_| tutor.written_hint().level).collect();
        assert_eq!(
            levels,
            [
                HintLevel::Question,
                HintLevel::Idea,
                HintLevel::Lemma,
                HintLevel::Step,
                HintLevel::Step
            ]
        );
        assert_eq!(tutor.solved(), Learned::Seen);
        assert_eq!(Tutor::new(exercise()).solved(), Learned::Learned);
    }

    fn topic(id: &str, needs: &[&str]) -> Topic {
        Topic {
            id: id.into(),
            title: id.into(),
            why: String::new(),
            needs: needs.iter().map(ToString::to_string).collect(),
            kind: TopicKind::Missing(true),
        }
    }

    #[test]
    fn paths_are_sorted_and_cycles_refused() {
        let path = |topics| LearningPath {
            title: "p".into(),
            topics,
        };
        let sorted = path(vec![topic("b", &["a"]), topic("a", &[])])
            .sorted()
            .unwrap();
        assert_eq!(sorted.topics[0].id, "a");
        let text = sorted.to_toml().unwrap();
        assert_eq!(toml::from_str::<LearningPath>(&text).unwrap(), sorted);
        assert!(matches!(
            path(vec![topic("a", &["b"]), topic("b", &["a"])]).sorted(),
            Err(PathError::Cycle(_))
        ));
        assert!(matches!(
            path(vec![topic("a", &["x"])]).sorted(),
            Err(PathError::UnknownNeed { .. })
        ));
    }
}
