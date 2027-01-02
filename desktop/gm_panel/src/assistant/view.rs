//! What the panel looks like.

use gpui::{AnyElement, ClipboardItem, Context, IntoElement, Render, Window};
use ui::{Divider, Tooltip, prelude::*};

use super::ask::{Answer, Ask, Link, Offer, Part};
use super::prose::prose;
use super::{Assistant, Job, Work, spent};
use crate::reach::{self, Label};
use crate::study::code;

fn quiet(text: impl Into<gpui::SharedString>) -> Label {
    Label::new(text).size(LabelSize::Small).color(Color::Muted)
}

fn small(id: impl Into<ElementId>, label: impl Into<gpui::SharedString>) -> Button {
    reach::button(id, label)
        .style(ButtonStyle::Outlined)
        .label_size(LabelSize::Small)
}

impl Assistant {
    fn jobs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let in_exercise = self.in_exercise();
        let jobs = Job::ALL.into_iter();
        let jobs = jobs.filter(|job| !(in_exercise && job.writes_proofs()));
        h_flex().flex_wrap().gap_1().children(jobs.map(|job| {
            small(job.label(), job.label())
                .toggle_state(job == self.job)
                .selected_style(ButtonStyle::Tinted(ui::TintColor::Accent))
                .tooltip(Tooltip::text(job.about()))
                .on_click(cx.listener(move |this, _, window, cx| this.choose(job, window, cx)))
        }))
    }

    /// What the cursor adds to the question.
    fn about(&self) -> Option<String> {
        if self.earlier.is_some() {
            return Some("Changes the last animation".into());
        }
        let here = self.here.as_ref()?;
        let name = here.declaration.as_ref()?;
        match (self.job, here.hole) {
            (Job::Ask, _) => Some(format!("At {name}")),
            (Job::Explain | Job::Draw | Job::Claim, _) => Some(format!("About {name}")),
            (Job::Finish | Job::Long | Job::Find, Some((_, line))) => {
                Some(format!("For the sorry on line {line}, in {name}"))
            }
            _ => None,
        }
    }

    fn form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_2()
            .child(self.jobs(cx))
            .child(quiet(self.job.about()))
            .children(self.about().map(|about| {
                Label::new(about)
                    .size(LabelSize::Small)
                    .color(Color::Accent)
            }))
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(self.words.clone()))
                    .child(
                        reach::button("ask", "Ask")
                            .style(ButtonStyle::Tinted(ui::TintColor::Accent))
                            .disabled(self.is_working())
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
                    ),
            )
            .children(self.refusal.clone().map(|why| {
                let drawn = Label::new(why.clone()).size(LabelSize::Small);
                reach::announced("refusal", why, drawn.color(Color::Warning))
            }))
    }

    fn work(&self, work: &Work, cx: &mut Context<Self>) -> impl IntoElement {
        let (running, free) = (work.result.is_none(), work.is_free());
        let time = work
            .took
            .unwrap_or_else(|| work.started.elapsed())
            .as_secs();
        let used = format!("{time} s, {}", spent(work.used));
        let steps = running.then(|| {
            v_flex()
                .gap_1()
                .children(work.steps.iter().map(|step| quiet(step.clone())))
                .children(super::local::activity().map(quiet))
        });
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .justify_between()
                    .gap_2()
                    .child(match &work.question {
                        Some(question) => div()
                            .flex_1()
                            .min_w_0()
                            .child(Label::new(question.clone()).weight(gpui::FontWeight::SEMIBOLD))
                            .into_any_element(),
                        None => Label::new(work.job.label()).into_any_element(),
                    })
                    .when(running, |row| {
                        row.child(
                            small("stop", "Stop")
                                .on_click(cx.listener(|this, _, _, cx| this.stop(cx))),
                        )
                    })
                    .when(!running, |row| {
                        row.child(
                            h_flex()
                                .child(
                                    reach::icon_button("copy", IconName::Copy, "Copy the answer")
                                        .icon_size(IconSize::Small)
                                        .on_click(cx.listener(|this, _, _, cx| this.copy(cx))),
                                )
                                .when(!free, |row| {
                                    row.child(
                                        reach::icon_button(
                                            "record",
                                            IconName::FileTextOutlined,
                                            "Read the whole exchange",
                                        )
                                        .icon_size(IconSize::Small)
                                        .on_click(
                                            cx.listener(|this, _, window, cx| {
                                                this.open_record(window, cx);
                                            }),
                                        ),
                                    )
                                }),
                        )
                    }),
            )
            .children(steps)
            .children(work.result.as_ref().map(|result| match result {
                Ok(answer) => self.answer(answer, work, cx),
                Err(ending) => reach::announced(
                    "ending",
                    ending.why.clone(),
                    Label::new(ending.why.clone()).color(Color::Warning),
                ),
            }))
            .when(!free, |work| work.child(quiet(used)))
    }

    /// What was asked before in this conversation, the newest first, because the field for the
    /// next question is at the top.
    fn talk(&self, work: &Work, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let question = work.question.as_ref()?;
        // The last answer is shown in full, with its sources.
        let answered = matches!(&work.result, Some(Ok(_)));
        let shown = self.talk.len().saturating_sub(usize::from(answered));
        let turns = self.talk.get(..shown)?.iter().rev();
        let turns: Vec<_> = turns
            .map(|turn| {
                v_flex()
                    .gap_1()
                    .child(Label::new(turn.question.clone()).color(Color::Muted))
                    .child(reach::said(turn.answer.clone(), prose(&turn.answer, cx)))
            })
            .collect();
        (!question.is_empty() && !self.talk.is_empty()).then(|| {
            v_flex()
                .gap_3()
                .when(work.result.is_some(), |talk| {
                    talk.child(h_flex().child(
                        small("new-conversation", "New conversation").on_click(
                            cx.listener(|this, _, window, cx| this.forget_talk(window, cx)),
                        ),
                    ))
                })
                .when(!turns.is_empty(), |talk| {
                    talk.child(Divider::horizontal())
                        .child(quiet("Asked before"))
                        .children(turns)
                })
        })
    }

    fn answer(&self, answer: &Answer, work: &Work, cx: &mut Context<Self>) -> AnyElement {
        let parts = answer.parts.iter().enumerate();
        let parts: Vec<_> = parts.map(|(at, part)| self.part(at, part, cx)).collect();
        let offers = answer.offers.iter().enumerate();
        let offers: Vec<_> = offers
            .map(|(at, offer)| self.offer(at, offer, work, cx))
            .collect();
        v_flex()
            .gap_2()
            .children(parts)
            .children(offers)
            .into_any_element()
    }

    fn part(&self, at: usize, part: &Part, cx: &mut Context<Self>) -> AnyElement {
        match part {
            Part::Heading(text) => div()
                .pt_1()
                .child(Label::new(text.clone()).weight(gpui::FontWeight::SEMIBOLD))
                .into_any_element(),
            Part::Text(text) => reach::said(text.clone(), prose(text, cx)),
            Part::Code(text) => code(text.trim(), cx),
            Part::Careful(text) => h_flex()
                .items_start()
                .gap_2()
                .child(
                    Icon::new(IconName::Warning)
                        .size(IconSize::Small)
                        .color(Color::Warning),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(reach::said(text.clone(), prose(text, cx))),
                )
                .into_any_element(),
            Part::Checked(text) => h_flex()
                .items_start()
                .gap_2()
                .child(
                    Icon::new(IconName::Check)
                        .size(IconSize::Small)
                        .color(Color::Success),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Label::new(text.clone()).color(Color::Success)),
                )
                .into_any_element(),
            Part::Link(Link { name, place: None }) => {
                quiet(format!("{name}, which is not in the library")).into_any_element()
            }
            Part::Link(Link {
                name,
                place: Some((path, line)),
            }) => {
                let (path, line) = (path.clone(), *line);
                let target = format!("{path}:{line}");
                reach::button(("link", at), name.clone())
                    .label_size(LabelSize::Small)
                    .color(Color::Accent)
                    .truncate(true)
                    .tooltip(Tooltip::text(target))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_link(&path, line, window, cx);
                    }))
                    .into_any_element()
            }
        }
    }

    fn offer(&self, at: usize, offer: &Offer, work: &Work, cx: &mut Context<Self>) -> AnyElement {
        let taken = work.taken.contains(&at);
        let take = |label: &'static str| {
            small(("offer", at), label)
                .on_click(cx.listener(move |this, _, window, cx| this.take(at, window, cx)))
        };
        let row = h_flex().flex_wrap().gap_2();
        match offer {
            Offer::Play(_, story) => row
                .child(take("Play"))
                .children(story.clone().map(|story| {
                    small(("change", at), "Ask for a change").on_click(cx.listener(
                        move |this, _, window, cx| this.change(story.clone(), window, cx),
                    ))
                }))
                .into_any_element(),
            Offer::Replace { .. } if taken => {
                quiet("It is in your file. One undo takes it back.").into_any_element()
            }
            Offer::Replace { .. } if work.read_only => {
                quiet("This file belongs to a library, which GrandMath does not change.")
                    .into_any_element()
            }
            Offer::Replace { .. } => row.child(take("Put it into the file")).into_any_element(),
            Offer::File {
                confirmed: Some(_), ..
            } if !taken => row
                .child(take("This says what I mean"))
                .child(quiet("Opens it as a new file."))
                .into_any_element(),
            Offer::File { .. } => row.child(take("Open as a new file")).into_any_element(),
            Offer::GoOn(ask) if matches!(**ask, Ask::Changes { .. }) => {
                row.child(take("Say what it means")).into_any_element()
            }
            Offer::GoOn(_) => row.child(take("Go on")).into_any_element(),
        }
    }

    fn copy(&self, cx: &mut Context<Self>) {
        let Some(Ok(answer)) = self.work.as_ref().and_then(|work| work.result.as_ref()) else {
            return;
        };
        let text: Vec<&str> = answer
            .parts
            .iter()
            .map(|part| match part {
                Part::Heading(text)
                | Part::Text(text)
                | Part::Code(text)
                | Part::Careful(text)
                | Part::Checked(text) => text.as_str(),
                Part::Link(link) => link.name.as_str(),
            })
            .collect();
        cx.write_to_clipboard(ClipboardItem::new_string(text.join("\n")));
    }
}

impl Render for Assistant {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::reach::stay_in_tree(window, cx);
        let panel = v_flex()
            .id("assistant")
            .key_context("GrandMathAssistant")
            .on_action(cx.listener(|this, _: &menu::Confirm, window, cx| {
                if !crate::reach::meant_for_control(&this.focus_handle, window, cx)
                    && this.setup.is_none()
                {
                    this.submit(window, cx);
                }
            }))
            .track_focus(&self.focus_handle)
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .gap_3()
            .bg(cx.theme().colors().panel_background)
            .child(
                h_flex()
                    .justify_between()
                    .child(reach::headline("Assistant", HeadlineSize::Small))
                    .when(self.setup.is_none(), |row| {
                        row.child(
                            reach::icon_button(
                                "setup",
                                IconName::Settings,
                                "Provider, model and key",
                            )
                            .icon_size(IconSize::Small)
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.show_setup(window, cx);
                                },
                            )),
                        )
                    }),
            );
        if let Some(setup) = &self.setup {
            let refusal = self.refusal.clone();
            return panel
                .children(refusal.map(|why| Label::new(why).color(Color::Warning)))
                .child(setup.clone());
        }
        let work = self.work.as_ref().map(|work| {
            v_flex()
                .gap_3()
                .child(Divider::horizontal())
                .child(self.work(work, cx))
                .children(self.talk(work, cx))
        });
        panel.child(self.form(cx)).children(work)
    }
}
