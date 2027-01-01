//! The models GrandMath offers, and which of them suit this computer.
//!
//! The list is short on purpose and is part of the program. Each entry names one file at one
//! commit with its hash, so a download is the file that was tried, or it is refused.

use std::fmt;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::Machine;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Job {
    /// Every use case of the assistant.
    Assistant,
    /// Lean proofs only.
    Prover,
    /// Vectors for the search by meaning.
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    /// Smiley Core, which is part of GrandMath and needs only a processor.
    Smiley,
    /// llama.cpp, a program that the learner installs, for graphics cards and newer models.
    Llama,
}

/// A model of the list.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub about: String,
    pub job: Job,
    /// Orders the models of one job. From our own runs where there are any.
    pub quality: u32,
    pub engine: Engine,
    /// Whether it can think before it answers.
    pub thinks: bool,
    pub repository: String,
    pub revision: String,
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
    pub licence: String,
    /// Memory for each token of a conversation.
    pub position_bytes: u64,
    /// Tokens of the longest conversation it was made for.
    pub holds: u64,
    /// What its makers report. Not measured by GrandMath.
    pub maths: String,
    pub source: String,
}

static MODELS: LazyLock<Vec<Model>> =
    LazyLock::new(|| serde_json::from_str(include_str!("models.json")).unwrap_or_default());

pub fn models() -> &'static [Model] {
    &MODELS
}

pub fn model(id: &str) -> Option<&'static Model> {
    models().iter().find(|model| model.id == id)
}

/// Memory for the program and its tables besides the model and the conversation.
const AROUND: u64 = 500 << 20;
/// A conversation shorter than this leaves no room for the library.
const LEAST_CONTEXT: u64 = 8_192;
const MOST_CONTEXT: u64 = 32_768;
/// Below this many tokens a second, reading along is no longer possible.
const USABLE: u64 = 3;

/// Whether a model suits a computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fit {
    Good(Plan),
    /// It runs, and an answer takes minutes.
    Slow(Plan),
    /// It does not fit into memory.
    TooLarge {
        needs: u64,
        has: u64,
    },
    /// It needs an engine that is not installed.
    NeedsEngine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// Tokens of one conversation.
    pub context: u64,
    /// Memory it takes with that.
    pub memory: u64,
    /// An estimate from the speed of the memory. Zero when that is not known.
    pub tokens_a_second: u64,
}

impl Fit {
    pub fn plan(&self) -> Option<Plan> {
        match self {
            Self::Good(plan) | Self::Slow(plan) => Some(*plan),
            Self::TooLarge { .. } | Self::NeedsEngine => None,
        }
    }
}

impl Model {
    pub fn fit(&self, machine: &Machine) -> Fit {
        // Where it runs decides which memory counts.
        let card = machine.card.as_ref();
        let (memory, speed) = match (self.engine, card) {
            (Engine::Smiley, _) => (machine.share(), machine.memory_speed),
            (Engine::Llama, None) if !machine.llama => return Fit::NeedsEngine,
            (Engine::Llama, None) => (machine.share(), machine.memory_speed),
            (Engine::Llama, Some(card)) => (card.memory / 10 * 9, 0),
        };
        let memory_for = |context: u64| self.bytes + AROUND + context * self.position_bytes;
        let least = memory_for(LEAST_CONTEXT);
        if least > memory {
            return Fit::TooLarge {
                needs: least,
                has: memory,
            };
        }
        let mut context = LEAST_CONTEXT;
        while context < MOST_CONTEXT.min(self.holds) && memory_for(context * 2) <= memory {
            context *= 2;
        }
        // Writing a token reads the whole model once. Measured: about six tenths of the
        // speed of the memory arrive (research/data/local-speed.json).
        let tokens_a_second = speed / 10 * 6 / self.bytes.max(1);
        let plan = Plan {
            context,
            memory: memory_for(context),
            tokens_a_second,
        };
        if speed > 0 && tokens_a_second < USABLE {
            Fit::Slow(plan)
        } else {
            Fit::Good(plan)
        }
    }
}

/// The models that suit this computer, the best first.
pub fn suited(machine: &Machine, job: Job) -> Vec<(&'static Model, Plan)> {
    let mut found: Vec<(&Model, Plan)> = models()
        .iter()
        .filter(|model| model.job == job)
        .filter_map(|model| match model.fit(machine) {
            Fit::Good(plan) => Some((model, plan)),
            _ => None,
        })
        .collect();
    found.sort_by_key(|(model, _)| std::cmp::Reverse(model.quality));
    found
}

/// What a new learner is offered. Always a model for the processor, so that nothing has to
/// be installed; the smallest one where nothing suits.
pub fn default_model(machine: &Machine) -> &'static Model {
    let quick = |plan: &Plan| machine.memory_speed == 0 || plan.tokens_a_second >= 4;
    suited(machine, Job::Assistant)
        .into_iter()
        .find(|(model, plan)| model.engine == Engine::Smiley && quick(plan))
        .map(|(model, _)| model)
        .or_else(|| {
            models()
                .iter()
                .filter(|model| model.job == Job::Assistant && model.engine == Engine::Smiley)
                .min_by_key(|model| model.bytes)
        })
        .unwrap_or(&MODELS[0])
}

/// Bytes as people write them.
pub struct Size(pub u64);

impl fmt::Display for Size {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tenths = self.0 / 100_000_000;
        if tenths >= 10 {
            write!(formatter, "{}.{} GB", tenths / 10, tenths % 10)
        } else {
            write!(formatter, "{} MB", self.0 / 1_000_000)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Card;

    fn machine(memory_gb: u64, speed_gb: u64) -> Machine {
        Machine {
            processor: "test".into(),
            cores: 4,
            memory: memory_gb << 30,
            memory_speed: speed_gb * 1_000_000_000,
            llama: false,
            card: None,
        }
    }

    #[test]
    fn the_list_is_whole_and_each_file_is_pinned() {
        assert_eq!(models().len(), 10);
        for model in models() {
            assert_eq!(model.sha256.len(), 64, "{}", model.id);
            assert_eq!(model.revision.len(), 40, "{}", model.id);
            assert!(["Apache-2.0", "MIT"].contains(&model.licence.as_str()));
            assert!(model.source.starts_with("https://huggingface.co/"));
        }
    }

    #[test]
    fn only_models_that_fit_are_suggested() {
        for (memory, speed, expected) in [
            (4, 20, "qwen3-1.7b"),
            (6, 20, "qwen3-1.7b"),
            (8, 20, "qwen3-4b"),
            (16, 30, "qwen3-4b"),
            (32, 80, "qwen3-8b"),
        ] {
            let machine = machine(memory, speed);
            assert_eq!(default_model(&machine).id, expected, "{memory} GB");
            for (model, plan) in suited(&machine, Job::Assistant) {
                assert!(plan.memory <= machine.share(), "{}", model.id);
                assert!(model.engine == Engine::Smiley, "{}", model.id);
            }
        }
    }

    #[test]
    fn a_card_decides_for_the_models_that_run_on_it() {
        let mut machine = machine(16, 30);
        let model = model("qwen3.5-9b").unwrap();
        assert_eq!(model.fit(&machine), Fit::NeedsEngine);
        machine.llama = true;
        machine.card = Some(Card {
            name: "test".into(),
            memory: 8 << 30,
        });
        assert!(matches!(model.fit(&machine), Fit::Good(_)));
        machine.card = Some(Card {
            name: "test".into(),
            memory: 4 << 30,
        });
        assert!(matches!(model.fit(&machine), Fit::TooLarge { .. }));
    }
}
