//! The cloud models GrandMath offers: for each provider only those that lead in mathematics.
//!
//! Prices, names and results were read on 1 January 2027 from the pages in `source`. Results
//! are those of the makers or of Epoch AI, not GrandMath's. Another model can still be typed in.

use crate::{Price, ProviderId};

/// A model of a provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudModel {
    pub provider: ProviderId,
    /// The name the provider knows it by.
    pub id: &'static str,
    pub name: &'static str,
    /// When to choose it.
    pub about: &'static str,
    pub price: Price,
    /// What is known about its mathematics, and from whom.
    pub maths: &'static str,
    pub source: &'static str,
}

/// Cents for a million tokens. Where a price for cached input is not known, it is the full one.
const fn cents(input: u64, output: u64, cache_read: u64, cache_write: u64) -> Price {
    Price {
        input: input * 10_000,
        output: output * 10_000,
        cache_read: cache_read * 10_000,
        cache_write: cache_write * 10_000,
    }
}

const ANTHROPIC: &str = "https://platform.claude.com/docs/en/about-claude/models/overview";
const OPENAI: &str = "https://developers.openai.com/api/docs/models";
const DEEPSEEK: &str = "https://api-docs.deepseek.com/quick_start/pricing";
const FRONTIER: &str = "https://benchlm.ai/best/for/math";

/// The recommended model of a provider comes first.
const MODELS: [CloudModel; 12] = [
    CloudModel {
        provider: ProviderId::Claude,
        id: "claude-opus-5-6",
        name: "Claude Opus 5.6",
        about: "The recommended one, at half the price of the largest",
        price: cents(400, 2_000, 20, 500),
        maths: "No result of its own in the list we read",
        source: ANTHROPIC,
    },
    CloudModel {
        provider: ProviderId::Claude,
        id: "claude-fable-5-2",
        name: "Claude Fable 5.2",
        about: "The most capable, for the hardest proofs",
        price: cents(800, 4_000, 20, 1_000),
        maths: "95.1 % in FrontierMath, tiers 1 to 3",
        source: FRONTIER,
    },
    CloudModel {
        provider: ProviderId::Claude,
        id: "claude-sonnet-5-6",
        name: "Claude Sonnet 5.6",
        about: "Quicker and cheaper, for explanations and lessons",
        price: cents(200, 1_000, 10, 250),
        maths: "No result of its own in the list we read",
        source: ANTHROPIC,
    },
    CloudModel {
        provider: ProviderId::OpenAi,
        id: "gpt-6.2-sol",
        name: "GPT-6.2 Sol",
        about: "Close to the largest at a quarter of the price",
        price: cents(200, 1_000, 10, 0),
        maths: "92.6 % in FrontierMath, tiers 1 to 3",
        source: FRONTIER,
    },
    CloudModel {
        provider: ProviderId::OpenAi,
        id: "gpt-6.3-astra",
        name: "GPT-6.3 Astra",
        about: "The most capable, for the hardest proofs",
        price: cents(800, 4_000, 40, 0),
        maths: "94.4 % in FrontierMath, tiers 1 to 3",
        source: FRONTIER,
    },
    CloudModel {
        provider: ProviderId::OpenAi,
        id: "gpt-6.1-terra",
        name: "GPT-6.1 Terra",
        about: "Cheaper, for explanations and lessons",
        price: cents(100, 500, 5, 0),
        maths: "90.9 % in FrontierMath, tiers 1 to 3",
        source: OPENAI,
    },
    CloudModel {
        provider: ProviderId::DeepSeek,
        id: "deepseek-v4-pro",
        name: "DeepSeek V4 Pro",
        about: "The stronger one, at a low price",
        // The price of the busy hours, so that no estimate is too low.
        price: Price {
            input: 1_320_000,
            output: 3_960_000,
            cache_read: 44_000,
            cache_write: 0,
        },
        maths: "95.2 % in HMMT February 2026, by its makers",
        source: DEEPSEEK,
    },
    CloudModel {
        provider: ProviderId::DeepSeek,
        id: "deepseek-flash",
        name: "DeepSeek V4.1 Flash",
        about: "Very cheap, for explanations and lessons",
        price: Price {
            input: 300_000,
            output: 1_200_000,
            cache_read: 6_000,
            cache_write: 0,
        },
        maths: "94.8 % in HMMT February 2026 for the version before it, by its makers",
        source: DEEPSEEK,
    },
    CloudModel {
        provider: ProviderId::OpenRouter,
        id: "openai/gpt-6.2-sol",
        name: "GPT-6.2 Sol",
        about: "Strong in mathematics at a fair price",
        price: cents(200, 1_000, 10, 0),
        maths: "92.6 % in FrontierMath, tiers 1 to 3",
        source: FRONTIER,
    },
    CloudModel {
        provider: ProviderId::OpenRouter,
        id: "anthropic/claude-fable-5.2",
        name: "Claude Fable 5.2",
        about: "The most capable, for the hardest proofs",
        price: cents(800, 4_000, 20, 1_000),
        maths: "95.1 % in FrontierMath, tiers 1 to 3",
        source: FRONTIER,
    },
    CloudModel {
        provider: ProviderId::OpenRouter,
        id: "google/gemini-4-neon",
        name: "Gemini 4 Neon",
        about: "Google's strongest in mathematics",
        price: cents(300, 1_500, 300, 0),
        maths: "91.2 % in FrontierMath, tiers 1 to 3",
        source: FRONTIER,
    },
    CloudModel {
        provider: ProviderId::OpenRouter,
        id: "qwen/qwen3.8-max-0902",
        name: "Qwen3.8 Max",
        about: "From the makers of the local models",
        price: cents(200, 600, 200, 0),
        maths: "97.1 % in HMMT February 2026 for the version before it, by its makers",
        source: "https://openrouter.ai/qwen/qwen3.8-max-0902",
    },
];

/// The models of a provider, the recommended one first.
pub fn models(provider: ProviderId) -> impl Iterator<Item = &'static CloudModel> {
    MODELS
        .iter()
        .filter(move |model| model.provider == provider)
}

pub(crate) fn price(id: &str) -> Option<Price> {
    MODELS
        .iter()
        .find(|model| model.id == id)
        .map(|model| model.price)
}
