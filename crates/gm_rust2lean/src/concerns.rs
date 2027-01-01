//! What Aeneas cannot translate, found in the source text before anything runs
//! (`GM-R2L-2`). This reads syntax only: it knows no types, so it can miss a case that a
//! macro or a type hides. Charon and Aeneas have the last word.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use syn::spanned::Spanned as _;
use syn::visit::{self, Visit};

use crate::{TranslateError, at};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    Unsafe,
    Concurrency,
    ReturnInNestedLoops,
    JumpToOuterLoop,
    MutableReferenceAsType,
    /// The file is not Rust that this version can read.
    Unreadable,
}

impl fmt::Display for Reason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unsafe => "unsafe code",
            Self::Concurrency => "threads, locks or async code",
            Self::ReturnInNestedLoops => "a return inside a loop that is inside another loop",
            Self::JumpToOuterLoop => "a break or continue that leaves an outer loop",
            Self::MutableReferenceAsType => "a mutable reference in the place of a generic type",
            Self::Unreadable => "text that could not be read as Rust",
        })
    }
}

/// A place that the translation will most likely refuse.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Concern {
    /// Below the folder of the package.
    pub path: String,
    /// Counted from 1.
    pub line: u32,
    pub reason: Reason,
}

const MOST_FILES: usize = 2_000;
const LONGEST: u64 = 2 * 1024 * 1024;

/// The concerns of all Rust files below `src`.
pub fn concerns(package: &Path) -> Result<Vec<Concern>, TranslateError> {
    if !package.join("Cargo.toml").is_file() {
        return Err(TranslateError::NotAPackage(package.to_path_buf()));
    }
    let mut files = Vec::new();
    collect(&package.join("src"), &mut files)?;
    files.sort();
    let mut found = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).map_err(at(&file))?;
        let path = file.strip_prefix(package).unwrap_or(&file);
        let path = path
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        found.extend(concerns_in(&text, &path));
    }
    Ok(found)
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), TranslateError> {
    for entry in fs::read_dir(folder).map_err(at(folder))? {
        let entry = entry.map_err(at(folder))?;
        // A link may lead out of the package.
        let kind = entry.file_type().map_err(at(entry.path()))?;
        let path = entry.path();
        if kind.is_dir() {
            collect(&path, files)?;
        } else if kind.is_file()
            && path.extension().is_some_and(|end| end == "rs")
            && entry.metadata().map_err(at(&path))?.len() <= LONGEST
            && files.len() < MOST_FILES
        {
            files.push(path);
        }
    }
    Ok(())
}

/// The concerns of one file, in the order of its lines.
pub fn concerns_in(text: &str, path: &str) -> Vec<Concern> {
    let mut reader = Reader::default();
    match syn::parse_file(text) {
        Ok(file) => reader.visit_file(&file),
        Err(error) => reader.note(error.span(), Reason::Unreadable),
    }
    reader
        .found
        .into_iter()
        .map(|(line, reason)| Concern {
            path: path.to_owned(),
            line,
            reason,
        })
        .collect()
}

#[derive(Default)]
struct Reader {
    found: BTreeSet<(u32, Reason)>,
    /// The labels of the loops around this place, from the outermost.
    loops: Vec<Option<syn::Lifetime>>,
}

/// Modules and types of the standard library and of well-known crates.
const CONCURRENT: [&str; 11] = [
    "thread",
    "atomic",
    "Mutex",
    "RwLock",
    "Condvar",
    "mpsc",
    "tokio",
    "rayon",
    "crossbeam",
    "futures",
    "JoinHandle",
];

impl Reader {
    fn note(&mut self, span: proc_macro2::Span, reason: Reason) {
        let line = u32::try_from(span.start().line.max(1)).unwrap_or(u32::MAX);
        self.found.insert((line, reason));
    }

    fn inside(&mut self, label: Option<&syn::Label>, body: impl FnOnce(&mut Self)) {
        self.loops.push(label.map(|label| label.name.clone()));
        body(self);
        self.loops.pop();
    }

    /// A function inside a loop starts again without loops.
    fn apart(&mut self, body: impl FnOnce(&mut Self)) {
        let around = std::mem::take(&mut self.loops);
        body(self);
        self.loops = around;
    }

    fn jump(&mut self, span: proc_macro2::Span, label: Option<&syn::Lifetime>) {
        let Some(label) = label else { return };
        let outer = self.loops.split_last().is_some_and(|(_, outer)| {
            outer
                .iter()
                .flatten()
                .any(|around| around.ident == label.ident)
        });
        if outer {
            self.note(span, Reason::JumpToOuterLoop);
        }
    }

    fn words(&mut self, span: proc_macro2::Span, mut words: impl Iterator<Item = String>) {
        if words.any(|word| CONCURRENT.contains(&word.as_str()) || word.starts_with("Atomic")) {
            self.note(span, Reason::Concurrency);
        }
    }

    fn signature(&mut self, signature: &syn::Signature) {
        if let Some(word) = signature.unsafety {
            self.note(word.span, Reason::Unsafe);
        }
        if let Some(word) = signature.asyncness {
            self.note(word.span, Reason::Concurrency);
        }
    }
}

impl<'ast> Visit<'ast> for Reader {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.signature(&item.sig);
        self.apart(|this| visit::visit_item_fn(this, item));
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.signature(&item.sig);
        self.apart(|this| visit::visit_impl_item_fn(this, item));
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        self.signature(&item.sig);
        self.apart(|this| visit::visit_trait_item_fn(this, item));
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        if let Some(word) = item.unsafety {
            self.note(word.span, Reason::Unsafe);
        }
        visit::visit_item_impl(self, item);
    }

    fn visit_expr_closure(&mut self, closure: &'ast syn::ExprClosure) {
        self.apart(|this| visit::visit_expr_closure(this, closure));
    }

    fn visit_expr_unsafe(&mut self, block: &'ast syn::ExprUnsafe) {
        self.note(block.unsafe_token.span, Reason::Unsafe);
        visit::visit_expr_unsafe(self, block);
    }

    fn visit_expr_async(&mut self, block: &'ast syn::ExprAsync) {
        self.note(block.async_token.span, Reason::Concurrency);
        visit::visit_expr_async(self, block);
    }

    fn visit_expr_loop(&mut self, part: &'ast syn::ExprLoop) {
        self.inside(part.label.as_ref(), |this| {
            visit::visit_expr_loop(this, part);
        });
    }

    fn visit_expr_while(&mut self, part: &'ast syn::ExprWhile) {
        self.inside(part.label.as_ref(), |this| {
            visit::visit_expr_while(this, part);
        });
    }

    fn visit_expr_for_loop(&mut self, part: &'ast syn::ExprForLoop) {
        self.inside(part.label.as_ref(), |this| {
            visit::visit_expr_for_loop(this, part);
        });
    }

    fn visit_expr_return(&mut self, part: &'ast syn::ExprReturn) {
        if self.loops.len() > 1 {
            self.note(part.return_token.span, Reason::ReturnInNestedLoops);
        }
        visit::visit_expr_return(self, part);
    }

    /// `?` returns too.
    fn visit_expr_try(&mut self, part: &'ast syn::ExprTry) {
        if self.loops.len() > 1 {
            self.note(part.question_token.span(), Reason::ReturnInNestedLoops);
        }
        visit::visit_expr_try(self, part);
    }

    fn visit_expr_break(&mut self, part: &'ast syn::ExprBreak) {
        self.jump(part.break_token.span, part.label.as_ref());
        visit::visit_expr_break(self, part);
    }

    fn visit_expr_continue(&mut self, part: &'ast syn::ExprContinue) {
        self.jump(part.continue_token.span, part.label.as_ref());
    }

    fn visit_generic_argument(&mut self, argument: &'ast syn::GenericArgument) {
        if let syn::GenericArgument::Type(syn::Type::Reference(reference)) = argument
            && reference.mutability.is_some()
        {
            self.note(reference.and_token.span(), Reason::MutableReferenceAsType);
        }
        visit::visit_generic_argument(self, argument);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let words = path.segments.iter().map(|part| part.ident.to_string());
        self.words(path.span(), words);
        visit::visit_path(self, path);
    }

    fn visit_use_path(&mut self, path: &'ast syn::UsePath) {
        self.words(path.ident.span(), std::iter::once(path.ident.to_string()));
        visit::visit_use_path(self, path);
    }

    fn visit_use_name(&mut self, name: &'ast syn::UseName) {
        self.words(name.ident.span(), std::iter::once(name.ident.to_string()));
    }

    /// Tests are not part of what gets translated.
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        let for_tests = item.attrs.iter().any(|attribute| {
            attribute.path().is_ident("cfg")
                && attribute
                    .parse_args::<syn::Ident>()
                    .is_ok_and(|word| word == "test")
        });
        if !for_tests {
            visit::visit_item_mod(self, item);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(u32, Reason)> {
        let all = concerns_in(text, "src/lib.rs");
        all.into_iter().map(|one| (one.line, one.reason)).collect()
    }

    #[test]
    fn safe_sequential_code_has_no_concerns() {
        let text = "pub fn gcd(a: u32, b: u32) -> u32 { if b == 0 { a } else { gcd(b, a % b) } }
            fn first(x: &[u32]) -> Option<u32> { for y in x { if *y > 0 { return Some(*y); } } None }
            fn add(x: &mut u32) { 'a: loop { *x += 1; if *x > 9 { break 'a; } } }";
        assert_eq!(found(text), []);
    }

    #[test]
    fn what_aeneas_refuses_is_named_with_its_line() {
        let text = "fn a() { unsafe { b() } }
unsafe fn b() {}
async fn c() {}
use std::sync::Mutex;
static D: std::sync::atomic::AtomicU32 = todo!();
fn e() { loop { loop { return; } } }
fn f() { 'x: loop { loop { break 'x; } } }
fn g(x: &mut u32) -> Option<&mut u32> { Some(x) }
fn h() -> Option<()> { for _ in 0..2 { while true { k()?; } } None }";
        assert_eq!(
            found(text),
            [
                (1, Reason::Unsafe),
                (2, Reason::Unsafe),
                (3, Reason::Concurrency),
                (4, Reason::Concurrency),
                (5, Reason::Concurrency),
                (6, Reason::ReturnInNestedLoops),
                (7, Reason::JumpToOuterLoop),
                (8, Reason::MutableReferenceAsType),
                (9, Reason::ReturnInNestedLoops),
            ]
        );
    }

    #[test]
    fn a_function_inside_a_loop_and_tests_are_apart() {
        let text = "fn a() { loop { loop { let f = || return; f(); break; } break; } }
            #[cfg(test)] mod tests { unsafe fn b() {} }";
        assert_eq!(found(text), []);
        assert_eq!(found("fn ("), [(1, Reason::Unreadable)]);
    }
}
