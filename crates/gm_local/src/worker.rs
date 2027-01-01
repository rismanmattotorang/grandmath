//! The process that runs a model.
//!
//! It reads requests from standard input and writes events to standard output, one JSON
//! object per line. It opens no port, knows no key and writes no file (`GM-LOC-4`). When the
//! app ends, its input closes and it ends too.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use smiley_core::embed::Embedder;
use smiley_core::kv::KvPrec;
use smiley_core::model::{Model, keep};
use smiley_core::serve::{Emission, Engine, Finish, SlotCfg, SlotId};
use smiley_core::template::Template;

use crate::grammar::{CALL_CLOSES, CALL_OPENS, Grammar, Tool};
use crate::guide::{Form, Vocabulary};
use crate::prompt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub model: PathBuf,
    /// Threads that write, and threads that read a prompt.
    pub threads: usize,
    pub reading_threads: usize,
    /// Tokens of one conversation.
    pub context: usize,
    /// Requests served at the same time.
    pub slots: usize,
    /// Memory for conversations that may go on.
    pub keep_megabytes: usize,
    /// Turns texts into vectors instead of answering.
    pub embedding: bool,
}

impl Options {
    /// How a model runs on this computer.
    pub fn of(
        path: PathBuf,
        model: &crate::Model,
        plan: crate::Plan,
        machine: &crate::Machine,
    ) -> Self {
        Self {
            model: path,
            threads: machine.cores,
            reading_threads: machine.cores,
            context: usize::try_from(plan.context).unwrap_or(8_192),
            slots: 2,
            keep_megabytes: 512,
            embedding: model.job == crate::Job::Search,
        }
    }

    /// As arguments of the process, which [`Options::parse`] reads.
    pub fn arguments(&self) -> Vec<std::ffi::OsString> {
        let mut arguments = vec![self.model.clone().into_os_string()];
        let numbers = [
            self.threads,
            self.reading_threads,
            self.context,
            self.slots,
            self.keep_megabytes,
            usize::from(self.embedding),
        ];
        arguments.extend(numbers.map(|number| number.to_string().into()));
        arguments
    }

    pub fn parse(arguments: &[std::ffi::OsString]) -> Option<Self> {
        let (model, numbers) = arguments.split_first()?;
        let numbers: Option<Vec<usize>> = numbers
            .iter()
            .map(|number| number.to_str()?.parse().ok())
            .collect();
        let [
            threads,
            reading_threads,
            context,
            slots,
            keep_megabytes,
            embedding,
        ] = numbers?.try_into().ok()?;
        Some(Self {
            model: model.into(),
            threads,
            reading_threads,
            context,
            slots,
            keep_megabytes,
            embedding: embedding == 1,
        })
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Message {
    /// A request in the form of the OpenAI chat API.
    Chat {
        id: u64,
        body: Value,
    },
    /// Reads this request's prompt ahead, because it will probably be sent.
    Prepare {
        id: u64,
        body: Value,
    },
    Embed {
        id: u64,
        texts: Vec<String>,
    },
    Cancel {
        id: u64,
    },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Ready {
        name: String,
        context: usize,
        kernels: String,
    },
    /// The model cannot be used. The process ends after it.
    Unusable {
        why: String,
    },
    Wrote {
        id: u64,
        tokens: usize,
    },
    Done {
        id: u64,
        body: Value,
    },
    Embedded {
        id: u64,
        vectors: Vec<Vec<f32>>,
    },
    Failed {
        id: u64,
        why: String,
    },
}

/// A line that repeats itself this often will not stop.
const REPEATS: usize = 5;
const LONGEST_LOOP: usize = 80;

struct Writing {
    id: u64,
    tokens: Vec<u32>,
    text: String,
    broken: Arc<AtomicBool>,
}

/// Runs until `input` ends.
pub fn run(
    options: &Options,
    input: impl BufRead + Send + 'static,
    output: &mut impl Write,
) -> std::io::Result<()> {
    let model = match smiley_core::compatibility(&options.model)
        .and_then(|()| keep::open_with(&options.model, false))
    {
        Ok(model) => model,
        Err(why) => return tell(output, &Event::Unusable { why }),
    };
    let (send, messages) = mpsc::channel();
    std::thread::spawn(move || {
        for line in input.lines() {
            let Ok(line) = line else { return };
            if let Ok(message) = serde_json::from_str(&line)
                && send.send(message).is_err()
            {
                return;
            }
        }
    });
    let ahead = model.clone();
    std::thread::spawn(move || ahead.read_ahead());
    if options.embedding {
        embed(options, &model, &messages, output)
    } else {
        match Worker::new(options, model) {
            Ok(mut worker) => worker.run(&messages, output),
            Err(why) => tell(output, &Event::Unusable { why }),
        }
    }
}

fn tell(output: &mut impl Write, event: &Event) -> std::io::Result<()> {
    serde_json::to_writer(&mut *output, event)?;
    output.write_all(b"\n")?;
    output.flush()
}

fn ready(options: &Options, model: &Model) -> Event {
    Event::Ready {
        name: model.name().to_owned(),
        context: options.context.min(model.cfg.ctx_train),
        kernels: smiley_core::simd_name().to_owned(),
    }
}

fn embed(
    options: &Options,
    model: &Arc<Model>,
    messages: &mpsc::Receiver<Message>,
    output: &mut impl Write,
) -> std::io::Result<()> {
    let mut embedder = Embedder::new(model.clone(), options.reading_threads, options.context);
    tell(output, &ready(options, model))?;
    for message in messages {
        let Message::Embed { id, texts } = message else {
            continue;
        };
        let vectors: Result<Vec<_>, _> = texts
            .iter()
            .map(|text| embedder.embed(text).map(|made| made.vector))
            .collect();
        let event = match vectors {
            Ok(vectors) => Event::Embedded { id, vectors },
            Err(why) => Event::Failed { id, why },
        };
        tell(output, &event)?;
    }
    Ok(())
}

struct Worker {
    model: Arc<Model>,
    template: Template,
    vocabulary: Arc<Vocabulary>,
    ends: Vec<u32>,
    engine: Engine,
    greeting: Option<Event>,
    writing: HashMap<SlotId, Writing>,
    /// Requests that wait for a place.
    waiting: std::collections::VecDeque<(u64, Value, bool)>,
}

impl Worker {
    fn new(options: &Options, model: Arc<Model>) -> Result<Self, String> {
        let template = Template::detect(model.gguf())?;
        let ends = template.stop_ids(&model.tk);
        let mut engine = Engine::with_prefill_threads(
            model.clone(),
            options.threads.max(1),
            options.reading_threads.max(1),
            options.context,
            options.slots,
            KvPrec::F16,
            options.keep_megabytes << 20,
        );
        engine.turn_starts = model.tk.id_of(template.turn_start()).into_iter().collect();
        engine.speculate = true;
        Ok(Self {
            vocabulary: Arc::new(Vocabulary::new(&model.tk, model.cfg.n_vocab, ends.clone())),
            greeting: Some(ready(options, &model)),
            model,
            template,
            ends,
            engine,
            writing: HashMap::new(),
            waiting: std::collections::VecDeque::new(),
        })
    }

    fn run(
        &mut self,
        messages: &mpsc::Receiver<Message>,
        output: &mut impl Write,
    ) -> std::io::Result<()> {
        if let Some(greeting) = self.greeting.take() {
            tell(output, &greeting)?;
        }
        loop {
            // Waits only when there is nothing to do.
            let message = if self.engine.active() == 0 && self.waiting.is_empty() {
                match messages.recv() {
                    Ok(message) => Some(message),
                    Err(mpsc::RecvError) => return Ok(()),
                }
            } else {
                match messages.try_recv() {
                    Ok(message) => Some(message),
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                }
            };
            match message {
                Some(Message::Chat { id, body }) => self.waiting.push_back((id, body, false)),
                Some(Message::Prepare { id, body }) => self.waiting.push_back((id, body, true)),
                Some(Message::Cancel { id }) => self.cancel(id),
                Some(Message::Embed { id, .. }) => {
                    let why = "this model does not make vectors".to_owned();
                    tell(output, &Event::Failed { id, why })?;
                }
                None => {}
            }
            while self.engine.real_active() < self.engine.max_slots()
                && let Some((id, body, ahead)) = self.waiting.pop_front()
            {
                if let Err(why) = self.admit(id, &body, ahead) {
                    tell(output, &Event::Failed { id, why })?;
                }
            }
            for emission in self.engine.step() {
                self.wrote(emission, output)?;
            }
        }
    }

    fn cancel(&mut self, id: u64) {
        self.waiting.retain(|(waiting, ..)| *waiting != id);
        let slot = self.writing.iter().find(|(_, writing)| writing.id == id);
        if let Some(slot) = slot.map(|(slot, _)| *slot) {
            self.writing.remove(&slot);
            self.engine.cancel(slot);
        }
    }

    fn admit(&mut self, id: u64, body: &Value, ahead: bool) -> Result<(), String> {
        let number = |name: &str| body[name].as_u64().and_then(|it| usize::try_from(it).ok());
        let thinking = number("thinking_budget_tokens").unwrap_or(0);
        let prompt = prompt::write(&self.model.tk, self.template, body, thinking > 0)
            .map_err(|error| error.to_string())?;
        let room = self.engine.max_ctx().saturating_sub(prompt.len() + 1);
        let least = 64;
        if room < least {
            return Err(format!(
                "context: the request has {} tokens, and this model holds {} in all",
                prompt.len(),
                self.engine.max_ctx()
            ));
        }
        let guide = if ahead {
            None
        } else {
            self.form(body, thinking.min(room / 2))?
        };
        let settings = SlotCfg {
            temperature: decimal(body, "temperature", 0.0),
            top_p: decimal(body, "top_p", 0.95),
            top_k: number("top_k").unwrap_or(20),
            min_p: decimal(body, "min_p", 0.0),
            seed: body["seed"].as_u64().unwrap_or(1),
            max_tokens: number("max_tokens").unwrap_or(4_096).clamp(1, room),
            stop: self.ends.clone(),
            logprobs: false,
            shadow: ahead,
        };
        let slot = self
            .engine
            .admit(prompt, settings)
            .map_err(|(_, why)| why)?;
        if ahead {
            return Ok(());
        }
        let broken = Arc::new(AtomicBool::new(false));
        if let Some((grammar, thinking)) = guide {
            let form = Form::new(self.vocabulary.clone(), grammar, thinking, broken.clone());
            self.engine.guide(slot, Box::new(form));
        }
        self.writing.insert(
            slot,
            Writing {
                id,
                tokens: Vec::new(),
                text: String::new(),
                broken,
            },
        );
        Ok(())
    }

    /// What the reply must look like, if the request says it.
    fn form(&self, body: &Value, thinking: usize) -> Result<Option<(Grammar, usize)>, String> {
        let Some(answer) = body.pointer("/response_format/json_schema/schema") else {
            return Ok(None);
        };
        let tools: Vec<Tool<'_>> = body["tools"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|tool| {
                Some(Tool {
                    name: tool["function"]["name"].as_str()?,
                    input: &tool["function"]["parameters"],
                })
            })
            .collect();
        Grammar::of_reply(answer, &tools)
            .map(|grammar| Some((grammar, thinking)))
            .map_err(|error| error.to_string())
    }

    fn wrote(&mut self, emission: Emission, output: &mut impl Write) -> std::io::Result<()> {
        let Some(writing) = self.writing.get_mut(&emission.slot) else {
            return Ok(());
        };
        writing.tokens.push(emission.token);
        writing.text.push_str(&emission.text);
        let id = writing.id;
        let looping = emission.finish.is_none() && repeats(&writing.tokens);
        if looping {
            self.engine.cancel(emission.slot);
        } else if emission.finish.is_none() {
            // Often enough to show that it is alive.
            if writing.tokens.len() % 8 == 1 {
                let tokens = writing.tokens.len();
                tell(output, &Event::Wrote { id, tokens })?;
            }
            return Ok(());
        }
        let Some(writing) = self.writing.remove(&emission.slot) else {
            return Ok(());
        };
        let broken = writing.broken.load(Ordering::Relaxed);
        let ending = match &emission.finish {
            Some(Finish::Error(why)) => {
                let why = why.clone();
                return tell(output, &Event::Failed { id, why });
            }
            _ if looping => "loop",
            Some(Finish::Stop) if broken => "form",
            Some(Finish::Stop) => "stop",
            _ => "length",
        };
        let cost = emission.cost.unwrap_or_default();
        let body = reply(&writing, ending, &cost);
        tell(output, &Event::Done { id, body })
    }
}

fn decimal(body: &Value, name: &str, otherwise: f32) -> f32 {
    // Settings of the sampler need no more precision than this.
    #[expect(clippy::cast_possible_truncation)]
    body[name].as_f64().map_or(otherwise, |value| value as f32)
}

/// A reply in the form of the OpenAI chat API.
fn reply(writing: &Writing, ending: &str, cost: &smiley_core::serve::SlotCost) -> Value {
    let (thought, text) = match writing.text.split_once("</think>") {
        Some((thought, text)) => (Some(thought.trim()), text.trim()),
        None => (None, writing.text.trim()),
    };
    let call = text
        .strip_prefix(CALL_OPENS)
        .and_then(|text| serde_json::from_str::<Value>(text.strip_suffix(CALL_CLOSES)?).ok());
    let mut message = json!({ "role": "assistant", "content": text });
    let mut ending = ending;
    if let Some(call) = call {
        message["content"] = "".into();
        message["tool_calls"] = json!([{
            "id": format!("call_{}_{}", writing.id, writing.tokens.len()),
            "type": "function",
            "function": { "name": call["name"], "arguments": call["arguments"].to_string() },
        }]);
        if ending == "stop" {
            ending = "tool_calls";
        }
    }
    // The thought is shown in the record and is not sent back: it would fill the context.
    if let Some(thought) = thought {
        message["reasoning_content"] = thought.into();
    }
    let milliseconds = |seconds: f64| std::time::Duration::from_secs_f64(seconds).as_millis();
    json!({
        "choices": [{ "message": message, "finish_reason": ending }],
        "usage": {
            "prompt_tokens": cost.prompt_tokens,
            "prompt_tokens_details": { "cached_tokens": cost.prompt_tokens - cost.prefilled.min(cost.prompt_tokens) },
            "completion_tokens": writing.tokens.len(),
        },
        "timings": {
            "prompt_ms": u64::try_from(milliseconds(cost.prefill_s)).unwrap_or(u64::MAX),
            "predicted_ms": u64::try_from(milliseconds(cost.decode_s)).unwrap_or(u64::MAX),
        },
    })
}

/// Whether the end of a text is the same piece several times over.
fn repeats(tokens: &[u32]) -> bool {
    (1..=LONGEST_LOOP).any(|length| {
        // Short pieces such as spaces or zeros may repeat for a good reason.
        let times = REPEATS.max(48_usize.div_ceil(length));
        let Some(start) = tokens.len().checked_sub(length * times) else {
            return false;
        };
        let end = &tokens[start..];
        end[length..] == end[..end.len() - length]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_survive_the_way_to_the_process() {
        let options = Options {
            model: "a folder/model.gguf".into(),
            threads: 3,
            reading_threads: 4,
            context: 8_192,
            slots: 2,
            keep_megabytes: 512,
            embedding: false,
        };
        assert_eq!(Options::parse(&options.arguments()), Some(options));
    }

    #[test]
    fn a_loop_is_noticed_and_an_ordinary_list_is_not() {
        let text: Vec<u32> = (0..400).collect();
        assert!(!repeats(&text));
        let looping: Vec<u32> = text
            .iter()
            .copied()
            .chain((0..60).map(|i| i % 12))
            .collect();
        assert!(repeats(&looping));
        assert!(!repeats(&looping[..440]));
        assert!(!repeats(&[7; 40]) && repeats(&[7; 48]));
    }
}
