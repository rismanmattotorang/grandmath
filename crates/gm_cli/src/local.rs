//! The models of this computer: `local …`, and the process that runs one.

use std::ffi::OsString;
use std::io::{self, Write};
use std::time::Instant;

use gm_ai::block_on;
use gm_local::{
    CancellationToken, Fit, Launch, LocalAi, Machine, Model, OLDEST_BUILD, Size, Store,
    default_model, models, worker,
};
use serde_json::{Value, json};

use crate::ai::World;
use crate::{Failure, Group};

pub const GROUP: Group = Group {
    name: "local",
    usage: "\
  grandmath-cli local                         models for this computer, and which are here
  grandmath-cli local get [<model>]           download one from Hugging Face, or go on with it
  grandmath-cli local remove <model>
  grandmath-cli local try <model> <question>  ask a model directly, and measure it",
    run,
};

/// Started by GrandMath itself (`GM-LOC-4`).
pub const ENGINE: Group = Group {
    name: gm_local::ENGINE_COMMAND,
    usage: "",
    run: |rest, mut output| {
        let arguments: Vec<OsString> = rest.iter().map(OsString::from).collect();
        let options = worker::Options::parse(&arguments).ok_or_else(Failure::unknown)?;
        Ok(worker::run(
            &options,
            io::BufReader::new(io::stdin()),
            &mut output,
        )?)
    },
};

fn run(rest: &[&str], output: &mut dyn Write) -> Result<(), Failure> {
    let local = local_ai()?;
    let store = local
        .store()
        .ok_or_else(|| problem("there is no home folder to keep models in"))?;
    match rest {
        [] => list(store, local.machine(), output),
        ["get"] => get(store, default_model(local.machine()), output),
        ["get", name] => get(store, named(name)?, output),
        ["remove", name] => {
            let model = named(name)?;
            store.remove(model).map_err(problem)?;
            Ok(writeln!(
                output,
                "{} is not on this computer any more.",
                model.name
            )?)
        }
        ["try", name, question] => attempt(&local, named(name)?, question, output),
        _ => Err(Failure::unknown()),
    }
}

/// The models of this computer, as the settings of the assistant want them.
fn local_ai() -> Result<LocalAi, Failure> {
    let settings = World::real().load().map_err(problem)?;
    let launch = Launch::this_program().map_err(problem)?;
    Ok(LocalAi::new(settings.local, launch))
}

fn problem(why: impl ToString) -> Failure {
    Failure::Problem(why.to_string())
}

fn named(name: &str) -> Result<&'static Model, Failure> {
    gm_local::model(name).ok_or_else(|| {
        let names: Vec<&str> = models().iter().map(|model| model.id.as_str()).collect();
        problem(format!("{name:?} is not in the list: {}", names.join(", ")))
    })
}

fn list(store: &Store, machine: &Machine, output: &mut dyn Write) -> Result<(), Failure> {
    writeln!(
        output,
        "{}, {} cores, {} memory ({} a second)",
        machine.processor,
        machine.cores,
        Size(machine.memory),
        Size(machine.memory_speed)
    )?;
    if let Some(program) = &machine.llama {
        let (path, build) = (program.path.display(), program.build);
        writeln!(output, "llama.cpp, build {build}: {path}")?;
    }
    match &machine.card {
        Some(card) => writeln!(output, "{}, {} memory\n", card.name, Size(card.memory))?,
        None => writeln!(output, "No graphics card is used.\n")?,
    }
    let chosen = default_model(machine);
    for model in models() {
        let here = if store.has(model) {
            "here".to_owned()
        } else if store.arrived(model) > 0 {
            format!("{} arrived", Size(store.arrived(model)))
        } else {
            format!("{} to download", Size(model.bytes))
        };
        let fit = match model.fit(machine) {
            Fit::Good(plan) if plan.on_card => "on the graphics card".into(),
            Fit::Good(plan) => format!("about {} tokens a second", plan.tokens_a_second),
            Fit::Slow(_) => "slow on this computer".into(),
            Fit::TooLarge { needs, .. } => format!("needs {} of memory", Size(needs)),
            Fit::NeedsEngine => format!("needs llama.cpp, build {} or newer", OLDEST_BUILD),
        };
        let mark = if model.id == chosen.id { '*' } else { ' ' };
        writeln!(
            output,
            "{mark} {:<18} {:<28} {here}, {fit}",
            model.id, model.name
        )?;
    }
    Ok(writeln!(
        output,
        "\n* suits this computer best. Models are in {}",
        store.folder().display()
    )?)
}

fn get(store: &Store, model: &Model, output: &mut dyn Write) -> Result<(), Failure> {
    let mut told = u64::MAX;
    let stop = CancellationToken::new();
    let fetched = store.download(model, &stop, |progress| {
        let percent = progress.arrived * 100 / progress.total.max(1);
        if progress.checking {
            eprintln!("· checking the file");
        } else if percent != told {
            told = percent;
            eprint!(
                "\r· {} of {} ({percent} %)  ",
                Size(progress.arrived),
                Size(progress.total)
            );
        }
    });
    let path = block_on(fetched).map_err(problem)?.map_err(problem)?;
    Ok(writeln!(
        output,
        "{} is ready: {}",
        model.name,
        path.display()
    )?)
}

fn attempt(
    local: &LocalAi,
    model: &Model,
    question: &str,
    output: &mut dyn Write,
) -> Result<(), Failure> {
    local.choose(&model.id).map_err(problem)?;
    let body = json!({
        "model": model.id,
        "messages": [{ "role": "user", "content": question }],
        "max_tokens": 1024,
    });
    let start = Instant::now();
    let reply = block_on(local.chat(&body))
        .map_err(problem)?
        .map_err(problem)?;
    let text = reply
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str);
    writeln!(output, "{}", text.unwrap_or_default())?;
    if let Some(notice) = local.notice() {
        eprintln!("· {notice}");
    }
    eprintln!("· {} s, {}", start.elapsed().as_secs(), reply["timings"]);
    Ok(())
}
