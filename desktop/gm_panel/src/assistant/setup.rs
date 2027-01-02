//! Provider, model and key, and what the learner agrees to before the first question
//! (`GM-AI-1`, `GM-AI-2`).

use std::path::PathBuf;
use std::sync::Arc;

use gm_ai::{
    Assistant, Effort, KeyStore, ProviderId, Secret, Settings, StartError, SystemKeys, Transport,
    Web,
};
use gpui::{App, Context, Entity, SharedString, Task, WeakEntity, Window};
use ui::{Divider, prelude::*};
use ui_input::InputField;

use crate::reach::{self, Label};

/// Shared with `grandmath-cli ai`.
fn settings_file() -> PathBuf {
    paths::config_dir().join("ai.json")
}

fn records() -> PathBuf {
    paths::config_dir().join("ai-records")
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
        let (keys, transport) = world().map_err(other)?;
        Assistant::ready(&settings, keys.as_ref(), transport, Some(records()))
    })
}

type World = (Box<dyn KeyStore>, Arc<dyn Transport>);

fn world() -> Result<World, String> {
    #[cfg(debug_assertions)]
    if let Some(replies) = std::env::var_os("GRANDMATH_AI_REPLIES") {
        return replay::world(std::path::Path::new(&replies));
    }
    let web = Web::new().map_err(|error| error.to_string())?;
    Ok((Box::new(SystemKeys), Arc::new(web)))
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
    struct Keys;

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
    settings: Settings,
    model: Entity<InputField>,
    key: Entity<InputField>,
    /// Whether the keychain has a key for this provider. Unknown until it has answered.
    has_key: Option<bool>,
    problem: Option<SharedString>,
    working: Task<()>,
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
            model: cx.new(|cx| InputField::new(window, cx, "The model's name").label("Model")),
            key: cx.new(|cx| {
                InputField::new(window, cx, "Paste your key")
                    .label("Key")
                    .masked(true)
            }),
            settings,
            has_key: None,
            problem,
            working: Task::ready(()),
        };
        this.show(window, cx);
        this
    }

    /// Fills in what is known about the chosen provider.
    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.settings.model().unwrap_or_default().to_owned();
        self.model
            .update(cx, |field, cx| field.set_text(&model, window, cx));
        self.key.update(cx, |field, cx| field.clear(window, cx));
        self.has_key = None;
        let provider = self.settings.provider;
        let looking = cx.background_spawn(async move {
            let (keys, _) = world()?;
            let key = keys.get(provider).map_err(|error| error.to_string())?;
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
        cx.notify();
    }

    /// Accepts the notice and keeps the choices. The key goes to the keychain only.
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let provider = self.settings.provider;
        let model = self.model.read(cx).text(cx).trim().to_owned();
        if model.is_empty() {
            self.problem =
                Some(format!("Write the name of a model of {}.", provider.label()).into());
            return cx.notify();
        }
        let typed = self.key.read(cx).text(cx);
        let key = (!typed.trim().is_empty()).then(|| Secret::new(&typed));
        let key = match key.transpose() {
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
        self.settings.models.insert(provider, model);
        self.settings.accepted.insert(provider);
        let settings = self.settings.clone();
        let saving = cx.background_spawn(async move {
            if let Some(key) = key {
                let (keys, _) = world()?;
                keys.set(provider, &key)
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

    fn forget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let provider = self.settings.provider;
        let forgetting = cx.background_spawn(async move {
            let (keys, _) = world()?;
            keys.remove(provider).map_err(|error| error.to_string())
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
}

impl Render for Setup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = self.settings.provider;
        let notice = chosen.notice(&self.settings);
        let quiet = |text: String| Label::new(text).size(LabelSize::Small).color(Color::Muted);
        let providers = ProviderId::ALL.map(|provider| {
            reach::button(provider.name(), provider.label())
                .style(ButtonStyle::Outlined)
                .label_size(LabelSize::Small)
                .toggle_state(provider == chosen)
                .selected_style(ButtonStyle::Tinted(ui::TintColor::Accent))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.settings.provider = provider;
                    this.problem = None;
                    this.show(window, cx);
                }))
        });
        let efforts = [Effort::Low, Effort::Medium, Effort::High].map(|effort| {
            let label = match effort {
                Effort::Low => "Low",
                Effort::Medium => "Medium",
                Effort::High => "High",
            };
            reach::button(label, label)
                .style(ButtonStyle::Outlined)
                .label_size(LabelSize::Small)
                .toggle_state(effort == self.settings.effort)
                .selected_style(ButtonStyle::Tinted(ui::TintColor::Accent))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.effort = effort;
                    cx.notify();
                }))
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
            .child(self.model.clone())
            .child(
                v_flex()
                    .gap_1()
                    .child(self.key.clone())
                    .child(quiet(key.into())),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(quiet("How hard it thinks".into()))
                    .child(h_flex().gap_2().children(efforts)),
            )
            .child(Divider::horizontal())
            .child(Label::new("What is sent"))
            .children(
                notice
                    .facts
                    .iter()
                    .map(|fact| Label::new(fact.clone()).size(LabelSize::Small)),
            )
            .child(quiet(format!("Address: {}", notice.address)))
            .children(
                self.problem
                    .clone()
                    .map(|problem| Label::new(problem).color(Color::Error)),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        reach::button("accept", "Accept and save")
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
                        row.child(
                            reach::button("forget", "Forget the key").on_click(
                                cx.listener(|this, _, window, cx| this.forget(window, cx)),
                            ),
                        )
                    }),
            )
    }
}
