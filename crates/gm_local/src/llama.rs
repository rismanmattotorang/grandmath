//! The second engine: `llama-server` of llama.cpp, a program that the learner installs. It
//! runs newer models, and it runs them on graphics cards of NVIDIA, AMD and Apple
//! (`GM-LOC-12`).
//!
//! It listens on a port of this computer only, and answers nobody without a key that is made
//! for each start and given to it through its environment, where other users cannot read it.

use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Read};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::worker::Options;
use crate::{Card, Launch, LocalError};

/// Reading a large model from a slow disk takes this long at most.
const START: Duration = Duration::from_secs(300);
/// The tool that carries the answer. llama.cpp cannot hold a reply to a schema and offer tools
/// at the same time, but it can hold the input of a tool to one.
const ANSWER: &str = "give_answer";
/// How much of what the program said is kept, to explain why it did not start.
const KEPT_LINES: usize = 20;

/// The program, as far as it is known without running a model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    /// Newer models need a newer one, and an older one may answer with nonsense.
    pub build: u32,
}

impl Program {
    /// The named program, or the one on the search path, with the largest card it can use.
    pub fn find(named: Option<&Path>) -> Option<(Self, Option<Card>)> {
        let name = format!("llama-server{}", std::env::consts::EXE_SUFFIX);
        let path = match named {
            Some(path) => path.to_path_buf(),
            None => usual_folders()
                .into_iter()
                .map(|folder| folder.join(&name))
                .find(|path| path.is_file())?,
        };
        let build = build(&said(&path, "--version")?)?;
        let card = said(&path, "--list-devices")
            .into_iter()
            .flat_map(|said| cards(&said))
            .max_by_key(|card| card.memory);
        Some((Self { path, build }, card))
    }
}

/// The search path, and where Homebrew puts programs, which an app on a Mac does not see.
fn usual_folders() -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = std::env::split_paths(&path)
        // A relative folder would be searched wherever the app happens to stand.
        .filter(|folder| folder.is_absolute())
        .collect();
    if cfg!(target_os = "macos") {
        folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    folders
}

fn said(program: &Path, argument: &str) -> Option<String> {
    let output = Command::new(program)
        .arg(argument)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text += &String::from_utf8_lossy(&output.stderr);
    Some(text)
}

/// From `version: 0.6.0 (build 11556, commit …)`, or the older `version: 7000 (…)`.
fn build(said: &str) -> Option<u32> {
    let version = said.split("version:").nth(1)?;
    let number = |text: &str| -> Option<u32> {
        let digits: String = text
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    };
    match version.split_once("(build ") {
        Some((_, rest)) => number(rest),
        None => number(version),
    }
}

/// From lines such as `CUDA0: NVIDIA GeForce RTX 4090 (24564 MiB, 23000 MiB free)`.
fn cards(said: &str) -> Vec<Card> {
    said.lines()
        .filter_map(|line| {
            let (device, rest) = line.trim().split_once(": ")?;
            // Helpers of the processor are listed as well.
            if !device.ends_with(|end: char| end.is_ascii_digit())
                || ["BLAS", "CPU", "RPC"]
                    .iter()
                    .any(|no| device.starts_with(no))
            {
                return None;
            }
            let (name, memory) = rest.rsplit_once(" (")?;
            let (all, _) = memory.split_once(" MiB")?;
            Some(Card {
                name: name.to_owned(),
                memory: all.parse::<u64>().ok()? << 20,
            })
        })
        .collect()
}

/// The first argument of the process that looks after llama.cpp.
pub(crate) const GUARD: &str = "guard";

/// Runs a program until it ends or the input closes, which it does when the app ends, even
/// after a crash. llama.cpp would go on alone and keep the memory of the card.
pub(crate) fn guard(
    arguments: &[OsString],
    mut input: impl Read + Send + 'static,
) -> io::Result<()> {
    let (program, arguments) = arguments.split_first().ok_or(io::ErrorKind::InvalidInput)?;
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .spawn()?;
    let closed = Arc::new(AtomicBool::new(false));
    let seen = closed.clone();
    std::thread::spawn(move || {
        // However the input ends, nobody is there any more.
        let _ = io::copy(&mut input, &mut io::sink());
        seen.store(true, Ordering::Relaxed);
    });
    while child.try_wait()?.is_none() {
        if closed.load(Ordering::Relaxed) {
            child.kill()?;
            child.wait()?;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// The program at work with one model.
pub struct Server {
    options: Options,
    /// The guard, and the input that keeps it waiting.
    child: Mutex<Child>,
    input: Option<ChildStdin>,
    address: String,
    key: String,
    client: reqwest::Client,
    last_words: Arc<Mutex<Vec<String>>>,
    loaded: AtomicBool,
}

impl Drop for Server {
    fn drop(&mut self) {
        let child = self.child.get_mut().unwrap_or_else(PoisonError::into_inner);
        // The guard ends llama.cpp when its input closes, and then itself.
        self.input = None;
        let start = Instant::now();
        while matches!(child.try_wait(), Ok(None)) {
            if start.elapsed() > Duration::from_secs(3) {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Server {
    pub fn options(&self) -> &Options {
        &self.options
    }

    /// Starts the program. It is not ready before [`Self::ready`] says so.
    pub fn start(
        launch: &Launch,
        program: &Program,
        options: &Options,
        on_card: bool,
    ) -> Result<Self, LocalError> {
        let failed = |error: std::io::Error| LocalError::Start(error.to_string());
        // Free at this moment. Should somebody else take it first, the start fails and the
        // next question tries again.
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .map_err(failed)?
            .port();
        let key = fresh_key();
        let device: &[&str] = if on_card {
            &["--n-gpu-layers", "all"]
        } else {
            &["--device", "none"]
        };
        let mut child = Command::new(&launch.program)
            .args(&launch.arguments)
            .arg(GUARD)
            .arg(&program.path)
            .arg("--model")
            .arg(&options.model)
            .args(["--host", "127.0.0.1", "--port"])
            .arg(port.to_string())
            .arg("--ctx-size")
            .arg(options.context.to_string())
            .arg("--threads")
            .arg(options.threads.to_string())
            .args(["--parallel", "1", "--offline", "--no-webui"])
            .args(device)
            .env("LLAMA_API_KEY", &key)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        let last_words = Arc::new(Mutex::new(Vec::new()));
        if let Some(said) = child.stderr.take() {
            let kept = last_words.clone();
            std::thread::spawn(move || listen(said, &kept));
        }
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| LocalError::Start(error.to_string()))?;
        Ok(Self {
            options: options.clone(),
            input: child.stdin.take(),
            child: Mutex::new(child),
            address: format!("http://127.0.0.1:{port}"),
            key,
            client,
            last_words,
            loaded: AtomicBool::new(false),
        })
    }

    pub fn has_ended(&self) -> bool {
        let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
        !matches!(child.try_wait(), Ok(None))
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded.load(Ordering::Relaxed)
    }

    /// Waits until the model is in memory.
    pub async fn ready(&self) -> Result<(), LocalError> {
        let start = Instant::now();
        let health = format!("{}/health", self.address);
        loop {
            if let Ok(reply) = self.client.get(&health).send().await
                && reply.status().is_success()
            {
                self.loaded.store(true, Ordering::Relaxed);
                return Ok(());
            }
            if self.has_ended() || start.elapsed() > START {
                return Err(LocalError::Start(self.why()));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Its last complaint.
    fn why(&self) -> String {
        let said = self
            .last_words
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let complaint = said
            .iter()
            .rev()
            .find(|line| line.to_lowercase().contains("error"));
        let last = complaint.or(said.last());
        last.map_or_else(|| "llama-server ended".to_owned(), Clone::clone)
    }

    /// Answers a request in the form that Smiley Core takes. Dropping the future closes the
    /// connection, which stops the model.
    pub async fn chat(&self, body: &Value) -> Result<Value, LocalError> {
        let (body, by_tool) = asked(body);
        let sent = self
            .client
            .post(format!("{}/v1/chat/completions", self.address))
            .bearer_auth(&self.key)
            .header("content-type", "application/json")
            .body(body.to_string())
            .send()
            .await;
        let text = match sent {
            Ok(reply) => reply.text().await,
            Err(error) => Err(error),
        };
        let Ok(text) = text else {
            return Err(LocalError::Ended);
        };
        let mut reply: Value = serde_json::from_str(&text).map_err(|_| LocalError::Ended)?;
        if let Some(error) = reply.get("error") {
            let why = error["message"].as_str().unwrap_or("it gave no reason");
            let too_long = error["type"] == "exceed_context_size_error";
            let mark = if too_long { "context: " } else { "" };
            return Err(LocalError::Failed(format!("{mark}{why}")));
        }
        if by_tool {
            answered(&mut reply);
        }
        Ok(reply)
    }
}

fn listen(said: impl Read, kept: &Mutex<Vec<String>>) {
    for line in BufReader::new(said).lines() {
        let Ok(line) = line else { break };
        let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() == KEPT_LINES {
            kept.remove(0);
        }
        kept.push(line.chars().take(300).collect());
    }
}

/// Nobody can guess it: the standard library seeds its hashing from the system.
fn fresh_key() -> String {
    use std::hash::{BuildHasher, RandomState};
    let mut hash = Sha256::new();
    for round in 0..8_u8 {
        hash.update(RandomState::new().hash_one(round).to_le_bytes());
    }
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Turns the schema of the answer into a tool when there are other tools.
fn asked(body: &Value) -> (Value, bool) {
    let mut body = body.clone();
    body["cache_prompt"] = true.into();
    body["top_p"] = json!(0.95);
    body["min_p"] = json!(0.0);
    let thinks = body["thinking_budget_tokens"].as_u64() != Some(0);
    body["chat_template_kwargs"] = json!({ "enable_thinking": thinks });
    let schema = body.pointer("/response_format/json_schema/schema").cloned();
    if let Some(tools) = body.get_mut("tools").and_then(Value::as_array_mut)
        && let Some(schema) = schema
    {
        tools.push(json!({ "type": "function", "function": {
            "name": ANSWER,
            "description": "Gives your final answer. Call it once you are done.",
            "parameters": schema,
        } }));
        if let Some(fields) = body.as_object_mut() {
            fields.remove("response_format");
        }
        body["tool_choice"] = "required".into();
        body["parallel_tool_calls"] = false.into();
        return (body, true);
    }
    (body, false)
}

/// Turns the call that carries the answer back into an answer.
fn answered(reply: &mut Value) {
    let Some(choice) = reply.pointer_mut("/choices/0") else {
        return;
    };
    let answer = choice
        .pointer("/message/tool_calls")
        .and_then(Value::as_array)
        .and_then(|calls| {
            calls.iter().find(|call| {
                call.pointer("/function/name")
                    .is_some_and(|name| name == ANSWER)
            })
        })
        .and_then(|call| call.pointer("/function/arguments"))
        .cloned();
    if let Some(answer) = answer {
        // A reply that was cut off stays one.
        if choice["finish_reason"] != "length" {
            choice["finish_reason"] = "stop".into();
        }
        choice["message"]["content"] = answer;
        if let Some(message) = choice["message"].as_object_mut() {
            message.remove("tool_calls");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_says_its_build_and_its_cards() {
        assert_eq!(
            build("version: 0.6.0-dev (build 11556, commit a9d27ac69)\nbuilt with"),
            Some(11_556)
        );
        assert_eq!(build("version: 7020 (abc)"), Some(7_020));
        assert_eq!(build("something else"), None);
        let said = "Available devices:\n  CUDA0: NVIDIA GeForce RTX 4090 (24564 MiB, 23000 MiB free)\n  Vulkan1: AMD Radeon RX 7900 (RADV) (16368 MiB, 16000 MiB free)\n  BLAS0: Accelerate (0 MiB, 0 MiB free)\n";
        let cards = cards(said);
        assert_eq!(cards.len(), 2);
        assert_eq!(
            (cards[0].name.as_str(), cards[0].memory),
            ("NVIDIA GeForce RTX 4090", 24_564 << 20)
        );
        assert_eq!(cards[1].name, "AMD Radeon RX 7900 (RADV)");
        assert!(super::cards("Available devices:\n  (none)\n").is_empty());
    }

    #[test]
    fn an_answer_goes_through_a_tool_only_beside_other_tools() {
        let schema = json!({ "type": "object" });
        let format = json!({ "type": "json_schema", "json_schema": { "schema": schema } });
        let (plain, by_tool) = asked(&json!({ "response_format": format }));
        assert!(!by_tool && plain.get("response_format").is_some());
        let (body, by_tool) = asked(&json!({ "response_format": format, "tools": [{}] }));
        assert!(by_tool && body.get("response_format").is_none());
        assert_eq!(body["tools"][1]["function"]["parameters"], schema);

        let call = |name: &str| {
            json!({ "choices": [{ "finish_reason": "tool_calls", "message": {
            "content": "", "tool_calls": [{ "function": { "name": name, "arguments": "{\"a\":1}" } }] } }] })
        };
        let mut reply = call(ANSWER);
        answered(&mut reply);
        assert_eq!(reply["choices"][0]["finish_reason"], "stop");
        assert_eq!(reply["choices"][0]["message"]["content"], "{\"a\":1}");
        let mut other = call("search_library");
        answered(&mut other);
        assert_eq!(other, call("search_library"));
    }

    #[test]
    fn keys_differ() {
        assert_eq!(fresh_key().len(), 64);
        assert_ne!(fresh_key(), fresh_key());
    }
}
