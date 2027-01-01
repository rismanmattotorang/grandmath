//! The React stage for a scene (`SPECS.md`, section 6.2). It draws what the window cannot,
//! such as a surface that turns. On macOS and Windows it is a tab; on Linux, Studio opens in
//! the browser (`GM-WEB-2`).

use std::sync::Arc;

use gm_scene::Scene;
use gpui::{App, WeakEntity, Window};
use workspace::Workspace;

use crate::study;

/// What to show: a scene, and the lesson if it has sliders.
#[derive(Clone)]
pub(crate) struct Wanted {
    pub scene: Arc<Scene>,
    pub subject: Option<study::Subject>,
}

/// Opens the scene in the React stage. The result says why it cannot.
pub(crate) fn open(
    workspace: &WeakEntity<Workspace>,
    wanted: Wanted,
    window: &mut Window,
    cx: &mut App,
) -> Result<(), String> {
    log::debug!("the React stage shows {}", wanted.scene.id);
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        workspace
            .update(cx, |workspace, cx| {
                tab::WebTab::open(workspace, wanted, window, cx)
            })
            .map_err(|error| error.to_string())?
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (workspace, window);
        browser::open(&wanted, cx)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod browser {
    use std::sync::OnceLock;

    use gm_web_host::Served;

    use super::Wanted;

    /// One server for the whole app, from the first time that it is wanted.
    static STUDIO: OnceLock<Result<Served, String>> = OnceLock::new();

    pub(super) fn open(wanted: &Wanted, cx: &gpui::App) -> Result<(), String> {
        let served = STUDIO.get_or_init(|| gm_web_host::serve().map_err(|error| error.to_string()));
        let served = served.as_ref().map_err(Clone::clone)?;
        let topic = wanted.subject.and_then(|subject| subject.topic);
        let address = match topic {
            Some(topic) => served.topic(&topic.id),
            None => served
                .scene(&wanted.scene)
                .map_err(|error| error.to_string())?,
        };
        cx.open_url(&address);
        Ok(())
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod tab {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use futures::StreamExt as _;
    use futures::channel::mpsc::unbounded;
    use gm_compute::Dispatcher;
    use gm_explore::Setting;
    use gm_web_host::{FromStage, ToStage, WebStage};
    use gpui::{App, EventEmitter, FocusHandle, Focusable, Render, SharedString, Task, WeakEntity};
    use ui::prelude::*;
    use workspace::{Item, Workspace, item::ItemEvent};

    use super::Wanted;
    use crate::anchor;

    pub(super) struct WebTab {
        wanted: Wanted,
        page: WebStage,
        chosen: BTreeMap<String, i32>,
        dark: bool,
        notice: Option<SharedString>,
        making: Task<()>,
        _hearing: Task<()>,
        workspace: WeakEntity<Workspace>,
        focus_handle: FocusHandle,
    }

    impl WebTab {
        pub(super) fn open(
            workspace: &mut Workspace,
            wanted: Wanted,
            window: &mut Window,
            cx: &mut Context<Workspace>,
        ) -> Result<(), String> {
            let open = workspace
                .items_of_type::<Self>(cx)
                .find(|tab| tab.read(cx).wanted.scene.id == wanted.scene.id);
            if let Some(tab) = open {
                workspace.activate_item(&tab, true, true, window, cx);
                tab.update(cx, |tab, cx| {
                    tab.wanted = wanted;
                    tab.chosen.clear();
                    tab.load(false, cx);
                });
                return Ok(());
            }
            let (said, mut heard) = unbounded();
            let page = WebStage::new(window, cx, move |message| {
                // The tab may be gone.
                said.unbounded_send(message).ok();
            })
            .map_err(|error| error.to_string())?;
            let handle = cx.entity().downgrade();
            let tab = cx.new(|cx| {
                let hearing = cx.spawn_in(window, async move |this: WeakEntity<Self>, cx| {
                    while let Some(message) = heard.next().await {
                        let told =
                            this.update_in(cx, |this, window, cx| this.hear(message, window, cx));
                        if told.is_err() {
                            return;
                        }
                    }
                });
                let mut tab = Self {
                    wanted,
                    page,
                    chosen: BTreeMap::new(),
                    dark: is_dark(cx),
                    notice: None,
                    making: Task::ready(()),
                    _hearing: hearing,
                    workspace: handle,
                    focus_handle: cx.focus_handle(),
                };
                tab.say(&ToStage::Theme { dark: tab.dark });
                tab.load(false, cx);
                tab
            });
            let pane = workspace.active_pane().clone();
            workspace.add_item(pane, Box::new(tab), None, true, true, window, cx);
            Ok(())
        }

        fn say(&mut self, message: &ToStage) {
            if let Err(error) = self.page.say(message) {
                self.notice = Some(error.to_string().into());
            }
        }

        fn load(&mut self, keep: bool, cx: &mut Context<Self>) {
            let parameters: Vec<Setting> = self
                .wanted
                .subject
                .and_then(|subject| subject.lesson.settings(&self.chosen).ok())
                .unwrap_or_default();
            let scene = self.wanted.scene.clone();
            self.say(&ToStage::Load {
                scene: &scene,
                parameters: &parameters,
                keep,
            });
            cx.notify();
        }

        /// What the page says is untrusted: a number outside a slider is refused by the
        /// lesson, and a place outside the libraries by `anchor`.
        fn hear(&mut self, message: FromStage, window: &mut Window, cx: &mut Context<Self>) {
            match message {
                FromStage::Ready => {
                    log::debug!("the React stage is ready");
                    if let Err(error) = self.page.ready() {
                        self.notice = Some(error.to_string().into());
                    }
                }
                FromStage::Tick { .. } | FromStage::Select { .. } => return,
                FromStage::OpenAnchor { anchor } => {
                    let scene = self.wanted.scene.clone();
                    let opening = anchor::open(anchor, &scene, &self.workspace, window, cx);
                    cx.spawn(async move |this, cx| {
                        if let Err(why) = opening.await {
                            this.update(cx, |this, cx| {
                                this.notice = Some(why.into());
                                cx.notify();
                            })
                            .ok();
                        }
                    })
                    .detach();
                }
                FromStage::Set { parameter, value } => self.set(parameter, value, cx),
                FromStage::Error { message } => {
                    log::warn!("the React stage: {message}");
                    let words: String = message.chars().take(200).collect();
                    self.notice = Some(words.into());
                }
            }
            cx.notify();
        }

        fn set(&mut self, parameter: String, value: i32, cx: &mut Context<Self>) {
            let Some(subject) = self.wanted.subject else {
                return;
            };
            let mut chosen = self.chosen.clone();
            chosen.insert(parameter, value);
            let numbers = chosen.clone();
            let making = cx.background_spawn(async move {
                subject.lesson.scene(&numbers, &Dispatcher::processor())
            });
            // A newer number replaces this one.
            self.making = cx.spawn(async move |this, cx| {
                let made = making.await;
                this.update(cx, |this, cx| match made {
                    Ok(scene) => {
                        this.chosen = chosen;
                        this.wanted.scene = Arc::new(scene);
                        this.load(true, cx);
                    }
                    Err(error) => {
                        this.notice = Some(error.to_string().into());
                        cx.notify();
                    }
                })
                .ok();
            });
        }

        /// Whether something that the page would cover is open (`GM-WEB-3`).
        fn is_covered(&self, window: &mut Window, cx: &mut App) -> bool {
            cfg!(target_os = "windows")
                && self
                    .workspace
                    .update(cx, |workspace, cx| workspace.has_active_modal(window, cx))
                    .unwrap_or_default()
        }
    }

    fn is_dark(cx: &App) -> bool {
        !cx.theme().appearance().is_light()
    }

    impl EventEmitter<ItemEvent> for WebTab {}

    impl Focusable for WebTab {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus_handle.clone()
        }
    }

    impl Item for WebTab {
        type Event = ItemEvent;

        fn tab_content_text(&self, _: usize, _: &App) -> SharedString {
            format!("{} in the React stage", self.wanted.scene.title).into()
        }

        fn tab_icon(&self, _: &Window, _: &App) -> Option<Icon> {
            Some(Icon::new(IconName::PlayOutlined))
        }

        fn to_item_events(event: &Self::Event, emit: &mut dyn FnMut(ItemEvent)) {
            emit(*event);
        }

        fn deactivated(&mut self, _: &mut Window, _: &mut Context<Self>) {
            self.page.hide();
        }
    }

    impl Render for WebTab {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let dark = is_dark(cx);
            if dark != self.dark {
                self.dark = dark;
                self.say(&ToStage::Theme { dark });
            }
            let covered = self.is_covered(window, cx);
            if covered {
                self.page.hide();
            }
            v_flex()
                .track_focus(&self.focus_handle)
                .size_full()
                .bg(cx.theme().colors().editor_background)
                .children(
                    self.notice
                        .clone()
                        .map(|notice| div().p_2().child(Label::new(notice).color(Color::Warning))),
                )
                .when(!covered, |tab| {
                    tab.child(div().flex_1().min_h_0().child(self.page.element()))
                })
        }
    }
}
