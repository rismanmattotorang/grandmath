//! Prints the scene of a small recursion, to look at with `gm_native`'s `show` example.

use gm_author::{AuthorError, Call, Language, Subject, Trace, recursion, scene};
use gm_scene::Status;

fn fib(n: u32, parent: Option<usize>, calls: &mut Vec<Call>) -> u32 {
    let at = calls.len();
    calls.push(Call {
        parent,
        arguments: vec![n.to_string()],
        value: String::new(),
    });
    let value = match n {
        0 | 1 => n,
        _ => fib(n - 2, Some(at), calls) + fib(n - 1, Some(at), calls),
    };
    calls[at].value = value.to_string();
    value
}

fn main() -> Result<(), AuthorError> {
    let code = "def fib : Nat → Nat\n  | 0 => 0\n  | 1 => 1\n  | n + 2 => fib n + fib (n + 1)";
    let subject = Subject {
        name: "fib".into(),
        word: "def".into(),
        language: Language::Lean,
        module: "Fib".into(),
        path: "Fib.lean".into(),
        line: 1,
        doc: Some("The Fibonacci numbers.".into()),
        statement: "def fib : Nat → Nat".into(),
        source: Some(code.into()),
        repo: None,
        rev: None,
        toolchain: None,
        status: Status::Illustration,
        axioms: None,
    };
    let mut calls = Vec::new();
    fib(5, None, &mut calls);
    let made = scene(&subject, recursion(&subject, code, &Trace { calls })?)?;
    println!("{}", serde_json::to_string(&made).unwrap_or_default());
    Ok(())
}
