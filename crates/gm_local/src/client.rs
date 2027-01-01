//! Starts the process that runs a model, and talks to it.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::oneshot;

use crate::worker::{Event, Message, Options};
use crate::{llama, worker};

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LocalError {
    #[error("the local model could not be started: {0}")]
    Start(String),
    #[error("the local model ended unexpectedly. Another try starts it again")]
    Ended,
    #[error("{0}")]
    Failed(String),
}

/// How to start the process: this program again, or another one in tests.
#[derive(Clone, Debug)]
pub struct Launch {
    pub program: PathBuf,
    pub arguments: Vec<OsString>,
}

/// The first argument that turns the app or the command line into the process of a model.
pub const ENGINE_COMMAND: &str = "local-engine";

impl Launch {
    /// Each program that uses this crate calls [`serve`] before anything else.
    pub fn this_program() -> std::io::Result<Self> {
        Ok(Self {
            program: std::env::current_exe()?,
            arguments: vec![ENGINE_COMMAND.into()],
        })
    }
}

/// The work of the process, if this program was started as one (`GM-LOC-4`).
pub fn serve(mut arguments: impl Iterator<Item = OsString>) -> Option<io::Result<()>> {
    if arguments.next()? != ENGINE_COMMAND {
        return None;
    }
    let arguments: Vec<OsString> = arguments.collect();
    Some(match arguments.split_first() {
        Some((first, rest)) if first == llama::GUARD => llama::guard(rest, io::stdin()),
        _ => match Options::parse(&arguments) {
            Some(options) => worker::run(&options, BufReader::new(io::stdin()), &mut io::stdout()),
            None => Err(io::ErrorKind::InvalidInput.into()),
        },
    })
}

/// What the learner can watch while a model works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Activity {
    #[default]
    Off,
    Loading,
    Ready,
    Reading,
    /// Tokens written so far.
    Writing(usize),
}

type Waiting = HashMap<u64, oneshot::Sender<Result<Event, LocalError>>>;

#[derive(Default)]
struct Shared {
    waiting: Waiting,
    activity: Activity,
    ended: bool,
}

struct Running {
    options: Options,
    child: Child,
    input: ChildStdin,
    shared: Arc<Mutex<Shared>>,
    used: Instant,
}

impl Drop for Running {
    fn drop(&mut self) {
        // It writes nothing that could be left half done.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Runs at most one model at a time, and starts it when it is first needed.
pub struct Local {
    launch: Launch,
    running: Mutex<Option<Running>>,
    next: AtomicU64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Local {
    pub fn new(launch: Launch) -> Self {
        Self {
            launch,
            running: Mutex::new(None),
            next: AtomicU64::new(1),
        }
    }

    pub(crate) fn launch(&self) -> &Launch {
        &self.launch
    }

    pub fn activity(&self) -> Activity {
        lock(&self.running)
            .as_ref()
            .map_or(Activity::Off, |running| {
                let shared = lock(&running.shared);
                if shared.ended {
                    Activity::Off
                } else {
                    shared.activity
                }
            })
    }

    /// Ends the process, which gives its memory back.
    pub fn unload(&self) {
        *lock(&self.running) = None;
    }

    /// Ends the process if nobody has asked it for so long.
    pub fn unload_after(&self, idle: Duration) {
        let mut running = lock(&self.running);
        let old = running.as_ref().is_some_and(|running| {
            running.used.elapsed() >= idle && lock(&running.shared).waiting.is_empty()
        });
        if old {
            *running = None;
        }
    }

    /// Answers a request in the form of the OpenAI chat API. Dropping the future stops the
    /// model from writing on.
    pub async fn chat(&self, options: &Options, body: Value) -> Result<Value, LocalError> {
        match self.ask(options, |id| Message::Chat { id, body }).await? {
            Event::Done { body, .. } => Ok(body),
            _ => Err(LocalError::Ended),
        }
    }

    /// Lets the model read what will probably be asked, so that the answer comes sooner.
    pub fn prepare(&self, options: &Options, body: Value) -> Result<(), LocalError> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let mut running = lock(&self.running);
        let running = self.started(&mut running, options)?;
        say(running, &Message::Prepare { id, body })
    }

    pub async fn embed(
        &self,
        options: &Options,
        texts: Vec<String>,
    ) -> Result<Vec<Vec<f32>>, LocalError> {
        match self.ask(options, |id| Message::Embed { id, texts }).await? {
            Event::Embedded { vectors, .. } => Ok(vectors),
            _ => Err(LocalError::Ended),
        }
    }

    async fn ask(
        &self,
        options: &Options,
        message: impl FnOnce(u64) -> Message,
    ) -> Result<Event, LocalError> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (send, answer) = oneshot::channel();
        {
            let mut running = lock(&self.running);
            let running = self.started(&mut running, options)?;
            running.used = Instant::now();
            lock(&running.shared).waiting.insert(id, send);
            if let Err(error) = say(running, &message(id)) {
                lock(&running.shared).waiting.remove(&id);
                return Err(error);
            }
        }
        let asked = Asked { local: self, id };
        let result = answer.await.unwrap_or(Err(LocalError::Ended));
        drop(asked);
        result
    }

    /// The process for these options. One that ended or runs another model is replaced.
    fn started<'a>(
        &self,
        running: &'a mut Option<Running>,
        options: &Options,
    ) -> Result<&'a mut Running, LocalError> {
        let usable = running
            .as_ref()
            .is_some_and(|it| it.options == *options && !lock(&it.shared).ended);
        if !usable {
            // The old one goes first: two models may not fit into memory.
            *running = None;
            *running = Some(self.start(options)?);
        }
        running.as_mut().ok_or(LocalError::Ended)
    }

    fn start(&self, options: &Options) -> Result<Running, LocalError> {
        let failed = |error: std::io::Error| LocalError::Start(error.to_string());
        let mut command = Command::new(&self.launch.program);
        command
            .args(&self.launch.arguments)
            .args(options.arguments())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = command.spawn().map_err(failed)?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(LocalError::Ended);
        };
        let shared = Arc::new(Mutex::new(Shared {
            activity: Activity::Loading,
            ..Shared::default()
        }));
        let told = shared.clone();
        std::thread::spawn(move || listen(BufReader::new(output), &told));
        Ok(Running {
            options: options.clone(),
            child,
            input,
            shared,
            used: Instant::now(),
        })
    }
}

fn say(running: &mut Running, message: &Message) -> Result<(), LocalError> {
    let mut line = serde_json::to_vec(message).map_err(|_| LocalError::Ended)?;
    line.push(b'\n');
    let sent = running.input.write_all(&line);
    sent.and_then(|()| running.input.flush())
        .map_err(|_| LocalError::Ended)
}

fn listen(output: impl BufRead, shared: &Mutex<Shared>) {
    let mut end = LocalError::Ended;
    for line in output.lines() {
        let Ok(line) = line else { break };
        let Ok(event) = serde_json::from_str::<Event>(&line) else {
            continue;
        };
        let mut shared = lock(shared);
        match event {
            Event::Ready { .. } => {
                shared.activity = if shared.waiting.is_empty() {
                    Activity::Ready
                } else {
                    Activity::Reading
                };
            }
            Event::Unusable { why } => {
                end = LocalError::Start(why);
                break;
            }
            Event::Wrote { tokens, .. } => shared.activity = Activity::Writing(tokens),
            Event::Failed { id, why } => {
                answer(&mut shared, id, Err(LocalError::Failed(why)));
            }
            Event::Done { id, .. } | Event::Embedded { id, .. } => {
                answer(&mut shared, id, Ok(event));
            }
        }
    }
    let mut shared = lock(shared);
    shared.ended = true;
    for (_, waiting) in shared.waiting.drain() {
        // Nobody waits any more when this fails.
        let _ = waiting.send(Err(end.clone()));
    }
}

fn answer(shared: &mut Shared, id: u64, result: Result<Event, LocalError>) {
    if let Some(waiting) = shared.waiting.remove(&id) {
        let _ = waiting.send(result);
    }
    if shared.waiting.is_empty() {
        shared.activity = Activity::Ready;
    }
}

/// A request on its way. When it is dropped early, the model is told to stop.
struct Asked<'a> {
    local: &'a Local,
    id: u64,
}

impl Drop for Asked<'_> {
    fn drop(&mut self) {
        let mut running = lock(&self.local.running);
        if let Some(running) = running.as_mut() {
            running.used = Instant::now();
            let given_up = {
                let mut shared = lock(&running.shared);
                let given_up = shared.waiting.remove(&self.id).is_some();
                if given_up && shared.waiting.is_empty() && shared.activity != Activity::Loading {
                    shared.activity = Activity::Ready;
                }
                given_up
            };
            if given_up {
                // A process that has ended needs no stop.
                let _ = say(running, &Message::Cancel { id: self.id });
            }
        }
    }
}
