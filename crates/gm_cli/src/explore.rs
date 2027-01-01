//! Lessons with numbers that the learner can change.

use std::collections::BTreeMap;
use std::io::Write;

use gm_compute::Dispatcher;

use crate::{Failure, Group};

pub const GROUP: Group = Group {
    name: "explore",
    usage:
        "  grandmath-cli explore                       the lessons with sliders, and their numbers
  grandmath-cli explore <lesson> [<name>=<n>]... write the scene of a lesson",
    run,
};

fn run(arguments: &[&str], output: &mut dyn Write) -> Result<(), Failure> {
    let problem = |error: gm_explore::ExploreError| Failure::Problem(format!("{error}."));
    let [lesson, numbers @ ..] = arguments else {
        for lesson in gm_explore::all() {
            writeln!(output, "{}", lesson.id)?;
            for known in lesson.parameters {
                let (min, max) = ((known.text)(known.min), (known.text)(known.max));
                writeln!(
                    output,
                    "  {}: {} ({} to {}, shown as {min} to {max})",
                    known.id, known.label, known.min, known.max
                )?;
            }
        }
        return Ok(());
    };
    let chosen: BTreeMap<String, i32> = numbers
        .iter()
        .map(|argument| {
            let (name, value) = argument.split_once('=')?;
            Some((name.to_owned(), value.parse().ok()?))
        })
        .collect::<Option<_>>()
        .ok_or_else(Failure::unknown)?;
    let lesson = gm_explore::find(lesson).map_err(problem)?;
    let scene = lesson
        .scene(&chosen, &Dispatcher::processor())
        .map_err(problem)?;
    let text =
        serde_json::to_string(&scene).map_err(|error| Failure::Problem(error.to_string()))?;
    Ok(writeln!(output, "{text}")?)
}
