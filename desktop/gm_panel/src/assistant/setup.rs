//! Where the assistant runs: a model on this computer, or a provider with its model and key and
//! what the learner agrees to before the first question (`GM-AI-1`, `GM-AI-2`, `GM-LOC-8`).

use std::path::PathBuf;
use std::sync::Arc;

use gm_ai::cloud::{self, CloudModel};
use gm_ai::{
    Assistant, Effort, KeyStore, Memory, ProviderId, Secret, Settings, StartError, SystemKeys,
    Transport,
};
use gm_local::{Hybrid, LocalAi};
use gpui::{App, Context, Entity, SharedString, Task, WeakEntity, Window};
use ui::{Divider, prelude::*};
use ui_input::InputField;

use super::local;
use crate::reach::{self, Label};

/// Shared with `grandmath-cli ai`.
fn settings_file() -> PathBuf {
    paths::config_dir().join("ai.json")
}

fn records() -> PathBuf {
    paths::config_dir().join("ai-records")
}

/// The proofs that Lean and the learner's library have accepted (`GM-LOC-9`).
fn memory() -> Memory {
    Memory::at(paths::config_dir().join("accepted-proofs.jsonl"))
}

/// The record of the last exchange. Names start with the time.
pub(super) fn newest_record() -> Option<PathBuf> {
    let entries = std::fs::read_dir(records()).ok()?;
    entries.flatten().map(|entry| entry.path()).max()
}

/// A provider that can be asked, or why there is none yet. The keychain may ask the learner
/// for a password, so this waits in the background.
pub(crate) fn ready(
    change: impl FnOnce(&mut Settings) + Send + 'static,
    cx: &App,
) -> Task<Result<Assistant, StartError>> {
    cx.background_spawn(async move {
        let other = |why: String| StartError::Key(gm_ai::KeyError(why));
        let mut settings =
            Settings::load(&settings_file()).map_err(|error| other(error.to_string()))?;
        change(&mut settings);
        let local = local::ai(&settings.local).map_err(other)?;
        if settings.provider.is_local()
            && let Err(why) = local.choose(settings.model())
        {
            log::info!("no local model can be used: {why}");
            return Err(StartError::NoModel(ProviderId::Local));
        }
        let (keys, transport) = world(local).map_err(other)?;
        let assistant = Assistant::ready(&settings, keys.as_ref(), transport, Some(records()))?;
        Ok(assistant.with_memory(memory()))
    })
}

type World = (Box<dyn KeyStore>, Arc<dyn Transport>);

fn world(local: Arc<LocalAi>) -> Result<World, String> {
    #[cfg(debug_assertions)]
    if let Some(replies) = std::env::var_os("GRANDMATH_AI_REPLIES") {
        return replay::world(std::path::Path::new(&replies));
    }
    Ok((keys(), Arc::new(Hybrid::new(local))))
}

fn keys() -> Box<dyn KeyStore> {
    #[cfg(debug_assertions)]
    if std::env::var_os("GRANDMATH_AI_REPLIES").is_some() {
        return Box::new(replay::Keys);
    }
    Box::new(SystemKeys)
}

/// Answers from a file, so that a check of the window needs no network, key or money
/// (`GM-AGT-38`). Not part of a release.
#[cfg(debug_assertions)]
mod replay {
    use std::collections::{BTreeSet, VecDeque};
    use std::path::Path;
    use std::sync::{Arc, LazyLock, Mutex, PoisonError};

    use gm_ai::{
        HttpCall, HttpReply, KeyError, KeyStore, LocalFuture, ProviderId, Secret, Transport,
        TransportError,
    };

    static LEFT: Mutex<Option<VecDeque<serde_json::Value>>> = Mutex::new(None);
    static KEYS: LazyLock<Mutex<BTreeSet<ProviderId>>> = LazyLock::new(Mutex::default);

    pub(super) fn world(file: &Path) -> Result<super::World, String> {
        let mut left = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
        if left.is_none() {
            let text = std::fs::read(file).map_err(|error| error.to_string())?;
            *left = Some(serde_json::from_slice(&text).map_err(|error| error.to_string())?);
        }
        Ok((Box::new(Keys), Arc::new(Replies)))
    }

    /// Remembers only that there is a key.
    pub(super) struct Keys;

    impl KeyStore for Keys {
        fn get(&self, provider: ProviderId) -> Result<Option<Secret>, KeyError> {
            let keys = KEYS.lock().unwrap_or_else(PoisonError::into_inner);
            keys.contains(&provider)
                .then(|| Secret::new("replayed"))
                .transpose()
        }

        fn set(&self, provider: ProviderId, _: &Secret) -> Result<(), KeyError> {
            let mut keys = KEYS.lock().unwrap_or_else(PoisonError::into_inner);
            keys.insert(provider);
            Ok(())
        }

        fn remove(&self, provider: ProviderId) -> Result<(), KeyError> {
            let mut keys = KEYS.lock().unwrap_or_else(PoisonError::into_inner);
            keys.remove(&provider);
            Ok(())
        }
    }

    struct Replies;

    impl Transport for Replies {
        fn send<'a>(
            &'a self,
            _: &'a HttpCall,
        ) -> LocalFuture<'a, Result<HttpReply, TransportError>> {
            Box::pin(async {
                let next = {
                    let mut left = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
                    left.as_mut().and_then(VecDeque::pop_front)
                };
                match next {
                    // A reply that never comes, to try the stop button.
                    Some(serde_json::Value::Null) => std::future::pending().await,
                    Some(body) => Ok(HttpReply {
                        status: 200,
                        retry_after: None,
                        body: body.to_string(),
                    }),
                    None => Err(TransportError("there are no more replies".into())),
                }
            })
        }
    }
}

pub(super) struct Setup {
    panel: WeakEntity<super::Assistant>,
    pub(super) settings: Settings,
    /// The name of a model that is not in the list.
    other_model: Entity<InputField>,
    key: Entity<InputField>,
    /// Whether the keychain has a key for this provider. Unknown until it has answered.
    has_key: Option<bool>,
    /// This computer, once it has been looked at.
    pub(super) computer: Option<Arc<LocalAi>>,
    pub(super) all_models: bool,
    /// What the chosen model said when the learner tried it.
    pub(super) tried: Option<SharedString>,
    remembered: usize,
    pub(super) problem: Option<SharedString>,
    working: Task<()>,
    pub(super) looking: Task<()>,
    pub(super) trying: Task<()>,
}

pub(super) fn quiet(text: impl Into<SharedString>) -> Label {
    Label::new(text).size(LabelSize::Small).color(Color::Muted)
}

impl Setup {
    pub fn new(
        panel: WeakEntity<super::Assistant>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (settings, problem) = match Settings::load(&settings_file()) {
            Ok(settings) => (settings, None),
            Err(error) => (Settings::default(), Some(error.to_string().into())),
        };
        let mut this = Self {
            panel,
            other_model: cx.new(|cx| {
                InputField::new(window, cx, "Only if it is not in the list").label("Another model")
            }),
            key: cx.new(|cx| {
                InputField::new(window, cx, "Paste your key")
                    .label("Key")
                    .masked(true)
            }),
            settings,
            has_key: None,
            computer: None,
            all_models: false,
            tried: None,
            remembered: memory().all().len(),
            problem,
            working: Task::ready(()),
            looking: Task::ready(()),
            trying: Task::ready(()),
        };
        this.look(cx);
        this.show(window, cx);
        this
    }

    /// Fills in what is known about the chosen provider.
    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.has_key = None;
        let provider = self.settings.provider;
        cx.notify();
        if provider.is_local() {
            return;
        }
        let model = self.settings.model().to_owned();
        let listed = cloud::models(provider).any(|known| known.id == model);
        let typed = if listed { "" } else { &model };
        self.other_model
            .update(cx, |field, cx| field.set_text(typed, window, cx));
        self.key.update(cx, |field, cx| field.clear(window, cx));
        let looking = cx.background_spawn(async move {
            let key = keys().get(provider).map_err(|error| error.to_string())?;
            Ok::<_, String>(key.is_some())
        });
        self.working = cx.spawn(async move |this, cx| {
            let found = looking.await;
            this.update(cx, |this, cx| {
                match found {
                    Ok(found) => this.has_key = Some(found),
                    Err(error) => this.problem = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        });
    }

    fn turn_to(&mut self, provider: ProviderId, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.provider = provider;
        self.problem = None;
        // What was missing concerned the other one.
        self.panel
            .update(cx, |panel, cx| {
                panel.refusal = None;
                cx.notify();
            })
            .ok();
        self.show(window, cx);
    }

    /// Accepts the notice and keeps the choices. The key goes to the keychain only.
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let provider = self.settings.provider;
        let mut key = None;
        if provider.is_local() {
            let usable = self.computer.as_ref().map(|local| {
                let chosen = local.choose(self.settings.model());
                chosen.map(|_| ())
            });
            if let Some(Err(why)) = usable {
                log::info!("no local model can be used: {why}");
                self.problem = Some("Download a model first.".into());
                return cx.notify();
            }
        } else {
            let other = self.other_model.read(cx).text(cx).trim().to_owned();
            if !other.is_empty() {
                self.settings.models.insert(provider, other);
            }
            let typed = self.key.read(cx).text(cx);
            let pasted = (!typed.trim().is_empty()).then(|| Secret::new(&typed));
            key = match pasted.transpose() {
                Ok(key) => key,
                Err(error) => {
                    self.problem = Some(error.to_string().into());
                    return cx.notify();
                }
            };
            if key.is_none() && self.has_key != Some(true) {
                self.problem = Some(format!("Paste your key for {}.", provider.label()).into());
                return cx.notify();
            }
            self.settings.accepted.insert(provider);
        }
        let settings = self.settings.clone();
        let saving = cx.background_spawn(async move {
            if let Some(key) = key {
                keys()
                    .set(provider, &key)
                    .map_err(|error| error.to_string())?;
            }
            settings
                .save(&settings_file())
                .map_err(|error| error.to_string())
        });
        self.working = cx.spawn_in(window, async move |this, cx| {
            let saved = saving.await;
            this.update_in(cx, |this, window, cx| {
                match saved {
                    Ok(()) => {
                        log::debug!("the assistant is set up for {}", provider.name());
                        this.key.update(cx, |field, cx| field.clear(window, cx));
                        this.panel
                            .update(cx, |panel, cx| panel.close_setup(cx))
                            .ok();
                    }
                    Err(error) => this.problem = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        });
    }

    fn forget_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let provider = self.settings.provider;
        let forgetting = cx.background_spawn(async move {
            keys().remove(provider).map_err(|error| error.to_string())
        });
        self.working = cx.spawn_in(window, async move |this, cx| {
            let forgotten = forgetting.await;
            this.update(cx, |this, cx| {
                match forgotten {
                    Ok(()) => this.has_key = Some(false),
                    Err(error) => this.problem = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        });
    }

    /// One of several choices.
    pub(super) fn choice(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        chosen: bool,
        cx: &Context<Self>,
        choose: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Button {
        reach::button(id, label)
            .style(ButtonStyle::Outlined)
            .label_size(LabelSize::Small)
            .toggle_state(chosen)
            .selected_style(ButtonStyle::Tinted(ui::TintColor::Accent))
            .on_click(cx.listener(move |this, _, window, cx| {
                choose(this, window, cx);
                cx.notify();
            }))
    }

    fn cloud_model(&self, model: &'static CloudModel, cx: &Context<Self>) -> impl IntoElement {
        let chosen = self.settings.model() == model.id;
        let colors = cx.theme().colors();
        let price = model.price;
        let dollars = |micros: u64| format!("${}.{:02}", micros / 1_000_000, micros / 10_000 % 100);
        let price = format!(
            "{} in and {} out for a million tokens",
            dollars(price.input),
            dollars(price.output)
        );
        reach::pressed(model.id, format!("{}. {}", model.name, model.about), cx)
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(if chosen {
                colors.text_accent
            } else {
                colors.border
            })
            .when(chosen, |card| card.bg(colors.element_selected))
            .hover(|card| card.bg(colors.element_hover))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.settings
                    .models
                    .insert(model.provider, model.id.to_owned());
                this.other_model
                    .update(cx, |field, cx| field.clear(window, cx));
                cx.notify();
            }))
            .child(Label::new(model.name).weight(gpui::FontWeight::MEDIUM))
            .child(Label::new(model.about).size(LabelSize::Small))
            .child(quiet(model.maths))
            .child(quiet(price))
    }

    fn cloud(&self, cx: &Context<Self>) -> impl IntoElement {
        let chosen = self.settings.provider;
        let notice = chosen.notice(&self.settings);
        let providers = ProviderId::ALL
            .into_iter()
            .filter(|provider| !provider.is_local())
            .map(|provider| {
                Self::choice(
                    provider.name(),
                    provider.label(),
                    provider == chosen,
                    cx,
                    move |this, window, cx| this.turn_to(provider, window, cx),
                )
            });
        let key = match self.has_key {
            Some(true) => {
                "There is a key in this computer's keychain. Paste another to replace it."
            }
            _ => "It goes into this computer's keychain and nowhere else.",
        };
        v_flex()
            .gap_3()
            .child(h_flex().flex_wrap().gap_2().children(providers))
            .child(v_flex().gap_1().child(self.key.clone()).child(quiet(key)))
            .child(quiet("The best models for mathematics"))
            .children(cloud::models(chosen).map(|model| self.cloud_model(model, cx)))
            .child(self.other_model.clone())
            .child(Divider::horizontal())
            .child(Label::new("What is sent"))
            .children(
                notice
                    .facts
                    .iter()
                    .map(|fact| Label::new(fact.clone()).size(LabelSize::Small)),
            )
            .child(quiet(format!("Address: {}", notice.address)))
            .when(chosen == ProviderId::OpenRouter, |pane| {
                let allowed = self.settings.openrouter_allow_data_collection;
                pane.child(h_flex().child(Self::choice(
                    "collect",
                    "Also allow companies that keep data",
                    allowed,
                    cx,
                    |this, _, _| this.settings.openrouter_allow_data_collection ^= true,
                )))
            })
    }

    /// What holds for both.
    fn manner(&self, cx: &Context<Self>) -> impl IntoElement {
        let efforts = [
            (Effort::Low, "Low"),
            (Effort::Medium, "Medium"),
            (Effort::High, "High"),
        ]
        .map(|(effort, label)| {
            let chosen = effort == self.settings.effort;
            Self::choice(label, label, chosen, cx, move |this, _, _| {
                this.settings.effort = effort;
            })
        });
        let first = self.settings.tactics_first;
        let remembered = self.remembered;
        v_flex()
            .gap_2()
            .child(quiet("How hard it thinks"))
            .child(h_flex().gap_2().children(efforts))
            .child(quiet(
                "For a proof, Lean's own tactics can be tried first. That is quick and costs nothing.",
            ))
            .child(
                h_flex()
                    .gap_2()
                    .child(Self::choice("first", "Try tactics first", first, cx, |this, _, _| {
                        this.settings.tactics_first = true;
                    }))
                    .child(Self::choice("model", "Ask the model at once", !first, cx, |this, _, _| {
                        this.settings.tactics_first = false;
                    })),
            )
            .when(remembered > 0, |part| {
                let words = if remembered == 1 {
                    "1 accepted proof is remembered here, for Local AI only.".to_owned()
                } else {
                    format!("{remembered} accepted proofs are remembered here, for Local AI only.")
                };
                part.child(quiet(words)).child(h_flex().child(
                    reach::button("forget-proofs", "Forget them")
                        .label_size(LabelSize::Small)
                        .on_click(cx.listener(|this, _, _, cx| {
                            match memory().forget() {
                                Ok(()) => this.remembered = 0,
                                Err(error) => this.problem = Some(error.to_string().into()),
                            }
                            cx.notify();
                        })),
                ))
            })
    }
}

impl Render for Setup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_local = self.settings.provider.is_local();
        let save = if is_local {
            "Use Local AI"
        } else {
            "Accept and save"
        };
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .child(Self::choice("local-ai", "Local AI", is_local, cx, |this, window, cx| {
                        this.turn_to(ProviderId::Local, window, cx);
                    }))
                    .child(Self::choice("cloud-ai", "Cloud AI", !is_local, cx, |this, window, cx| {
                        if this.settings.provider.is_local() {
                            this.turn_to(ProviderId::Claude, window, cx);
                        }
                    })),
            )
            .child(quiet(if is_local {
                "Runs on this computer. It needs no key, costs nothing, and sends nothing."
            } else {
                "Runs at a company, with your own key. It is quicker and stronger, and each request costs money."
            }))
            .map(|this| {
                if is_local {
                    this.child(self.local_pane(cx))
                } else {
                    this.child(self.cloud(cx))
                }
            })
            .child(Divider::horizontal())
            .child(self.manner(cx))
            .children(self.problem.clone().map(|problem| {
                reach::announced(
                    "setup-problem",
                    problem.clone(),
                    Label::new(problem).color(Color::Error),
                )
            }))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        reach::button("accept", save)
                            .style(ButtonStyle::Tinted(ui::TintColor::Accent))
                            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
                    )
                    .child(reach::button("back", "Not now").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.panel
                                .update(cx, |panel, cx| panel.close_setup(cx))
                                .ok();
                        },
                    )))
                    .when(self.has_key == Some(true), |row| {
                        row.child(reach::button("forget", "Forget the key").on_click(
                            cx.listener(|this, _, window, cx| this.forget_key(window, cx)),
                        ))
                    }),
            )
    }
}
