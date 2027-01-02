//! What a model can ask for. There is no tool for a shell, the network, Git, settings, keys,
//! consent or status (`SPECS.md`, section 8.5).

use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use gm_verify::text::{Hole, Signature};
use gm_verify::{Report, VerifyError};

use crate::desk::{Desk, LocalFuture};
use crate::library::{Library, hints, not_here};
use crate::{ToolSpec, quick, schema};

const LONGEST_RESULT: usize = 20_000;

/// What a tool gives back to the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub text: String,
    pub is_error: bool,
    /// The kind of mistake, when the model's work was wrong and not its way of asking.
    pub mistake: Option<String>,
}

impl Output {
    pub fn ok(value: &Value) -> Self {
        Self {
            text: cut(value.to_string(), LONGEST_RESULT),
            is_error: false,
            mistake: None,
        }
    }

    pub fn error(why: impl Into<String>) -> Self {
        Self {
            text: cut(why.into(), LONGEST_RESULT),
            is_error: true,
            mistake: None,
        }
    }
}

pub(crate) fn cut(text: String, longest: usize) -> String {
    match text.char_indices().nth(longest) {
        Some((end, _)) => format!("{}… (cut here; ask for less)", &text[..end]),
        None => text,
    }
}

type Run<'a> = Box<dyn Fn(Value) -> LocalFuture<'a, Output> + 'a>;

/// The tools of one use case.
#[derive(Default)]
pub struct Tools<'a> {
    entries: Vec<(ToolSpec, Run<'a>)>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Search {
    /// Names, parts of names, or words from the documentation.
    query: String,
    /// How many results, at most 20.
    limit: u32,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Topics {
    /// How many topics, at most 20.
    limit: u32,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Name {
    /// The full name, such as `Nat.gcd_comm`.
    name: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Lines {
    /// A path as another tool gave it.
    path: String,
    first: u32,
    /// At most 200 lines after the first.
    last: u32,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Code {
    /// A complete Lean file, with its imports.
    source: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Proof {
    /// What to put in place of the `sorry`. Start at the left margin.
    proof: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Candidates {
    /// Up to 8 short proofs to try in place of the `sorry`.
    proofs: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Proposition {
    /// A closed proposition, such as `∀ n : Nat, n < 5 → n * n < 20`.
    proposition: String,
}

impl<'a> Tools<'a> {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn add<I: DeserializeOwned + JsonSchema>(
        &mut self,
        name: &str,
        description: &str,
        run: impl Fn(I) -> LocalFuture<'a, Output> + 'a,
    ) {
        let spec = ToolSpec {
            name: name.into(),
            description: description.into(),
            input: schema::of::<I>(),
        };
        self.entries.push((
            spec,
            Box::new(move |input| match serde_json::from_value(input) {
                Ok(input) => run(input),
                Err(error) => {
                    let why = format!("The input is not valid: {error}");
                    Box::pin(async move { Output::error(why) })
                }
            }),
        ));
    }

    pub fn specs(&self) -> Vec<ToolSpec> {
        self.entries.iter().map(|(spec, _)| spec.clone()).collect()
    }

    pub async fn call(&self, name: &str, input: Value) -> Output {
        match self.entries.iter().find(|(spec, _)| spec.name == name) {
            Some((_, run)) => run(input).await,
            None => Output::error(format!("There is no tool named {name}.")),
        }
    }

    /// The tools that only look things up.
    pub fn reading(desk: &Desk) -> Self {
        let mut tools = Self::none();
        let library = desk.library.clone();
        tools.add("search_library", "Finds declarations of the open library by name or by words from their documentation and statement. Try several short queries.", move |input: Search| {
            let found = library.search(&input.query, input.limit.clamp(1, 20) as usize);
            let output = Output::ok(&json!({ "origin": library.origin(), "found": found }));
            Box::pin(async move { output })
        });
        let library = desk.library.clone();
        tools.add(
            "read_declaration",
            "Gives the statement, documentation, place and status of one declaration.",
            move |input: Name| {
                let output = library.declaration(&input.name).map_or_else(
                    || Output::error(not_here(library.as_ref(), &input.name)),
                    |declaration| {
                        Output::ok(
                            &json!({ "origin": library.origin(), "declaration": declaration }),
                        )
                    },
                );
                Box::pin(async move { output })
            },
        );
        let library = desk.library.clone();
        tools.add(
            "read_dependencies",
            "Gives what a declaration uses and what uses it.",
            move |input: Name| {
                let output = library.dependencies(&input.name).map_or_else(
                    || Output::error(not_here(library.as_ref(), &input.name)),
                    |dependencies| Output::ok(&json!(dependencies)),
                );
                Box::pin(async move { output })
            },
        );
        let library = desk.library.clone();
        tools.add(
            "read_lines",
            "Gives lines of a source file of the open library.",
            move |input: Lines| {
                let (first, last) = (
                    input.first as usize,
                    (input.last as usize).min(input.first as usize + 200),
                );
                let output = library.source(&input.path, first, last).map_or_else(
                    || Output::error("This library has no such lines."),
                    |text| Output::ok(&json!({ "path": input.path, "first": first, "text": text })),
                );
                Box::pin(async move { output })
            },
        );
        tools
    }

    /// Adds the tool that says what the library is about as a whole.
    #[must_use]
    pub fn with_topics(mut self, desk: &Desk) -> Self {
        let library = desk.library.clone();
        self.add(
            "read_topics",
            "Says what the open library is about: its largest groups of declarations that belong together, with their ideas and most used declarations. For questions about the whole library.",
            move |input: Topics| {
                let topics = library.topics(input.limit.clamp(1, 20) as usize);
                let output = if topics.is_empty() {
                    Output::error("The topics of this library are not known. Search it instead.")
                } else {
                    Output::ok(&json!({ "origin": library.origin(), "topics": topics }))
                };
                Box::pin(async move { output })
            },
        );
        self
    }

    /// Adds the tools that run Lean in the sandbox, if there is one.
    #[must_use]
    pub fn with_lean(mut self, desk: &Desk) -> Self {
        let Some(lean) = desk.lean.clone() else {
            return self;
        };
        let (checker, library) = (lean.clone(), desk.library.clone());
        self.add("check_lean", "Compiles a complete Lean file and gives back what Lean says. Compiling is not the same as being accepted as a proof.", move |input: Code| {
            let (lean, library) = (checker.clone(), library.clone());
            Box::pin(async move { compiled(library.as_ref(), lean.compile(&input.source).await) })
        });
        self.add("find_counterexample", "Asks Lean whether a closed proposition is false, by deciding it. Works for statements that Lean can evaluate, such as bounded ones about numbers, and general ones that fail at 0, 1, 2 or 3.", move |input: Proposition| {
            let lean = lean.clone();
            Box::pin(async move {
                let statement = match Signature::parse(&format!(": {}", input.proposition)) {
                    Ok(statement) => statement.claim,
                    Err(why) => return Output::error(why),
                };
                let source = format!("example : ¬ ({statement}) := by\n  {}\n", quick::refute());
                match lean.compile(&source).await {
                    Ok(report) => Output::ok(&json!({
                        "false": report.compiles(),
                        "note": if report.compiles() { "Lean confirms that it is false." } else { "Not settled. This does not mean that it is true." },
                    })),
                    Err(error) => Output::error(error.to_string()),
                }
            })
        });
        self
    }

    /// Adds tools that try proofs in place of one `sorry` of `source`.
    #[must_use]
    pub fn with_hole(mut self, desk: &Desk, source: &str, hole: &Hole) -> Self {
        let Some(lean) = desk.lean.clone() else {
            return self;
        };
        let (checker, text, place) = (lean.clone(), source.to_owned(), hole.clone());
        let library = desk.library.clone();
        self.add("try_proof", "Puts a proof in place of the `sorry` and compiles the whole file. Gives back errors and open goals.", move |input: Proof| {
            let (lean, candidate) = (checker.clone(), place.fill(&text, &input.proof));
            let library = library.clone();
            Box::pin(async move { compiled(library.as_ref(), lean.compile(&candidate).await) })
        });
        let (text, place) = (source.to_owned(), hole.clone());
        self.add("try_tactics", "Tries up to 8 short proofs in place of the `sorry`, one after the other, and says which ones compile.", move |input: Candidates| {
            let (lean, text, place) = (lean.clone(), text.clone(), place.clone());
            Box::pin(async move {
                let mut results = Vec::new();
                for proof in input.proofs.iter().take(8) {
                    let result = match lean.compile(&place.fill(&text, proof)).await {
                        Ok(report) => json!({ "proof": proof, "compiles": report.compiles(), "first_error": report.errors().next() }),
                        Err(error) => json!({ "proof": proof, "compiles": false, "first_error": error.to_string() }),
                    };
                    results.push(result);
                }
                Output::ok(&json!(results))
            })
        });
        self
    }
}

fn compiled(library: &dyn Library, result: Result<Report, VerifyError>) -> Output {
    match result {
        Ok(report) => {
            let said: Vec<&str> = report.errors().map(|error| error.text.as_str()).collect();
            let hints = hints(library, &said.join("\n"));
            let mut value = json!({ "compiles": report.compiles(), "messages": report.messages });
            if !hints.is_empty() {
                value["hint"] = hints.into();
            }
            Output {
                mistake: said
                    .first()
                    .map(|text| text.lines().next().unwrap_or_default().to_owned()),
                ..Output::ok(&value)
            }
        }
        Err(error) => Output::error(error.to_string()),
    }
}
