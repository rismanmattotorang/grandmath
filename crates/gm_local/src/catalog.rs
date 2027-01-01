//! The models GrandMath offers, and which of them suit this computer.
//!
//! The list is short on purpose and is part of the program. Each entry names one file at one
//! commit with its hash, so a download is the file that was tried, or it is refused.

use std::fmt;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::Machine;

/// The oldest llama.cpp that GrandMath was tried with. Older ones load newer models without a
/// warning and answer with nonsense.
pub const OLDEST_BUILD: u32 = 11_556;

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
    /// It needs an engine that is not installed, or a newer one.
    NeedsEngine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// What runs it. A card runs every model of the list faster than the processor.
    pub engine: Engine,
    pub on_card: bool,
    /// Tokens of one conversation.
    pub context: u64,
    /// Memory it takes with that.
    pub memory: u64,
    /// An estimate from the speed of the memory. Zero when that is not known, as on a card.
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
        let llama = machine
            .llama
            .as_ref()
            .is_some_and(|program| program.build >= OLDEST_BUILD);
        if llama
            && self.job != Job::Search
            && let Some(card) = &machine.card
            // Some of it belongs to the screen.
            && let Ok(plan) = self.plan(Engine::Llama, card.memory / 10 * 9, 0)
        {
            return Fit::Good(Plan {
                on_card: true,
                ..plan
            });
        }
        if self.engine == Engine::Llama && !llama {
            return Fit::NeedsEngine;
        }
        match self.plan(self.engine, machine.share(), machine.memory_speed) {
            Ok(plan) if machine.memory_speed > 0 && plan.tokens_a_second < USABLE => {
                Fit::Slow(plan)
            }
            Ok(plan) => Fit::Good(plan),
            Err(needs) => Fit::TooLarge {
                needs,
                has: machine.share(),
            },
        }
    }

    /// The longest conversation that fits, or the memory that even a short one needs.
    fn plan(&self, engine: Engine, memory: u64, speed: u64) -> Result<Plan, u64> {
        let memory_for = |context: u64| self.bytes + AROUND + context * self.position_bytes;
        let least = memory_for(LEAST_CONTEXT);
        if least > memory {
            return Err(least);
        }
        let mut context = LEAST_CONTEXT;
        while context < MOST_CONTEXT.min(self.holds) && memory_for(context * 2) <= memory {
            context *= 2;
        }
        Ok(Plan {
            engine,
            on_card: false,
            context,
            memory: memory_for(context),
            // Writing a token reads the whole model once. Measured: about six tenths of the
            // speed of the memory arrive (research/data/local-speed.json).
            tokens_a_second: speed / 10 * 6 / self.bytes.max(1),
        })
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
    let quick =
        |plan: &Plan| plan.on_card || machine.memory_speed == 0 || plan.tokens_a_second >= 4;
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
    use crate::{Card, Program};

    fn machine(memory_gb: u64, speed_gb: u64) -> Machine {
        Machine {
            processor: "test".into(),
            cores: 4,
            memory: memory_gb << 30,
            memory_speed: speed_gb * 1_000_000_000,
            llama: None,
            card: None,
        }
    }

    #[test]
    fn the_list_is_whole_and_each_file_is_pinned() {
        assert_eq!(models().len(), 11);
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
        machine.llama = Some(Program {
            path: "llama-server".into(),
            build: 12_000,
        });
        machine.card = Some(Card {
            name: "test".into(),
            memory: 8 << 30,
        });
        assert!(matches!(model.fit(&machine), Fit::Good(_)));
        machine.card = Some(Card {
            name: "test".into(),
            memory: 4 << 30,
        });
        // Too large for the card, but the processor has room.
        assert!(model.fit(&machine).plan().is_some_and(|plan| !plan.on_card));
    }

    #[test]
    fn a_card_runs_the_small_models_too_and_an_old_program_not_the_new_ones() {
        let mut machine = machine(16, 30);
        machine.llama = Some(Program {
            path: "llama-server".into(),
            build: 11_000,
        });
        machine.card = Some(Card {
            name: "test".into(),
            memory: 12 << 30,
        });
        let engine = |id: &str, machine: &Machine| {
            model(id)
                .unwrap()
                .fit(machine)
                .plan()
                .map(|plan| plan.engine)
        };
        assert_eq!(engine("qwen3-4b", &machine), Some(Engine::Smiley));
        assert_eq!(engine("qwen3-embedding", &machine), Some(Engine::Smiley));
        assert_eq!(engine("bonsai-27b", &machine), None);
        machine.llama = Some(Program {
            path: "llama-server".into(),
            build: 11_556,
        });
        assert_eq!(engine("qwen3-4b", &machine), Some(Engine::Llama));
        assert_eq!(engine("bonsai-27b", &machine), Some(Engine::Llama));
        assert_eq!(suited(&machine, Job::Assistant)[0].0.id, "bonsai-27b");
    }
}
