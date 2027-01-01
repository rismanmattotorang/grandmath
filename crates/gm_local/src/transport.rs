//! Lets the assistant ask a model of this computer the way it asks a provider.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use gm_ai::{
    BEST_LOCAL, HttpCall, HttpReply, LocalFuture, LocalSettings, Transport, TransportError, Web,
};
use serde_json::{Value, json};

use crate::llama::Server;
use crate::worker::Options;
use crate::{
    Activity, Engine, Job, Launch, Local, LocalError, Machine, Model, Plan, Store, model, models,
    suited,
};

/// Requests to a provider go to the web, and those for Local AI stay here. The two ways share
/// nothing, so a local question can never leave the computer (`GM-LOC-2`).
pub struct Hybrid {
    local: Arc<LocalAi>,
    web: Result<Web, TransportError>,
}

impl Hybrid {
    pub fn new(local: Arc<LocalAi>) -> Self {
        Self {
            local,
            web: Web::new(),
        }
    }
}

impl Transport for Hybrid {
    fn send<'a>(
        &'a self,
        call: &'a HttpCall,
    ) -> LocalFuture<'a, Result<HttpReply, TransportError>> {
        if call.url == "local:" {
            return Box::pin(async { Ok(self.local.answer(&call.body).await) });
        }
        match &self.web {
            Ok(web) => web.send(call),
            Err(error) => {
                let error = error.clone();
                Box::pin(async move { Err(error) })
            }
        }
    }
}

/// llama.cpp at work, and when it was last asked.
struct Serving {
    server: Arc<Server>,
    used: Instant,
}

/// The models of this computer and the process that runs one of them. One for each app.
pub struct LocalAi {
    settings: LocalSettings,
    store: Option<Store>,
    machine: OnceLock<Machine>,
    process: Local,
    serving: Mutex<Option<Serving>>,
    /// Why llama.cpp is not used any more.
    gave_up: Mutex<Option<String>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl LocalAi {
    pub fn new(settings: LocalSettings, launch: Launch) -> Self {
        let store = match &settings.models {
            Some(folder) => Some(Store::new(folder)),
            None => Store::home(),
        };
        Self {
            settings,
            store,
            machine: OnceLock::new(),
            process: Local::new(launch),
            serving: Mutex::new(None),
            gave_up: Mutex::new(None),
        }
    }

    pub fn settings(&self) -> &LocalSettings {
        &self.settings
    }

    pub fn store(&self) -> Option<&Store> {
        self.store.as_ref()
    }

    /// The first call measures the memory and looks for a card, which takes a moment.
    pub fn machine(&self) -> &Machine {
        self.machine.get_or_init(|| {
            let named = self.settings.llama_server.as_deref();
            Machine::detect().with_llama(named, self.settings.run_on)
        })
    }

    /// What the learner should know: that the card could not be used, and why.
    pub fn notice(&self) -> Option<String> {
        lock(&self.gave_up).as_ref().map(|why| {
            format!("llama.cpp did not work, so the processor runs the model. It said: {why}")
        })
    }

    pub fn activity(&self) -> Activity {
        match lock(&self.serving).as_ref() {
            Some(serving) if serving.server.has_ended() => Activity::Off,
            Some(serving) if !serving.server.is_loaded() => Activity::Loading,
            // The map holds one, and each request another.
            Some(serving) if Arc::strong_count(&serving.server) > 1 => Activity::Reading,
            Some(_) => Activity::Ready,
            None => self.process.activity(),
        }
    }

    /// Gives the memory back at once.
    pub fn unload(&self) {
        *lock(&self.serving) = None;
        self.process.unload();
    }

    /// The model for a name of the settings: the best one that is here, or the named one.
    pub fn choose(&self, name: &str) -> Result<(&'static Model, Plan, PathBuf), String> {
        let store = self
            .store
            .as_ref()
            .ok_or("there is no folder to keep models in")?;
        let mut machine = self.machine().clone();
        if lock(&self.gave_up).is_some() {
            (machine.llama, machine.card) = (None, None);
        }
        let machine = &machine;
        let found = if name == BEST_LOCAL {
            // A slow model that is here still helps more than none.
            let slow = models()
                .iter()
                .filter(|model| model.job == Job::Assistant)
                .filter_map(|model| Some((model, model.fit(machine).plan()?)));
            suited(machine, Job::Assistant)
                .into_iter()
                .chain(slow)
                .find(|(model, _)| store.has(model))
                .ok_or("no model has been downloaded yet. The settings of the assistant offer one, and so does `grandmath-cli local get`")?
        } else {
            let model = model(name).ok_or_else(|| format!("there is no local model {name:?}"))?;
            if !store.has(model) {
                return Err(format!("{} has not been downloaded yet", model.name));
            }
            let plan = model
                .fit(machine)
                .plan()
                .ok_or_else(|| format!("{} does not fit this computer", model.name))?;
            (model, plan)
        };
        Ok((found.0, found.1, store.path(found.0)))
    }

    /// Gives the memory back when nobody has asked for a while.
    pub fn rest(&self) {
        let idle = Duration::from_secs(self.settings.unload_after * 60);
        self.process.unload_after(idle);
        let mut serving = lock(&self.serving);
        let old = serving.as_ref().is_some_and(|serving| {
            serving.used.elapsed() >= idle && Arc::strong_count(&serving.server) == 1
        });
        if old {
            *serving = None;
        }
    }

    /// Lets the model read what will probably be asked.
    pub fn prepare(&self, body: &Value) {
        // Only a head start. What is wrong shows when the learner asks.
        if let Ok((plan, options, body)) = self.request(body) {
            let _ = match plan.engine {
                Engine::Smiley => self.process.prepare(&options, body),
                Engine::Llama => self.server(&options, plan.on_card).map(drop),
            };
        }
    }

    /// llama.cpp with these options. One that ended or runs another model is replaced.
    fn server(&self, options: &Options, on_card: bool) -> Result<Arc<Server>, LocalError> {
        let mut serving = lock(&self.serving);
        if let Some(serving) = serving.as_mut()
            && serving.server.options() == options
            && !serving.server.has_ended()
        {
            serving.used = Instant::now();
            return Ok(serving.server.clone());
        }
        let program = self.machine().llama.as_ref().ok_or(LocalError::Ended)?;
        // The old one goes first: two models may not fit into memory.
        *serving = None;
        self.process.unload();
        let server = Arc::new(Server::start(
            self.process.launch(),
            program,
            options,
            on_card,
        )?);
        *serving = Some(Serving {
            server: server.clone(),
            used: Instant::now(),
        });
        Ok(server)
    }

    /// Asks the engine of the plan. The processor takes over when llama.cpp cannot start.
    pub async fn chat(&self, body: &Value) -> Result<Value, LocalError> {
        let (plan, options, asked) = self.request(body).map_err(LocalError::Failed)?;
        if plan.engine == Engine::Smiley {
            *lock(&self.serving) = None;
            return self.process.chat(&options, asked).await;
        }
        let answer = async {
            let server = self.server(&options, plan.on_card)?;
            server.ready().await?;
            let answer = server.chat(&asked).await;
            if let Some(serving) = lock(&self.serving).as_mut() {
                serving.used = Instant::now();
            }
            answer
        };
        match answer.await {
            Err(LocalError::Start(why)) => {
                *lock(&self.gave_up) = Some(why);
                *lock(&self.serving) = None;
                // The named model may be one that only llama.cpp runs.
                let (_, options, asked) = self
                    .request(body)
                    .or_else(|_| {
                        let mut body = body.clone();
                        body["model"] = BEST_LOCAL.into();
                        self.request(&body)
                    })
                    .map_err(LocalError::Failed)?;
                self.process.chat(&options, asked).await
            }
            answer => answer,
        }
    }

    fn request(&self, body: &Value) -> Result<(Plan, Options, Value), String> {
        let name = body["model"].as_str().unwrap_or(BEST_LOCAL);
        let (model, plan, path) = self.choose(name)?;
        let options = Options::of(path, model, plan, self.machine());
        let mut body = body.clone();
        body["model"] = model.id.clone().into();
        if !model.thinks {
            body["thinking_budget_tokens"] = 0.into();
        }
        body["temperature"] = json!(0.6);
        Ok((plan, options, body))
    }

    async fn answer(&self, body: &Value) -> HttpReply {
        let answer = match self.chat(body).await {
            Ok(reply) => Ok(reply),
            // The loop shortens the exchange when a reply was cut off.
            Err(LocalError::Failed(why)) if why.starts_with("context:") => Ok(json!({
                "choices": [{
                    "finish_reason": "length",
                    "message": { "role": "assistant", "content": "" },
                }],
            })),
            Err(error) => Err(error.to_string()),
        };
        let (status, body) = match answer {
            Ok(reply) => (200, reply),
            Err(why) => (400, json!({ "error": { "message": why } })),
        };
        HttpReply {
            status,
            retry_after: None,
            body: body.to_string(),
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// Stands in for llama-server. It wants the key, and answers through the tool.
    const PROGRAM: &str = r#"#!/usr/bin/env python3
import http.server, json, os, sys, threading
if "--version" in sys.argv:
    print("version: 0.6.0 (build 12000, commit abc)", file=sys.stderr); sys.exit()
if "--list-devices" in sys.argv:
    print("Available devices:\n  CUDA0: Test card (24564 MiB, 23000 MiB free)"); sys.exit()
if "BROKEN" == "yes":
    print("error: no memory left on the card", file=sys.stderr); sys.exit(1)
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *rest): pass
    def reply(self, status, body):
        self.send_response(status); self.end_headers(); self.wfile.write(json.dumps(body).encode())
    def do_GET(self): self.reply(200, {})
    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers["content-length"])))
        if self.headers["authorization"] != "Bearer " + os.environ["LLAMA_API_KEY"]:
            return self.reply(401, {"error": {"message": "no key"}})
        name = asked["tools"][-1]["function"]["name"]
        self.reply(200, {"choices": [{"finish_reason": "tool_calls", "message": {"tool_calls": [
            {"function": {"name": name, "arguments": "{\"said\": 1}"}}]}}]})
threading.Thread(target=lambda: (sys.stdin.read(), os._exit(0))).start()
port = int(sys.argv[sys.argv.index("--port") + 1])
http.server.HTTPServer(("127.0.0.1", port), Handler).serve_forever()
"#;

    #[expect(clippy::unwrap_used)]
    fn local(folder: &std::path::Path, broken: bool) -> LocalAi {
        let program = folder.join("llama-server");
        let text = if broken {
            PROGRAM.replace("BROKEN", "yes")
        } else {
            PROGRAM.to_owned()
        };
        std::fs::write(&program, text).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let settings = LocalSettings {
            models: Some(folder.to_path_buf()),
            llama_server: Some(program),
            run_on: gm_ai::RunOn::Card,
            ..LocalSettings::default()
        };
        let launch = Launch {
            program: "/bin/sh".into(),
            // Starts the program without the guard. Smiley Core is nowhere.
            arguments: ["-c", r#"shift; exec "$@""#, "sh"].map(Into::into).to_vec(),
        };
        let local = LocalAi::new(settings, launch);
        // Only its size is looked at.
        let bonsai = model("bonsai-27b").unwrap();
        let file = std::fs::File::create(local.store().unwrap().path(bonsai)).unwrap();
        file.set_len(bonsai.bytes).unwrap();
        local
    }

    fn question() -> Value {
        json!({
            "model": BEST_LOCAL,
            "messages": [{ "role": "user", "content": "Hello" }],
            "tools": [{ "type": "function", "function": { "name": "search" } }],
            "response_format": { "type": "json_schema", "json_schema": { "schema": { "type": "object" } } },
        })
    }

    #[tokio::test]
    async fn a_card_answers_through_llama_cpp() {
        let folder = tempfile::tempdir().unwrap();
        let local = local(folder.path(), false);
        let reply = local.answer(&question()).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        assert!(reply.body.contains(r#"{\"said\": 1}"#), "{}", reply.body);
        assert!(!reply.body.contains("give_answer"));
        assert_eq!(local.activity(), Activity::Ready);
        assert_eq!(local.notice(), None);
        local.unload();
        assert_eq!(local.activity(), Activity::Off);
    }

    #[tokio::test]
    async fn the_processor_takes_over_when_llama_cpp_fails() {
        let folder = tempfile::tempdir().unwrap();
        let local = local(folder.path(), true);
        let smiley = model("qwen3-1.7b").unwrap();
        let file = std::fs::File::create(local.store().unwrap().path(smiley)).unwrap();
        file.set_len(smiley.bytes).unwrap();
        // Smiley Core is asked then, and there is none in this test.
        assert_eq!(local.chat(&question()).await, Err(LocalError::Ended));
        assert!(
            local
                .notice()
                .unwrap()
                .contains("no memory left on the card")
        );
        assert_eq!(local.choose(BEST_LOCAL).unwrap().1.engine, Engine::Smiley);
    }
}
