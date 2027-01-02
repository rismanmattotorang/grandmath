//! The assistant on the command line: `ai …` and `mcp`.

mod ask;
mod eval;
mod options;
mod setup;
#[cfg(test)]
mod tests;

use std::fmt::{self, Display};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gm_ai::library::{Folder, Library};
use gm_ai::{
    Assistant, Desk, Ending, Event, KeyStore, Memory, Settings, StartError, SystemKeys, Transport,
    block_on, mcp,
};
use gm_author::Provenance;
use gm_desk::{Indexed, Templates, Tracer};
use gm_index::IndexError;
use gm_local::{Hybrid, Launch, LocalAi};
use gm_verify::{Lean, Limits, Project, Sandbox};

use options::Options;

const USAGE: &str = "\
Set up:
  ai status                          provider, model, key and limits
  ai use <provider> [<model>]        local, claude, openai, deepseek or openrouter
  ai models [<provider>]             those that are good at mathematics
  ai accept <provider>               show what will be sent, and agree with --yes
  ai key set <provider>              read a key from standard input into the system keychain
  ai key remove <provider>
  ai effort low|medium|high
  ai tactics on|off                  whether Lean's own tactics are tried before a model is asked
  ai memory [forget]                 the accepted proofs that are remembered on this computer

Ask:
  ai ask <question>                  anything about mathematics, Lean or the library  [--about <declaration>]
                                     [--talk <file>] keeps the conversation, for the next question
  ai explain <declaration>           --level new|familiar|expert  --question <words>
  ai explain --error <message> --file <file.lean>
  ai find <words>                    --file <file.lean> [--sorry <number>]
  ai draw <words> [<declaration>]    a scene from a storyboard  [--write <new scene.json>]
                                     [--story <new file>] [--change <storyboard.json>]
                                     [--run] lets Lean run the library's functions
  ai finish <file.lean>              [--sorry <number>] [--wish <words>] [--write <new file>]
  ai long <file.lean> --plan <file>  the same for a long proof; run it again to go on
                                     [--sorry <number>] [--tokens <number>] [--write <new file>]
  ai guess <statement>               [--with <definitions.lean>]
  ai state <words>                   [--with <definitions.lean>]
  ai specify <file.rs> <file.lean> <function> <words>
  ai claim <declaration>
  ai changes <older folder>
  ai hint <exercise.json>            [--attempt <file.lean>] [--say <words>] [--after <hints seen>]
  ai explain-back <topic>            --points <file, one on each line> --file <explanation>
  ai path <goal>                     [--known <words>]
  ai eval <folder>                   run the task set; costs money   [--only <kind>] [--write <file>]
                                     [--first <number of each kind>] [--model-only]

Every question takes --in <folder> for the library (the current folder otherwise) and --json.
No command changes a file of yours, except the one of --talk. --write only ever creates a new file.";

/// Makes the way to the models of the settings.
pub type Connect = dyn Fn(&Settings) -> Result<Arc<dyn Transport>, String>;

/// Everything outside of this program that the commands touch, so that tests can replace it.
pub struct World {
    pub settings: Option<PathBuf>,
    pub records: Option<PathBuf>,
    pub memory: Option<PathBuf>,
    pub keys: Box<dyn KeyStore>,
    pub transport: Box<Connect>,
}

impl World {
    /// The same folder as the desktop app, so that both share their settings.
    pub fn real() -> Self {
        let folder = if cfg!(target_os = "windows") {
            std::env::var_os("APPDATA").map(|folder| PathBuf::from(folder).join("GrandMath"))
        } else {
            let configured = std::env::var_os("XDG_CONFIG_HOME")
                .filter(|folder| !folder.is_empty() && cfg!(not(target_os = "macos")))
                .map(PathBuf::from);
            configured
                .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))
                .map(|folder| folder.join("grandmath"))
        };
        Self {
            settings: folder.as_ref().map(|folder| folder.join("ai.json")),
            records: folder.as_ref().map(|folder| folder.join("ai-records")),
            memory: folder.map(|folder| folder.join("accepted-proofs.jsonl")),
            keys: Box::new(SystemKeys),
            transport: Box::new(|settings| {
                let launch = Launch::this_program().map_err(|error| error.to_string())?;
                let local = Arc::new(LocalAi::new(settings.local.clone(), launch));
                Ok(Arc::new(Hybrid::new(local)))
            }),
        }
    }

    fn settings_file(&self) -> Result<&Path, Problem> {
        self.settings
            .as_deref()
            .ok_or_else(|| Problem::other("there is no home folder to keep settings in"))
    }

    pub fn load(&self) -> Result<Settings, Problem> {
        Settings::load(self.settings_file()?).map_err(Problem::other)
    }

    /// The assistant as a learner has it, with what it remembers.
    fn assistant(&self, settings: &Settings) -> Result<Assistant, Problem> {
        let assistant = self.fresh_assistant(settings)?;
        Ok(match &self.memory {
            Some(memory) => assistant.with_memory(Memory::at(memory)),
            None => assistant,
        })
    }

    fn fresh_assistant(&self, settings: &Settings) -> Result<Assistant, Problem> {
        let transport = (self.transport)(settings).map_err(Problem::other)?;
        Assistant::ready(
            settings,
            self.keys.as_ref(),
            transport,
            self.records.clone(),
        )
        .map_err(Problem::Start)
    }
}

pub enum Problem {
    Usage(String),
    Start(StartError),
    Ended(Ending),
    Write(io::Error),
    Other(String),
}

impl Problem {
    fn usage(why: impl Into<String>) -> Self {
        Self::Usage(why.into())
    }

    fn other(why: impl Display) -> Self {
        Self::Other(why.to_string())
    }
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        Self::Write(error)
    }
}

impl Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(why) => write!(formatter, "{why}\n\n{USAGE}"),
            Self::Start(error) => {
                write!(formatter, "{error}")?;
                match error {
                    StartError::NoticeNotAccepted(notice) => write!(
                        formatter,
                        "\nRun: grandmath-cli ai accept {}",
                        notice.provider.name()
                    ),
                    StartError::NoKey(provider) => write!(
                        formatter,
                        "\nRun: grandmath-cli ai key set {}",
                        provider.name()
                    ),
                    StartError::NoModel(provider) => write!(
                        formatter,
                        "\nRun: grandmath-cli ai use {} <model>",
                        provider.name()
                    ),
                    StartError::Key(_) => Ok(()),
                }
            }
            Self::Ended(ending) => formatter.write_str(&clean(&ending.why)),
            Self::Write(error) => write!(formatter, "cannot write the result: {error}"),
            Self::Other(why) => formatter.write_str(&clean(why)),
        }
    }
}

pub fn run(arguments: &[&str], world: &World, output: &mut impl Write) -> Result<(), Problem> {
    run_with(arguments, world, &mut io::stdin().lock(), output)
}

fn run_with(
    arguments: &[&str],
    world: &World,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<(), Problem> {
    match arguments {
        ["ai"] | ["ai", "help" | "--help" | "-h"] => Ok(writeln!(output, "{USAGE}")?),
        ["mcp", rest @ ..] => {
            let mut options = Options::parse(rest)?;
            let folder = options.folder();
            options.done()?;
            let (desk, missing) = desk(&folder, None)?;
            if let Some(missing) = missing {
                eprintln!("{missing}");
            }
            Ok(mcp::serve(&desk, input, output)?)
        }
        ["ai", "status"] => setup::status(world, output),
        ["ai", "use", rest @ ..] => setup::choose(world, rest, output),
        ["ai", "models", rest @ ..] => setup::models(rest, output),
        ["ai", "accept", rest @ ..] => setup::accept(world, rest, output),
        ["ai", "key", rest @ ..] => setup::key(world, rest, input, output),
        ["ai", "effort", level] => setup::effort(world, level, output),
        ["ai", "tactics", answer] => setup::tactics(world, answer, output),
        ["ai", "memory", rest @ ..] => setup::memory(world, rest, output),
        ["ai", "eval", rest @ ..] => eval::run(world, Options::parse(rest)?, output),
        ["ai", case, rest @ ..] => ask::run(world, case, Options::parse(rest)?, output),
        _ => Err(Problem::usage("This command is not known.")),
    }
}

/// The library, the templates and Lean for a folder. Lean is missing when there is no
/// toolchain or no sandbox; the second value then says why.
fn desk(folder: &Path, tracer: Option<Tracer>) -> Result<(Desk, Option<String>), Problem> {
    let unreadable =
        |error: &dyn Display| Problem::other(format!("cannot read {}: {error}", folder.display()));
    let root = folder.canonicalize().map_err(|error| unreadable(&error))?;
    let from = Provenance {
        repo: root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned()),
        ..Provenance::default()
    };
    let (library, templates): (Arc<dyn Library>, Templates) = match Indexed::read(&root, from) {
        Ok(indexed) => {
            let indexed = Arc::new(indexed);
            (indexed.clone(), Templates::new(Some(indexed), tracer))
        }
        // Lessons can be drawn, and words explained, without a library.
        Err(IndexError::Empty(_)) => {
            let empty = Folder::read(&root).map_err(|error| unreadable(&error))?;
            (Arc::new(empty), Templates::default())
        }
        Err(error) => return Err(Problem::other(error)),
    };
    let lean = match Project::open(folder) {
        Ok(project) => lean(project),
        Err(error) => Err(error.to_string()),
    };
    let (lean, missing) = match lean {
        Ok(lean) => (Some(Arc::new(lean) as Arc<dyn gm_ai::Checker>), None),
        Err(why) => (None, Some(format!("Lean is not available: {why}"))),
    };
    let desk = Desk {
        library,
        lean,
        author: Some(Arc::new(templates)),
    };
    Ok((desk, missing))
}

fn lean(project: Project) -> Result<Lean, String> {
    let sandbox = block_on(Sandbox::detect())
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    Ok(Lean::new(project, sandbox, Limits::default()))
}

/// Model and repository text must not steer the terminal.
fn clean(text: &str) -> String {
    text.chars()
        .filter(|character| matches!(character, '\n' | '\t') || !character.is_control())
        .collect()
}

/// What happens, on standard error, so that standard output holds only the result.
fn tell(event: &Event) {
    let line = match event {
        Event::Asking { request } => format!("asking ({request})"),
        Event::Replied { used, served_by } => {
            let by = served_by
                .as_ref()
                .map(|name| format!(", answered by {name}"))
                .unwrap_or_default();
            format!("replied; {}{by}", spent(*used))
        }
        Event::Waiting { seconds } => format!("the provider is busy; waiting {seconds} s"),
        Event::Tool { name, input } => format!("{name} {input}"),
        Event::ToolDone { name, failed: true } => format!("{name} did not work"),
        Event::ToolDone { .. } => return,
        Event::SentBack { why } => format!("not accepted: {why}"),
        Event::Note { text } => text.clone(),
    };
    let line = clean(line.lines().next().unwrap_or_default());
    eprintln!("· {}", line.chars().take(160).collect::<String>());
}

fn spent(used: gm_ai::Usage) -> String {
    let input = used.input + used.cache_read + used.cache_write;
    let tokens = format!("{input} tokens in, {} out", used.output);
    match used.cost_micros {
        Some(0) => tokens,
        Some(micros) => format!("{tokens}, about {}", dollars(micros)),
        None => format!("{tokens}, price not known"),
    }
}

fn dollars(micros: u64) -> String {
    format!("${}.{:04}", micros / 1_000_000, micros % 1_000_000 / 100)
}
