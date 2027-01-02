//! Choosing a provider, agreeing to its notice and storing a key.

use std::io::{BufRead, Write};

use gm_ai::{Effort, Memory, ProviderId, Secret};

use super::options::Options;
use super::{Problem, World, clean};

/// Keys are short. A larger input is a file by mistake.
const LONGEST_KEY: usize = 4_096;

fn provider(name: &str) -> Result<ProviderId, Problem> {
    ProviderId::from_name(name).ok_or_else(|| {
        Problem::usage(format!(
            "{name:?} is not a provider. Use local, claude, openai, deepseek or openrouter."
        ))
    })
}

pub fn status(world: &World, output: &mut impl Write) -> Result<(), Problem> {
    let settings = world.load()?;
    for provider in ProviderId::ALL {
        let mark = if provider == settings.provider {
            '*'
        } else {
            ' '
        };
        let model = settings.model_of(provider);
        let line = if provider.is_local() {
            format!(
                "{mark} {:<11} {model}, needs no key and sends nothing",
                provider.label()
            )
        } else {
            let agreed = if settings.accepted.contains(&provider) {
                "notice accepted"
            } else {
                "notice not accepted"
            };
            let key = match world.keys.get(provider) {
                Ok(Some(_)) => "key stored".to_owned(),
                Ok(None) => "no key".to_owned(),
                Err(error) => error.to_string(),
            };
            format!("{mark} {:<11} {model}, {agreed}, {key}", provider.label())
        };
        writeln!(output, "{}", clean(&line))?;
    }
    let limits = settings.task_limits();
    writeln!(
        output,
        "\nEffort {}. Each task may use {} attempts, {} output tokens, {} requests and {} minutes.",
        settings.effort.name(),
        limits.attempts,
        limits.output_tokens,
        limits.requests,
        limits.minutes
    )?;
    let tactics = if settings.tactics_first {
        "Lean's own tactics are tried before a model is asked."
    } else {
        "A model is asked at once, without trying Lean's own tactics first."
    };
    let remembered = world
        .memory
        .as_ref()
        .map_or(0, |path| Memory::at(path).all().len());
    writeln!(
        output,
        "{tactics} {remembered} accepted proofs are remembered here."
    )?;
    Ok(writeln!(
        output,
        "Settings: {}",
        world.settings_file()?.display()
    )?)
}

pub fn choose(world: &World, rest: &[&str], output: &mut impl Write) -> Result<(), Problem> {
    let mut options = Options::parse(rest)?;
    let provider = provider(options.word("The provider")?)?;
    let model = options.maybe_word();
    options.done()?;
    let mut settings = world.load()?;
    settings.provider = provider;
    if let Some(model) = model {
        settings.models.insert(provider, model.to_owned());
    }
    settings
        .save(world.settings_file()?)
        .map_err(Problem::other)?;
    Ok(writeln!(
        output,
        "{} with {}",
        provider.label(),
        clean(settings.model())
    )?)
}

pub fn models(rest: &[&str], output: &mut impl Write) -> Result<(), Problem> {
    let providers = match rest {
        [] => ProviderId::ALL.to_vec(),
        [name] => vec![provider(name)?],
        _ => return Err(Problem::usage("Name one provider, or none.")),
    };
    for provider in providers {
        if provider.is_local() {
            writeln!(output, "Local AI: see grandmath-cli local\n")?;
            continue;
        }
        writeln!(output, "{}", provider.label())?;
        for model in gm_ai::cloud::models(provider) {
            let price =
                |micros: u64| format!("${}.{:02}", micros / 1_000_000, micros % 1_000_000 / 10_000);
            writeln!(
                output,
                "  {:<28} {}\n  {:<28} {}; {} in and {} out for a million tokens",
                model.id,
                model.about,
                "",
                model.maths,
                price(model.price.input),
                price(model.price.output)
            )?;
        }
        writeln!(output)?;
    }
    Ok(writeln!(
        output,
        "Results are as reported on 1 January 2027, not measured by GrandMath."
    )?)
}

pub fn accept(world: &World, rest: &[&str], output: &mut impl Write) -> Result<(), Problem> {
    let mut options = Options::parse(rest)?;
    let provider = provider(options.word("The provider")?)?;
    let yes = options.is_on("yes");
    options.done()?;
    let mut settings = world.load()?;
    let notice = provider.notice(&settings);
    writeln!(
        output,
        "Before the first question to {} ({}):",
        provider.label(),
        notice.address
    )?;
    for fact in &notice.facts {
        writeln!(output, "- {fact}")?;
    }
    if !yes {
        writeln!(
            output,
            "\nIf you agree: grandmath-cli ai accept {} --yes",
            provider.name()
        )?;
        return Ok(());
    }
    settings.accepted.insert(provider);
    settings
        .save(world.settings_file()?)
        .map_err(Problem::other)?;
    Ok(writeln!(output, "\nAccepted.")?)
}

pub fn key(
    world: &World,
    rest: &[&str],
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<(), Problem> {
    match rest {
        ["set", name] => {
            let provider = provider(name)?;
            // Not an argument: those are visible to other programs and stay in the history.
            eprintln!(
                "Paste the key for {} and press Enter. It is visible while you paste.",
                provider.label()
            );
            let mut text = String::new();
            std::io::Read::take(&mut *input, LONGEST_KEY as u64)
                .read_line(&mut text)
                .map_err(|error| Problem::other(format!("cannot read the key: {error}")))?;
            let key = Secret::new(&text).map_err(Problem::other)?;
            world.keys.set(provider, &key).map_err(Problem::other)?;
            Ok(writeln!(
                output,
                "The key for {} is in the system keychain.",
                provider.label()
            )?)
        }
        ["remove", name] => {
            let provider = provider(name)?;
            world.keys.remove(provider).map_err(Problem::other)?;
            Ok(writeln!(
                output,
                "There is no key for {} any more.",
                provider.label()
            )?)
        }
        _ => Err(Problem::usage("Use `ai key set` or `ai key remove`.")),
    }
}

pub fn effort(world: &World, level: &str, output: &mut impl Write) -> Result<(), Problem> {
    let mut settings = world.load()?;
    settings.effort = [Effort::Low, Effort::Medium, Effort::High]
        .into_iter()
        .find(|effort| effort.name() == level)
        .ok_or_else(|| Problem::usage("The effort is low, medium or high."))?;
    settings
        .save(world.settings_file()?)
        .map_err(Problem::other)?;
    Ok(writeln!(output, "Effort {level}")?)
}

/// Whether code tries the usual tactics before a model is asked.
pub fn tactics(world: &World, answer: &str, output: &mut impl Write) -> Result<(), Problem> {
    let mut settings = world.load()?;
    settings.tactics_first = match answer {
        "on" => true,
        "off" => false,
        _ => return Err(Problem::usage("Use `ai tactics on` or `ai tactics off`.")),
    };
    settings
        .save(world.settings_file()?)
        .map_err(Problem::other)?;
    Ok(writeln!(output, "Trying tactics first is {answer}")?)
}

/// What the assistant remembers, which is for the learner to read and to delete.
pub fn memory(world: &World, rest: &[&str], output: &mut impl Write) -> Result<(), Problem> {
    let path = world
        .memory
        .as_ref()
        .ok_or_else(|| Problem::other("there is no home folder to keep a memory in"))?;
    let memory = Memory::at(path);
    match rest {
        [] => {
            for known in memory.all() {
                writeln!(output, "{}\n{}\n", clean(&known.goal), clean(&known.proof))?;
            }
            Ok(writeln!(output, "Kept in {}", path.display())?)
        }
        ["forget"] => {
            memory.forget()?;
            Ok(writeln!(output, "Forgotten.")?)
        }
        _ => Err(Problem::usage("Use `ai memory` or `ai memory forget`.")),
    }
}
