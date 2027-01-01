//! Lets the assistant ask a model of this computer the way it asks a provider.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gm_ai::{
    BEST_LOCAL, HttpCall, HttpReply, LocalFuture, LocalSettings, Transport, TransportError, Web,
};
use serde_json::{Value, json};

use crate::worker::Options;
use crate::{Job, Launch, Local, LocalError, Machine, Model, Plan, Store, model, suited};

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

/// The models of this computer and the process that runs one of them. One for each app.
pub struct LocalAi {
    settings: LocalSettings,
    store: Option<Store>,
    machine: OnceLock<Machine>,
    process: Local,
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
        }
    }

    pub fn settings(&self) -> &LocalSettings {
        &self.settings
    }

    pub fn store(&self) -> Option<&Store> {
        self.store.as_ref()
    }

    /// The first call measures the memory, which takes about a tenth of a second.
    pub fn machine(&self) -> &Machine {
        self.machine.get_or_init(Machine::detect)
    }

    pub fn process(&self) -> &Local {
        &self.process
    }

    /// The model for a name of the settings: the best one that is here, or the named one.
    pub fn choose(&self, name: &str) -> Result<(&'static Model, Plan, PathBuf), String> {
        let store = self
            .store
            .as_ref()
            .ok_or("there is no folder to keep models in")?;
        let machine = self.machine();
        let found = if name == BEST_LOCAL {
            suited(machine, Job::Assistant)
                .into_iter()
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
    }

    /// Lets the model read what will probably be asked.
    pub fn prepare(&self, body: &Value) {
        if let Ok((options, body)) = self.request(body) {
            // Only a head start. What is wrong shows when the learner asks.
            let _ = self.process.prepare(&options, body);
        }
    }

    fn request(&self, body: &Value) -> Result<(Options, Value), String> {
        let name = body["model"].as_str().unwrap_or(BEST_LOCAL);
        let (model, plan, path) = self.choose(name)?;
        let options = Options::of(path, model, plan, self.machine());
        let mut body = body.clone();
        body["model"] = model.id.clone().into();
        if !model.thinks {
            body["thinking_budget_tokens"] = 0.into();
        }
        body["temperature"] = json!(0.6);
        Ok((options, body))
    }

    async fn answer(&self, body: &Value) -> HttpReply {
        let answer = match self.request(body) {
            Ok((options, body)) => match self.process.chat(&options, body).await {
                Ok(reply) => Ok(reply),
                // The loop shortens the exchange when a reply was cut off.
                Err(LocalError::Failed(why)) if why.starts_with("context:") => Ok(json!({
                    "choices": [{
                        "finish_reason": "length",
                        "message": { "role": "assistant", "content": "" },
                    }],
                })),
                Err(error) => Err(error.to_string()),
            },
            Err(why) => Err(why),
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
