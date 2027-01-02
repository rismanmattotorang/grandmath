//! Words and `--name value` pairs.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::str::FromStr;

use super::Problem;

const SWITCHES: [&str; 4] = ["json", "model-only", "run", "yes"];

pub struct Options<'a> {
    words: std::vec::IntoIter<&'a str>,
    named: BTreeMap<&'a str, &'a str>,
}

impl<'a> Options<'a> {
    pub fn parse(arguments: &[&'a str]) -> Result<Self, Problem> {
        let mut words = Vec::new();
        let mut named = BTreeMap::new();
        let mut arguments = arguments.iter();
        while let Some(&argument) = arguments.next() {
            let Some(name) = argument.strip_prefix("--") else {
                words.push(argument);
                continue;
            };
            // After a bare `--` everything is a word, such as a statement with dashes.
            if name.is_empty() {
                words.extend(arguments.by_ref());
                break;
            }
            let value = if SWITCHES.contains(&name) {
                ""
            } else {
                arguments
                    .next()
                    .ok_or_else(|| Problem::usage(format!("--{name} needs a value.")))?
            };
            if named.insert(name, value).is_some() {
                return Err(Problem::usage(format!("--{name} is there twice.")));
            }
        }
        Ok(Self {
            words: words.into_iter(),
            named,
        })
    }

    pub fn word(&mut self, what: &str) -> Result<&'a str, Problem> {
        self.words
            .next()
            .ok_or_else(|| Problem::usage(format!("{what} is missing.")))
    }

    pub fn maybe_word(&mut self) -> Option<&'a str> {
        self.words.next()
    }

    pub fn take(&mut self, name: &str) -> Option<&'a str> {
        self.named.remove(name)
    }

    pub fn needed(&mut self, name: &str) -> Result<&'a str, Problem> {
        self.take(name)
            .ok_or_else(|| Problem::usage(format!("--{name} is missing.")))
    }

    pub fn is_on(&mut self, name: &str) -> bool {
        self.take(name).is_some()
    }

    pub fn number<T: FromStr>(&mut self, name: &str, otherwise: T) -> Result<T, Problem> {
        match self.take(name) {
            None => Ok(otherwise),
            Some(text) => text
                .parse()
                .map_err(|_| Problem::usage(format!("--{name} needs a number, not {text:?}."))),
        }
    }

    /// Which `sorry`, from 0. People count from 1.
    pub fn hole(&mut self) -> Result<usize, Problem> {
        self.number("sorry", 1_usize)?
            .checked_sub(1)
            .ok_or_else(|| Problem::usage("--sorry counts from 1."))
    }

    pub fn folder(&mut self) -> PathBuf {
        self.take("in").unwrap_or(".").into()
    }

    /// Refuses what no one has asked for, so that a typing mistake is not ignored.
    pub fn done(mut self) -> Result<(), Problem> {
        if let Some(word) = self.words.next() {
            return Err(Problem::usage(format!("{word:?} is not expected here.")));
        }
        match self.named.keys().next() {
            Some(name) => Err(Problem::usage(format!("--{name} is not known here."))),
            None => Ok(()),
        }
    }
}
