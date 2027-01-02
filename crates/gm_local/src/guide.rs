//! Keeps a reply to its form while the engine writes it.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use smiley_core::serve::Guide;
use smiley_core::tokenizer::Tokenizer;

use crate::grammar::{Grammar, State};

/// After this many refused tokens all tokens are checked at once.
const PATIENCE: usize = 24;
const THOUGHT_ENDS: &[u8] = b"</think>";

/// What a guide needs to know about the tokens of a model. Made once for each model.
pub struct Vocabulary {
    bytes: Vec<Box<[u8]>>,
    /// Marks that end a turn or stand for something else than text.
    marks: HashSet<u32>,
    ends: Vec<u32>,
    /// What closes a thought that has used up its room.
    close: Vec<u32>,
}

impl Vocabulary {
    /// `size` is how many outputs the model has, which can be more than there are tokens.
    pub fn new(tokenizer: &Tokenizer, size: usize, ends: Vec<u32>) -> Self {
        let tokens = || 0..u32::try_from(size).unwrap_or(u32::MAX);
        let written = ["<tool_call>", "</tool_call>", "</think>"];
        let written = written.map(|mark| tokenizer.id_of(mark));
        Self {
            bytes: tokens()
                .map(|token| tokenizer.token_bytes(token).into_boxed_slice())
                .collect(),
            marks: tokens()
                .filter(|&token| tokenizer.is_special(token) && !written.contains(&Some(token)))
                .collect(),
            ends,
            close: tokenizer.encode("\n</think>\n\n"),
        }
    }

    fn text(&self, token: u32) -> &[u8] {
        self.bytes.get(token as usize).map_or(&[], |bytes| bytes)
    }

    fn fits(&self, state: &State, token: u32) -> Option<State> {
        if self.marks.contains(&token) {
            return None;
        }
        state.after(self.text(token))
    }
}

enum Stage {
    /// Free text before the answer, for so many tokens more. `tail` is its end.
    Thinking {
        left: usize,
        tail: Vec<u8>,
    },
    /// Tokens that are decided already, in reverse.
    Closing(Vec<u32>),
    Answering,
}

/// The guide of one reply.
pub struct Form {
    vocabulary: Arc<Vocabulary>,
    stage: Stage,
    state: State,
    /// Set when no token fits. The reply ends there.
    broken: Arc<AtomicBool>,
}

impl Form {
    /// A reply that may think for up to `thinking` tokens before it answers.
    pub fn new(
        vocabulary: Arc<Vocabulary>,
        grammar: Grammar,
        thinking: usize,
        broken: Arc<AtomicBool>,
    ) -> Self {
        Self {
            vocabulary,
            stage: if thinking == 0 {
                Stage::Answering
            } else {
                Stage::Thinking {
                    left: thinking,
                    tail: Vec::new(),
                }
            },
            state: Arc::new(grammar).start(),
            broken,
        }
    }

    fn answer(&mut self, logits: &mut [f32], draw: &mut dyn FnMut(&[f32]) -> u32) -> u32 {
        for _ in 0..PATIENCE {
            let token = draw(logits);
            if self.take(token) {
                return token;
            }
            logits[token as usize] = f32::NEG_INFINITY;
        }
        for (token, logit) in (0..).zip(logits.iter_mut()) {
            let fits = if self.vocabulary.ends.contains(&token) {
                self.state.may_end()
            } else {
                self.vocabulary.fits(&self.state, token).is_some()
            };
            if !fits {
                *logit = f32::NEG_INFINITY;
            }
        }
        let token = draw(logits);
        if !self.take(token) {
            self.broken.store(true, Ordering::Relaxed);
            return self.vocabulary.ends.first().copied().unwrap_or(token);
        }
        token
    }

    /// Goes on with this token, if it fits.
    fn take(&mut self, token: u32) -> bool {
        if self.vocabulary.ends.contains(&token) {
            return self.state.may_end();
        }
        let next = self.vocabulary.fits(&self.state, token);
        let fits = next.is_some();
        if let Some(next) = next {
            self.state = next;
        }
        fits
    }
}

impl Guide for Form {
    fn choose(&mut self, logits: &mut [f32], draw: &mut dyn FnMut(&[f32]) -> u32) -> u32 {
        match &mut self.stage {
            Stage::Answering => self.answer(logits, draw),
            Stage::Closing(rest) => {
                let token = rest.pop();
                if rest.is_empty() {
                    self.stage = Stage::Answering;
                }
                token.unwrap_or_else(|| self.answer(logits, draw))
            }
            Stage::Thinking { left: 0, .. } => {
                let mut rest: Vec<u32> = self.vocabulary.close.iter().rev().copied().collect();
                let token = rest.pop();
                self.stage = if rest.is_empty() {
                    Stage::Answering
                } else {
                    Stage::Closing(rest)
                };
                token.unwrap_or_else(|| self.answer(logits, draw))
            }
            Stage::Thinking { left, tail } => {
                let marks = self.vocabulary.marks.iter().chain(&self.vocabulary.ends);
                for &token in marks {
                    if let Some(logit) = logits.get_mut(token as usize) {
                        *logit = f32::NEG_INFINITY;
                    }
                }
                let token = draw(logits);
                *left -= 1;
                tail.extend(self.vocabulary.text(token));
                let old = tail.len().saturating_sub(THOUGHT_ENDS.len() + 8);
                tail.drain(..old);
                if tail
                    .windows(THOUGHT_ENDS.len())
                    .any(|part| part == THOUGHT_ENDS)
                {
                    self.stage = Stage::Answering;
                }
                token
            }
        }
    }
}
