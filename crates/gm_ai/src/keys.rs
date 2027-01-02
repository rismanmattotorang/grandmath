//! Keys live in the system's keychain and nowhere else (`GM-AI-1`).

use std::fmt;

use crate::ProviderId;

/// A key. It cannot be printed by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(key: &str) -> Result<Self, KeyError> {
        let key = key.trim();
        // A key goes into a header, where only visible ASCII is allowed.
        if key.is_empty() || !key.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(KeyError("this does not look like a key".into()));
        }
        Ok(Self(key.to_owned()))
    }

    /// For a model that needs no key.
    pub(crate) fn none() -> Self {
        Self(String::new())
    }

    pub(crate) fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(hidden)")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyError(pub String);

impl fmt::Display for KeyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for KeyError {}

pub trait KeyStore {
    fn get(&self, provider: ProviderId) -> Result<Option<Secret>, KeyError>;
    fn set(&self, provider: ProviderId, key: &Secret) -> Result<(), KeyError>;
    fn remove(&self, provider: ProviderId) -> Result<(), KeyError>;
}

/// The keychain of macOS, the credential manager of Windows, or the secret service of Linux.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemKeys;

fn entry(provider: ProviderId) -> Result<keyring::Entry, KeyError> {
    keyring::Entry::new("id.gaussian.grandmath.ai", provider.name()).map_err(unavailable)
}

fn unavailable(error: keyring::Error) -> KeyError {
    // The reason is where the keychain was first opened, not in the error that follows.
    let error = match (&error, keyring::Entry::store_status()) {
        (keyring::Error::NoDefaultStore, Err(reason)) => reason,
        _ => &error,
    };
    KeyError(format!("the system keychain is not available: {error}"))
}

impl KeyStore for SystemKeys {
    fn get(&self, provider: ProviderId) -> Result<Option<Secret>, KeyError> {
        match entry(provider)?.get_password() {
            Ok(key) => Secret::new(&key).map(Some),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(unavailable(error)),
        }
    }

    fn set(&self, provider: ProviderId, key: &Secret) -> Result<(), KeyError> {
        entry(provider)?
            .set_password(key.reveal())
            .map_err(unavailable)
    }

    fn remove(&self, provider: ProviderId) -> Result<(), KeyError> {
        match entry(provider)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(unavailable(error)),
        }
    }
}
