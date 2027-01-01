//! What a task may use: the library, the Lean checker and the scene author.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use gm_verify::{Lean, Report, Verdict, VerifyError};

use crate::library::Library;
use crate::storyboard::Author;

/// A future that stays on the thread of its task.
pub type LocalFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// Lean, as far as the assistant needs it. [`gm_verify::Lean`] is the real one.
pub trait Checker: Send + Sync {
    fn compile<'a>(&'a self, source: &'a str) -> LocalFuture<'a, Result<Report, VerifyError>>;
    fn gate<'a>(
        &'a self,
        original: &'a str,
        candidate: &'a str,
    ) -> LocalFuture<'a, Result<Verdict, VerifyError>>;
}

impl Checker for Lean {
    fn compile<'a>(&'a self, source: &'a str) -> LocalFuture<'a, Result<Report, VerifyError>> {
        Box::pin(self.compile(source))
    }

    fn gate<'a>(
        &'a self,
        original: &'a str,
        candidate: &'a str,
    ) -> LocalFuture<'a, Result<Verdict, VerifyError>> {
        Box::pin(self.gate(original, candidate))
    }
}

/// The things on a task's desk.
#[derive(Clone)]
pub struct Desk {
    pub library: Arc<dyn Library>,
    /// Missing when the computer has no sandbox or no toolchain. Use cases that need Lean
    /// then say so (`GM-AGT-9`).
    pub lean: Option<Arc<dyn Checker>>,
    pub author: Option<Arc<dyn Author>>,
}
