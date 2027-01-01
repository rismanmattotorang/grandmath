//! What the learner has chosen. Keys are not among it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum ProviderId {
    /// A model on this computer. Nothing is sent anywhere.
    #[default]
    Local,
    Claude,
    OpenAi,
    DeepSeek,
    OpenRouter,
}

impl ProviderId {
    pub const ALL: [Self; 5] = [
        Self::Local,
        Self::Claude,
        Self::OpenAi,
        Self::DeepSeek,
        Self::OpenRouter,
    ];

    /// Whether it needs no key, no notice and no network (`GM-LOC-1`).
    pub fn is_local(self) -> bool {
        self == Self::Local
    }

    /// The name in settings, commands and the keychain.
    pub fn name(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Claude => "claude",
            Self::OpenAi => "openai",
            Self::DeepSeek => "deepseek",
            Self::OpenRouter => "openrouter",
        }
    }

    /// The name the learner sees.
    pub fn label(self) -> &'static str {
        match self {
            Self::Local => "Local AI",
            Self::Claude => "Claude",
            Self::OpenAi => "OpenAI",
            Self::DeepSeek => "DeepSeek",
            Self::OpenRouter => "OpenRouter",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.name() == name)
    }
}

/// How hard the model should think.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    #[default]
    Medium,
    High,
}

impl Effort {
    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// Limits of one task (`GM-AI-3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// Answers that may be judged and sent back.
    pub attempts: u32,
    pub output_tokens: u64,
    pub minutes: u64,
    /// Requests to the provider, whatever they were for.
    pub requests: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            attempts: 8,
            output_tokens: 200_000,
            minutes: 10,
            requests: 60,
        }
    }
}

impl Limits {
    pub(crate) fn time(&self) -> Duration {
        Duration::from_secs(self.minutes * 60)
    }
}

/// Price of a million tokens, in millionths of a dollar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Price {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

/// Where a model on this computer runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunOn {
    /// The graphics card when there is one that helps, and the processor otherwise.
    #[default]
    Auto,
    Processor,
    Card,
}

/// How Local AI works (`GM-LOC-8`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LocalSettings {
    pub run_on: RunOn,
    /// The program `llama-server`, when it is not on the search path.
    pub llama_server: Option<std::path::PathBuf>,
    /// The folder of the models. The usual one otherwise.
    pub models: Option<std::path::PathBuf>,
    /// Minutes without a question after which the model gives its memory back.
    pub unload_after: u64,
    /// Whether the library is also searched by meaning, which needs a second small model.
    pub search_by_meaning: bool,
    /// Writing costs no money here but takes longer, so the limits are others.
    pub limits: Limits,
}

impl Default for LocalSettings {
    fn default() -> Self {
        Self {
            run_on: RunOn::Auto,
            llama_server: None,
            models: None,
            unload_after: 15,
            search_by_meaning: false,
            limits: Limits {
                attempts: 12,
                output_tokens: 40_000,
                minutes: 30,
                requests: 60,
            },
        }
    }
}

/// The name that leaves the choice of a local model to GrandMath.
pub const BEST_LOCAL: &str = "best";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub provider: ProviderId,
    /// The model for each provider, where it is not the first of its list.
    pub models: BTreeMap<ProviderId, String>,
    pub effort: Effort,
    pub limits: Limits,
    pub local: LocalSettings,
    /// Whether code tries Lean's usual tactics before a model is asked (`GM-LOC-10`).
    pub tactics_first: bool,
    /// Prices by model name that replace those GrandMath knows, which go out of date.
    pub prices: BTreeMap<String, Price>,
    /// Whether OpenRouter may pick hosts that keep or train on what is sent.
    pub openrouter_allow_data_collection: bool,
    /// Providers whose notice the learner has accepted (`GM-AI-2`).
    pub accepted: BTreeSet<ProviderId>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: ProviderId::default(),
            models: BTreeMap::new(),
            effort: Effort::Medium,
            limits: Limits::default(),
            local: LocalSettings::default(),
            tactics_first: true,
            prices: BTreeMap::new(),
            openrouter_allow_data_collection: false,
            accepted: BTreeSet::new(),
        }
    }
}

#[derive(Debug)]
pub enum SettingsError {
    Io(io::Error),
    Invalid(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(
                formatter,
                "the AI settings cannot be read or written: {error}"
            ),
            Self::Invalid(why) => write!(formatter, "the AI settings are not valid: {why}"),
        }
    }
}

impl std::error::Error for SettingsError {}

impl Settings {
    /// Reads the settings, or gives the defaults when there is no file yet.
    pub fn load(path: &Path) -> Result<Self, SettingsError> {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|error| SettingsError::Invalid(error.to_string())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(SettingsError::Io(error)),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        let text = serde_json::to_vec_pretty(self)
            .map_err(|error| SettingsError::Invalid(error.to_string()))?;
        write_whole(path, &text).map_err(SettingsError::Io)
    }

    pub fn model(&self) -> &str {
        self.model_of(self.provider)
    }

    /// The chosen model of a provider, or the one GrandMath recommends.
    pub fn model_of(&self, provider: ProviderId) -> &str {
        match self.models.get(&provider) {
            Some(model) => model,
            None if provider.is_local() => BEST_LOCAL,
            None => crate::cloud::models(provider)
                .map(|model| model.id)
                .next()
                .unwrap_or_default(),
        }
    }

    /// The limits of a task with the chosen provider.
    pub fn task_limits(&self) -> Limits {
        if self.provider.is_local() {
            self.local.limits
        } else {
            self.limits
        }
    }

    pub fn price(&self, model: &str) -> Option<Price> {
        self.prices
            .get(model)
            .copied()
            .or_else(|| crate::cloud::price(model))
    }
}

/// Replaces a file in one step, so that a crash leaves the old one or the new one.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}
