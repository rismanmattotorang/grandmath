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
    #[default]
    Claude,
    OpenAi,
    OpenRouter,
}

impl ProviderId {
    pub const ALL: [Self; 3] = [Self::Claude, Self::OpenAi, Self::OpenRouter];

    /// The name in settings, commands and the keychain.
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::OpenAi => "openai",
            Self::OpenRouter => "openrouter",
        }
    }

    /// The name the learner sees.
    pub fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::OpenAi => "OpenAI",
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub provider: ProviderId,
    /// The model for each provider. Only Claude has a default.
    pub models: BTreeMap<ProviderId, String>,
    pub effort: Effort,
    pub limits: Limits,
    /// Prices by model name, for the cost shown to the learner. They go out of date.
    pub prices: BTreeMap<String, Price>,
    /// Whether OpenRouter may pick hosts that keep or train on what is sent.
    pub openrouter_allow_data_collection: bool,
    /// Providers whose notice the learner has accepted (`GM-AI-2`).
    pub accepted: BTreeSet<ProviderId>,
}

impl Default for Settings {
    fn default() -> Self {
        let price = |input, output, cache_read, cache_write| Price {
            input,
            output,
            cache_read,
            cache_write,
        };
        Self {
            provider: ProviderId::Claude,
            models: BTreeMap::from([(ProviderId::Claude, "claude-opus-5-6".to_owned())]),
            effort: Effort::Medium,
            limits: Limits::default(),
            prices: BTreeMap::from([
                (
                    "claude-opus-5-6".to_owned(),
                    price(4_000_000, 20_000_000, 200_000, 5_000_000),
                ),
                (
                    "claude-sonnet-5-6".to_owned(),
                    price(2_000_000, 10_000_000, 100_000, 2_500_000),
                ),
            ]),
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

    pub fn model(&self) -> Option<&str> {
        self.models.get(&self.provider).map(String::as_str)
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
