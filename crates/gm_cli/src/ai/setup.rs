//! Choosing a provider, agreeing to its notice and storing a key.

use std::io::{BufRead, Write};

use gm_ai::{Effort, ProviderId, Secret};

use super::options::Options;
use super::{Problem, World, clean};

/// Keys are short. A larger input is a file by mistake.
const LONGEST_KEY: usize = 4_096;

fn provider(name: &str) -> Result<ProviderId, Problem> {
    ProviderId::from_name(name).ok_or_else(|| {
        Problem::usage(format!(
            "{name:?} is not a provider. Use claude, openai or openrouter."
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
        let model = settings
            .models
            .get(&provider)
            .map_or("no model", |model| model);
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
        let line = format!("{mark} {:<11} {model}, {agreed}, {key}", provider.label());
        writeln!(output, "{}", clean(&line))?;
    }
    let limits = settings.limits;
    writeln!(
        output,
        "\nEffort {}. Each task may use {} attempts, {} output tokens, {} requests and {} minutes.",
        settings.effort.name(),
        limits.attempts,
        limits.output_tokens,
        limits.requests,
        limits.minutes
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
    match settings.model() {
        Some(model) => writeln!(output, "{} with {}", provider.label(), clean(model))?,
        None => writeln!(
            output,
            "{}. Choose a model too: grandmath-cli ai use {} <model>",
            provider.label(),
            provider.name()
        )?,
    }
    Ok(())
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
