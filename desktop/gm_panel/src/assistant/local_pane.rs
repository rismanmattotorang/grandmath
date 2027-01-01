//! The half of the settings about models on this computer: which suit it, their download, and a
//! question to try one (`GM-LOC-3`, `GM-LOC-5`, `GM-LOC-8`).

use std::time::{Duration, Instant};

use gm_ai::{BEST_LOCAL, ProviderId, RunOn};
use gm_local::{Fit, Job, LocalAi, Model, OLDEST_BUILD, Size, default_model, models, suited};
use gpui::{Context, IntoElement};
use serde_json::{Value, json};
use ui::{ProgressBar, prelude::*};

use super::local;
use super::setup::{Setup, quiet};
use crate::reach::{self, Label};

/// How many suitable models are shown before the learner asks for all.
const SHOWN: usize = 3;
const QUESTION: &str = "In one sentence: why is the sum of two even numbers even?";

impl Setup {
    /// Looks at the computer, and then watches a download for as long as the settings are open.
    pub(super) fn look(&mut self, cx: &mut Context<Self>) {
        let settings = self.settings.local.clone();
        let detecting = cx.background_spawn(async move {
            let local = local::ai(&settings)?;
            local.machine();
            Ok::<_, String>(local)
        });
        self.looking = cx.spawn(async move |this, cx| {
            let found = detecting.await;
            let shown = this.update(cx, |this, cx| {
                match found {
                    Ok(local) => this.computer = Some(local),
                    Err(error) => this.problem = Some(error.into()),
                }
                cx.notify();
            });
            let mut busy = false;
            while shown.is_ok() {
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                let now = local::download().is_some_and(|download| download.ended.is_none());
                // One more time at the end.
                if (now || busy) && this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
                busy = now;
                if this.upgrade().is_none() {
                    return;
                }
            }
        });
    }

    fn try_it(&mut self, local: std::sync::Arc<LocalAi>, cx: &mut Context<Self>) {
        self.tried = Some("It is being read from the disk and will answer soon.".into());
        let body = json!({
            "model": self.settings.model(),
            "messages": [{ "role": "user", "content": QUESTION }],
            "max_tokens": 300,
            "thinking_budget_tokens": 0,
        });
        let asking = cx.background_spawn(async move {
            let start = Instant::now();
            let answer = gm_ai::block_on(local.chat(&body));
            let notice = local.notice();
            match answer {
                Ok(Ok(reply)) => {
                    let said = reply.pointer("/choices/0/message/content");
                    let said = said.and_then(Value::as_str).unwrap_or_default();
                    let notice = notice.map(|notice| format!("\n\n{notice}"));
                    format!(
                        "{}\n\nAnswered in {} s, with the time to start.{}",
                        said.trim(),
                        start.elapsed().as_secs(),
                        notice.unwrap_or_default()
                    )
                }
                Ok(Err(error)) => error.to_string(),
                Err(error) => error.to_string(),
            }
        });
        self.trying = cx.spawn(async move |this, cx| {
            let said = asking.await;
            log::debug!("the local model was tried");
            this.update(cx, |this, cx| {
                this.tried = Some(said.into());
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    pub(super) fn local_pane(&self, cx: &Context<Self>) -> AnyElement {
        let Some(local) = &self.computer else {
            return quiet("Looking at this computer…").into_any_element();
        };
        let machine = local.machine();
        let memory = Size(machine.memory);
        let card = match (&machine.card, &machine.llama) {
            (Some(card), _) => format!("{} with {} runs the models.", card.name, Size(card.memory)),
            (None, Some(_)) => "No graphics card is used.".into(),
            (None, None) => "With llama.cpp installed, GrandMath also uses a graphics card.".into(),
        };
        let run_on = [
            (RunOn::Auto, "Automatic"),
            (RunOn::Processor, "Processor"),
            (RunOn::Card, "Graphics card"),
        ]
        .map(|(run_on, label)| {
            let chosen = run_on == self.settings.local.run_on;
            Self::choice(label, label, chosen, cx, move |this, _, cx| {
                this.settings.local.run_on = run_on;
                this.look(cx);
            })
        });
        let best = suited(machine, Job::Assistant);
        let advised = default_model(machine);
        let shown = models().iter().filter(|model| {
            let here = local.store().is_some_and(|store| store.has(model));
            let among_best = best
                .iter()
                .take(SHOWN)
                .any(|(other, _)| other.id == model.id);
            model.job == Job::Assistant
                && (self.all_models || here || among_best || model.id == advised.id)
        });
        let chosen = self.settings.model_of(ProviderId::Local);
        let usable = local.choose(chosen).ok();
        let using = usable.as_ref().map(|(model, _, _)| *model);
        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .child(quiet(format!("{}, {memory} of memory", machine.processor)))
                    .child(quiet(card)),
            )
            .child(quiet("Where a model runs"))
            .child(h_flex().flex_wrap().gap_2().children(run_on))
            .child(quiet("The best models for mathematics on this computer"))
            .children(shown.map(|model| self.local_model(local, model, advised, using, cx)))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(Self::choice(
                        "all",
                        if self.all_models {
                            "Show fewer"
                        } else {
                            "Show all"
                        },
                        false,
                        cx,
                        |this, _, _| this.all_models ^= true,
                    ))
                    .child(Self::choice(
                        "best",
                        "Always use the best one here",
                        chosen == BEST_LOCAL,
                        cx,
                        |this, _, _| {
                            this.settings.models.remove(&ProviderId::Local);
                        },
                    )),
            )
            .children(using.map(|model| {
                let local = local.clone();
                h_flex().child(
                    reach::button("try", format!("Try {}", model.name))
                        .label_size(LabelSize::Small)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.try_it(local.clone(), cx);
                        })),
                )
            }))
            .children(self.tried.clone().map(|said| {
                reach::announced(
                    "tried",
                    said.clone(),
                    Label::new(said).size(LabelSize::Small),
                )
            }))
            .into_any_element()
    }

    fn local_model(
        &self,
        local: &LocalAi,
        model: &'static Model,
        advised: &Model,
        using: Option<&Model>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors();
        let used = using.is_some_and(|using| using.id == model.id);
        let fit = model.fit(local.machine());
        let speed = match &fit {
            Fit::Good(plan) if plan.on_card => "Runs on the graphics card.".into(),
            Fit::Good(plan) if plan.tokens_a_second > 0 => {
                format!("About {} words in ten seconds.", plan.tokens_a_second * 7)
            }
            Fit::Good(_) => "Suits this computer.".into(),
            Fit::Slow(_) => "Slow on this computer.".into(),
            Fit::TooLarge { needs, has } => {
                format!(
                    "Too large: it needs {} and may use {}.",
                    Size(*needs),
                    Size(*has)
                )
            }
            Fit::NeedsEngine => format!("Needs llama.cpp, build {OLDEST_BUILD} or newer."),
        };
        let speed = format!("{}. {speed}", Size(model.bytes));
        let download = local::download();
        let coming = download
            .as_ref()
            .filter(|download| download.ended.is_none());
        let mine = download
            .as_ref()
            .filter(|download| download.model.id == model.id);
        let busy = coming.is_some();
        let actions = local.store().map(|store| {
            let row = h_flex().gap_2();
            if let Some(download) = mine.filter(|download| download.ended.is_none()) {
                let (words, percent) = match download.progress {
                    Some(progress) if progress.checking => ("Checking the file".into(), 100),
                    Some(progress) => {
                        let (arrived, total) = (Size(progress.arrived), Size(progress.total));
                        let percent = progress.arrived * 100 / progress.total.max(1);
                        (format!("{arrived} of {total}"), percent)
                    }
                    None => ("Asking Hugging Face".into(), 0),
                };
                let percent = u8::try_from(percent).unwrap_or(100);
                return v_flex()
                    .gap_1()
                    .child(ProgressBar::new("progress", f32::from(percent), 100.0, cx))
                    .child(
                        row.child(quiet(words)).child(
                            reach::button(("stop", model.bytes), "Stop")
                                .label_size(LabelSize::Small)
                                .on_click(cx.listener(|_, _, _, cx| {
                                    local::stop();
                                    cx.notify();
                                })),
                        ),
                    );
            }
            let row = if store.has(model) {
                let store = store.clone();
                row.child(
                    Self::choice(
                        ("use", model.bytes),
                        if used { "In use" } else { "Use" },
                        used,
                        cx,
                        move |this, _, _| {
                            this.settings
                                .models
                                .insert(ProviderId::Local, model.id.clone());
                        },
                    )
                    .disabled(fit.plan().is_none()),
                )
                .child(
                    reach::button(("remove", model.bytes), "Remove")
                        .label_size(LabelSize::Small)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(local) = &this.computer {
                                local.unload();
                            }
                            if let Err(error) = store.remove(model) {
                                this.problem = Some(error.to_string().into());
                            }
                            if this.settings.model_of(ProviderId::Local) == model.id {
                                this.settings.models.remove(&ProviderId::Local);
                            }
                            cx.notify();
                        })),
                )
            } else {
                let words = match store.arrived(model) {
                    0 => "Download".to_owned(),
                    arrived => format!("Go on, {} are here", Size(arrived)),
                };
                let store = store.clone();
                row.child(
                    reach::button(("get", model.bytes), words)
                        .label_size(LabelSize::Small)
                        .style(if model.id == advised.id {
                            ButtonStyle::Tinted(ui::TintColor::Accent)
                        } else {
                            ButtonStyle::Outlined
                        })
                        .disabled(busy || fit.plan().is_none())
                        .on_click(cx.listener(move |_, _, _, cx| {
                            log::debug!("a download of {} starts", model.id);
                            local::start(&store, model);
                            cx.notify();
                        })),
                )
            };
            v_flex().child(row)
        });
        let went_wrong = mine.and_then(|download| match &download.ended {
            Some(Err(why)) => Some(Label::new(why.clone()).color(Color::Error)),
            _ => None,
        });
        v_flex()
            .p_2()
            .gap_1()
            .rounded_md()
            .border_1()
            .border_color(if used {
                colors.text_accent
            } else {
                colors.border
            })
            .child(
                h_flex()
                    .justify_between()
                    .child(Label::new(model.name.clone()).weight(gpui::FontWeight::MEDIUM))
                    .when(model.id == advised.id, |row| {
                        row.child(
                            Label::new("Recommended")
                                .size(LabelSize::Small)
                                .color(Color::Accent),
                        )
                    }),
            )
            .child(Label::new(model.about.clone()).size(LabelSize::Small))
            .child(quiet(if model.maths.contains('%') {
                format!("{}, by its makers", model.maths)
            } else {
                model.maths.clone()
            }))
            .child(quiet(speed))
            .children(actions)
            .children(went_wrong)
            .into_any_element()
    }
}
