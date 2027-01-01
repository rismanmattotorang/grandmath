//! What stands next to the picture of a lesson: numbers to change, and for a topic of a
//! path the idea, a question to answer first, the statement and an exercise in Lean
//! (`GM-LRN-2`).

use std::collections::BTreeMap;
use std::sync::Arc;

use gm_ai::cases::{Exercise, Hint, Learned, Tutor};
use gm_compute::Dispatcher;
use gm_explore::{Exploration, ExploreError, Setting};
use gm_learn::{Grade, Topic};
use gm_scene::Scene;
use gpui::{
    AccessibleAction, AnyElement, Bounds, Context, DispatchPhase, Entity, EventEmitter,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Render, Role, ScrollHandle, SharedString, Subscription, Task, WeakEntity, Window, canvas, fill,
    point, px, size,
};
use ui::{Divider, Tooltip, prelude::*};
use ui_input::InputField;
use workspace::Workspace;

use crate::assistant::{self, Ask, News, Part, Place, prose};
use crate::exercise::{self, Outcome};
use crate::learner::Learner;
use crate::reach::{self, Label};

/// The number changed, and this is the lesson now.
pub(crate) struct Changed(pub Arc<Scene>);

/// What a stage is about, if it is a lesson.
#[derive(Clone, Copy)]
pub(crate) struct Subject {
    pub lesson: &'static Exploration,
    pub topic: Option<&'static Topic>,
}

impl PartialEq for Subject {
    fn eq(&self, other: &Self) -> bool {
        let topic = |subject: &Self| subject.topic.map(|topic| &topic.id);
        self.lesson.id == other.lesson.id && topic(self) == topic(other)
    }
}

impl Subject {
    pub fn of(topic: &'static Topic) -> Result<Self, ExploreError> {
        Ok(Self {
            lesson: gm_explore::find(&topic.lesson)?,
            topic: Some(topic),
        })
    }

    pub fn scene(self) -> Result<Scene, ExploreError> {
        self.lesson
            .scene(&BTreeMap::new(), &Dispatcher::processor())
    }
}

enum Check {
    NotAsked,
    Running,
    Done(Outcome),
}

/// The assistant at work for this lesson. It starts only when the learner asks.
struct Help {
    step: SharedString,
    stop: Option<Arc<dyn Fn() + Send + Sync>>,
    _listening: Task<()>,
}

pub(crate) struct Study {
    subject: Subject,
    chosen: BTreeMap<String, i32>,
    settings: Vec<Setting>,
    /// The slider under the learner's mouse button.
    held: Option<usize>,
    making: Task<()>,
    answered: bool,
    graded: Option<Grade>,
    tutor: Option<Tutor>,
    hints: Vec<Hint>,
    solution: bool,
    /// Made when the learner first asks for it.
    own_words: Option<Entity<InputField>>,
    /// What the assistant says about them.
    feedback: Vec<Part>,
    help: Option<Help>,
    help_problem: Option<SharedString>,
    /// The exercise is in the editor.
    opened: bool,
    check: Check,
    checking: Task<()>,
    problem: Option<SharedString>,
    scroll: ScrollHandle,
    workspace: WeakEntity<Workspace>,
    _answers: Subscription,
}

impl EventEmitter<Changed> for Study {}

impl Study {
    pub fn new(subject: Subject, workspace: WeakEntity<Workspace>, cx: &mut Context<Self>) -> Self {
        let chosen = BTreeMap::new();
        let learner = Learner::global(cx);
        Self {
            settings: subject.lesson.settings(&chosen).unwrap_or_default(),
            chosen,
            tutor: subject.topic.map(|topic| {
                Tutor::new(Exercise {
                    id: topic.id.clone(),
                    file: topic.file.clone(),
                    solution: topic.solution.clone(),
                    hints: topic.hints.clone(),
                })
            }),
            subject,
            held: None,
            making: Task::ready(()),
            answered: false,
            graded: None,
            hints: Vec::new(),
            solution: false,
            own_words: None,
            feedback: Vec::new(),
            help: None,
            help_problem: None,
            opened: false,
            check: Check::NotAsked,
            checking: Task::ready(()),
            problem: None,
            scroll: ScrollHandle::new(),
            workspace,
            _answers: cx.observe(&learner, |_, _, cx| cx.notify()),
        }
    }

    pub fn subject(&self) -> Subject {
        self.subject
    }

    fn set(&mut self, at: usize, value: i32, cx: &mut Context<Self>) {
        let Some(setting) = self.settings.get(at) else {
            return;
        };
        let value = snap(setting, value);
        if value == setting.value {
            return;
        }
        self.chosen.insert(setting.id.clone(), value);
        let lesson = self.subject.lesson;
        match lesson.settings(&self.chosen) {
            Ok(settings) => self.settings = settings,
            Err(error) => self.problem = Some(error.to_string().into()),
        }
        let chosen = self.chosen.clone();
        let making =
            cx.background_spawn(async move { lesson.scene(&chosen, &Dispatcher::processor()) });
        // A newer number replaces this one.
        self.making = cx.spawn(async move |this, cx| {
            let made = making.await;
            this.update(cx, |this, cx| {
                match made {
                    Ok(scene) => {
                        log::debug!("{} follows its numbers", scene.id);
                        cx.emit(Changed(Arc::new(scene)));
                    }
                    Err(error) => this.problem = Some(error.to_string().into()),
                }
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    /// What a screen reader does to a slider.
    fn stepper(
        &self,
        at: usize,
        up: bool,
        cx: &mut Context<Self>,
    ) -> impl FnMut(Option<&gpui::accesskit::ActionData>, &mut Window, &mut App) + 'static + use<>
    {
        let this = cx.entity().downgrade();
        move |_, _, cx| {
            this.update(cx, |this, cx| this.step(at, up, cx)).ok();
        }
    }

    fn step(&mut self, at: usize, up: bool, cx: &mut Context<Self>) {
        if let Some(setting) = self.settings.get(at) {
            let step = if up { setting.step } else { -setting.step };
            self.set(at, setting.value.saturating_add(step), cx);
        }
    }

    fn grade(&mut self, grade: Grade, cx: &mut Context<Self>) {
        let Some(topic) = self.subject.topic else {
            return;
        };
        self.graded = Some(grade);
        Learner::global(cx).update(cx, |learner, cx| learner.answer(&topic.id, grade, cx));
        cx.notify();
    }

    fn hint(&mut self, cx: &mut Context<Self>) {
        if let Some(tutor) = &mut self.tutor {
            self.hints.push(tutor.written_hint());
            cx.notify();
        }
    }

    /// The next hint, for what the learner has written so far (`GM-AGT-32`).
    fn hint_for_attempt(&mut self, cx: &mut Context<Self>) {
        let (Some(topic), Some(tutor)) = (self.subject.topic, self.tutor.clone()) else {
            return;
        };
        let attempt = self
            .workspace
            .read_with(cx, |workspace, cx| exercise::attempt(workspace, topic, cx));
        let attempt = attempt.ok().flatten();
        let lean_says = match &self.check {
            Check::Done(Outcome::NotYet(why)) => why.clone(),
            _ => String::new(),
        };
        let ask = Ask::Hint {
            tutor: Box::new(tutor),
            attempt: attempt.unwrap_or_else(|| topic.file.clone()),
            lean_says,
        };
        self.ask(ask, cx);
    }

    /// What the learner's own explanation has, and the next thing to think about (A6).
    fn explain_back(&mut self, cx: &mut Context<Self>) {
        let (Some(topic), Some(field)) = (self.subject.topic, &self.own_words) else {
            return;
        };
        let words = field.read(cx).text(cx).trim().to_owned();
        if words.is_empty() {
            self.help_problem = Some("Write a sentence first.".into());
            return cx.notify();
        }
        let ask = Ask::ExplainBack {
            topic: topic.id.replace('-', " "),
            points: vec![topic.idea.clone(), topic.answer.clone()],
            words,
        };
        self.ask(ask, cx);
    }

    fn ask(&mut self, ask: Ask, cx: &mut Context<Self>) {
        self.help_problem = None;
        let readying = assistant::ready(|_| {}, cx);
        let listening = cx.spawn(async move |this, cx| {
            let assistant = match readying.await {
                Ok(assistant) => assistant,
                Err(problem) => {
                    this.update(cx, |this, cx| {
                        this.help = None;
                        this.help_problem =
                            Some(format!("Set up the assistant in its panel: {problem}.").into());
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            let mut news = assistant::start(assistant, ask, Place::Nothing, false);
            while let Some(news) = futures::StreamExt::next(&mut news).await {
                if this.update(cx, |this, cx| this.hear(news, cx)).is_err() {
                    return;
                }
            }
        });
        self.help = Some(Help {
            step: "The assistant starts…".into(),
            stop: None,
            _listening: listening,
        });
        cx.notify();
    }

    fn hear(&mut self, news: News, cx: &mut Context<Self>) {
        match news {
            News::Stop(stop) => {
                if let Some(help) = &mut self.help {
                    help.stop = Some(stop);
                }
            }
            News::Event(event) => {
                if let (Some(help), Some(step)) = (&mut self.help, assistant::said(&event)) {
                    help.step = step.into();
                }
            }
            News::Done(result, _) => {
                self.help = None;
                match *result {
                    Ok(answer) => {
                        if let Some((hint, tutor)) = answer.hint {
                            log::debug!("the tutor gives hint {}", self.hints.len() + 1);
                            self.hints.push(hint);
                            self.tutor = Some(tutor);
                        } else {
                            log::debug!("the assistant has read the explanation");
                            self.feedback = answer.parts;
                        }
                    }
                    Err(ending) => self.help_problem = Some(ending.why.into()),
                }
            }
        }
        cx.notify();
    }

    /// The assistant's current step with a way to stop it, or what went wrong.
    fn help(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(help) = &self.help {
            let row = h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(quiet(help.step.clone()).truncate()),
                )
                .children(help.stop.clone().map(|stop| {
                    button("stop-help", "Stop").on_click(cx.listener(move |_, _, _, _| stop()))
                }));
            return Some(row.into_any_element());
        }
        let problem = self.help_problem.clone()?;
        let problem = Label::new(problem)
            .size(LabelSize::Small)
            .color(Color::Warning);
        Some(problem.into_any_element())
    }

    fn in_own_words(&self, cx: &mut Context<Self>) -> AnyElement {
        let part = part("Explain it in your own words");
        let Some(field) = &self.own_words else {
            return part
                .child(
                    h_flex().child(button("own-words", "Write").on_click(cx.listener(
                        |this, _, window, cx| {
                            let field =
                                cx.new(|cx| InputField::new(window, cx, "It works because…"));
                            field.read(cx).editor().focus_handle(cx).focus(window, cx);
                            this.own_words = Some(field);
                            cx.notify();
                        },
                    ))),
                )
                .into_any_element();
        };
        part.child(field.clone())
            .child(
                h_flex().child(
                    button("read-words", "Ask the assistant")
                        .disabled(self.help.is_some())
                        .on_click(cx.listener(|this, _, _, cx| this.explain_back(cx))),
                ),
            )
            .children(self.feedback.iter().filter_map(|said| match said {
                Part::Text(text) => Some(prose(text, cx)),
                Part::Careful(text) => Some(quiet(text.clone()).into_any_element()),
                _ => None,
            }))
            .into_any_element()
    }

    fn show_solution(&mut self, cx: &mut Context<Self>) {
        if let Some(tutor) = &mut self.tutor {
            tutor.answer();
            self.solution = true;
            cx.notify();
        }
    }

    fn open_exercise(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(topic) = self.subject.topic else {
            return;
        };
        // The way to check it moves to the top, next to the file.
        self.opened = true;
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
        self.workspace
            .update(cx, |workspace, cx| {
                exercise::open(workspace, topic, window, cx);
            })
            .ok();
    }

    fn check_exercise(&mut self, cx: &mut Context<Self>) {
        let Some(topic) = self.subject.topic else {
            return;
        };
        let attempt = self
            .workspace
            .read_with(cx, |workspace, cx| exercise::attempt(workspace, topic, cx));
        let Ok(Some(attempt)) = attempt else {
            self.check = Check::Done(Outcome::NotYet("Open the exercise first.".into()));
            return cx.notify();
        };
        self.check = Check::Running;
        let checking = cx.background_spawn(async move { exercise::check(topic, &attempt) });
        self.checking = cx.spawn(async move |this, cx| {
            let outcome = checking.await;
            this.update(cx, |this, cx| {
                log::debug!("the exercise {}: {outcome:?}", topic.id);
                if let Outcome::Solved { .. } = outcome {
                    // Solved with the answer in sight is not learned (GM-AGT-33).
                    let alone = this.tutor.as_ref().map(Tutor::solved);
                    this.grade(
                        if alone == Some(Learned::Seen) {
                            Grade::Again
                        } else {
                            Grade::Good
                        },
                        cx,
                    );
                }
                this.check = Check::Done(outcome);
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    fn slider(&self, at: usize, setting: &Setting, cx: &mut Context<Self>) -> AnyElement {
        let button = |name: &'static str, icon, hint: &'static str, up: bool| {
            reach::icon_button((name, at), icon, hint)
                .icon_size(IconSize::XSmall)
                .disabled(setting.value == if up { setting.max } else { setting.min })
                .on_click(cx.listener(move |this, _, _, cx| this.step(at, up, cx)))
        };
        let less = button("less", IconName::Dash, "Less", false);
        let more = button("more", IconName::Plus, "More", true);
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .justify_between()
                    .gap_2()
                    .child(Label::new(setting.label.clone()).size(LabelSize::Small))
                    .child(
                        Label::new(setting.text.clone())
                            .size(LabelSize::Small)
                            .color(Color::Accent),
                    ),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(less)
                    .child(self.track(at, setting, cx))
                    .child(more),
            )
            .into_any_element()
    }

    fn track(&self, at: usize, setting: &Setting, cx: &mut Context<Self>) -> impl IntoElement {
        let (min, max) = (setting.min, setting.max);
        let position = share(setting.value, min, max);
        let colors = cx.theme().colors();
        let (groove, filled, ring) = (colors.border, colors.text_accent, colors.border_focused);
        let this = cx.entity().downgrade();
        let value_at = move |x: Pixels, bounds: Bounds<Pixels>| {
            let share = ((x - bounds.left()) / bounds.size.width).clamp(0., 1.);
            min + (share * (max - min) as f32).round() as i32
        };
        let bar = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let middle = bounds.center().y;
                let strip = |width: f32| {
                    Bounds::new(
                        point(bounds.left(), middle - px(2.)),
                        size(bounds.size.width * width, px(4.)),
                    )
                };
                window.paint_quad(fill(strip(1.), groove).corner_radii(px(2.)));
                window.paint_quad(fill(strip(position), filled).corner_radii(px(2.)));
                let handle = Bounds::centered_at(
                    point(bounds.left() + bounds.size.width * position, middle),
                    size(px(12.), px(12.)),
                );
                window.paint_quad(fill(handle, filled).corner_radii(px(6.)));
                let holder = this.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.button == MouseButton::Left
                        && bounds.contains(&event.position)
                    {
                        let value = value_at(event.position.x, bounds);
                        holder
                            .update(cx, |this, cx| {
                                this.held = Some(at);
                                this.set(at, value, cx);
                            })
                            .ok();
                    }
                });
                let mover = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        let value = value_at(event.position.x, bounds);
                        mover
                            .update(cx, |this, cx| {
                                if this.held == Some(at) {
                                    this.set(at, value, cx);
                                }
                            })
                            .ok();
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                    this.update(cx, |this, _| {
                        if this.held == Some(at) {
                            this.held = None;
                        }
                    })
                    .ok();
                });
            },
        )
        .size_full();
        div()
            .id(("track", at))
            .role(Role::Slider)
            .aria_label(setting.label.clone())
            .aria_min_numeric_value(f64::from(min))
            .aria_max_numeric_value(f64::from(max))
            .aria_numeric_value(f64::from(setting.value))
            .aria_value(setting.text.clone())
            .on_a11y_action(AccessibleAction::Increment, self.stepper(at, true, cx))
            .on_a11y_action(AccessibleAction::Decrement, self.stepper(at, false, cx))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                let up = match event.keystroke.key.as_str() {
                    "right" | "up" => true,
                    "left" | "down" => false,
                    _ => return,
                };
                this.step(at, up, cx);
                cx.stop_propagation();
            }))
            .tab_index(0)
            .rounded_sm()
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(move |style| style.border_color(ring))
            .h(px(20.))
            .flex_1()
            .cursor_pointer()
            .child(bar)
    }

    fn question(&self, topic: &Topic, cx: &mut Context<Self>) -> AnyElement {
        let mut part = part("Answer first").child(Label::new(topic.ask.clone()));
        if !self.answered {
            part = part.child(h_flex().child(button("answer", "Show the answer").on_click(
                cx.listener(|this, _, _, cx| {
                    this.answered = true;
                    cx.notify();
                }),
            )));
            return part.into_any_element();
        }
        part = part.child(Label::new(topic.answer.clone()).color(Color::Accent));
        match self.graded {
            Some(Grade::Again) => part.child(quiet("It comes back tomorrow.")),
            Some(_) => part.child(quiet("Noted. It comes back when it is time.")),
            None => {
                let grades = [
                    ("No", Grade::Again),
                    ("Partly", Grade::Hard),
                    ("Yes", Grade::Good),
                ];
                part.child(
                    h_flex()
                        .gap_2()
                        .child(quiet("Did you know it?"))
                        .children(grades.map(|(label, grade)| {
                            button(label, label)
                                .on_click(cx.listener(move |this, _, _, cx| this.grade(grade, cx)))
                        })),
                )
            }
        }
        .into_any_element()
    }

    fn exercise(&self, topic: &Topic, cx: &mut Context<Self>) -> AnyElement {
        let running = matches!(self.check, Check::Running);
        let outcome = match &self.check {
            Check::NotAsked => None,
            Check::Running => Some((Color::Muted, "Lean checks it…".to_owned())),
            Check::Done(Outcome::Solved { toolchain, axioms }) => Some((
                Color::Success,
                format!(
                    "Solved. Checked here by the kernel of Lean {toolchain}, {}.",
                    on(axioms)
                ),
            )),
            Check::Done(Outcome::NotYet(why)) => Some((Color::Warning, format!("Not yet: {why}"))),
            Check::Done(Outcome::Unavailable(why)) => {
                Some((Color::Error, format!("Lean cannot check it here: {why}")))
            }
        };
        part("Prove it in Lean")
            .child(quiet("Replace sorry by a proof."))
            .when(!self.opened, |part| part.child(code(topic.file.trim(), cx)))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(button("exercise", "Open").on_click(
                        cx.listener(|this, _, window, cx| this.open_exercise(window, cx)),
                    ))
                    .child(
                        button("check", "Check")
                            .disabled(running)
                            .on_click(cx.listener(|this, _, _, cx| this.check_exercise(cx))),
                    )
                    .when(self.hints.len() < topic.hints.len(), |row| {
                        row.child(
                            button(
                                "hint",
                                if self.hints.is_empty() {
                                    "Hint"
                                } else {
                                    "Next hint"
                                },
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.hint(cx))),
                        )
                        .child(
                            button("hint-for-attempt", "Hint for my attempt")
                                .disabled(self.help.is_some())
                                .tooltip(Tooltip::text(
                                    "The assistant reads your attempt and gives the next hint",
                                ))
                                .on_click(cx.listener(|this, _, _, cx| this.hint_for_attempt(cx))),
                        )
                    })
                    .when(!self.solution, |row| {
                        row.child(
                            button("solution", "Show a solution")
                                .on_click(cx.listener(|this, _, _, cx| this.show_solution(cx))),
                        )
                    }),
            )
            .children(
                outcome.map(|(color, text)| Label::new(text).size(LabelSize::Small).color(color)),
            )
            .children(
                self.hints
                    .iter()
                    .enumerate()
                    .map(|(at, hint)| prose(&format!("Hint {}. {}", at + 1, hint.text), cx)),
            )
            .when(self.solution, |part| {
                part.child(code(topic.solution.trim(), cx)).child(quiet(
                    "Solved like this it counts as seen, and comes back tomorrow.",
                ))
            })
            .into_any_element()
    }
}

/// The nearest value that the slider can have.
fn snap(setting: &Setting, value: i32) -> i32 {
    let step = setting.step.max(1);
    let steps = (value - setting.min + step / 2).div_euclid(step);
    (setting.min + steps * step).clamp(setting.min, setting.max)
}

fn share(value: i32, min: i32, max: i32) -> f32 {
    (value - min) as f32 / (max - min).max(1) as f32
}

/// The axioms of a proof, in words.
pub(crate) fn on(axioms: &[String]) -> String {
    if axioms.is_empty() {
        "without axioms".to_owned()
    } else {
        format!("on the axioms {}", axioms.join(", "))
    }
}

fn part(title: &'static str) -> Div {
    v_flex()
        .gap_2()
        .child(Label::new(title).size(LabelSize::Small).color(Color::Muted))
}

fn quiet(text: impl Into<SharedString>) -> Label {
    Label::new(text).size(LabelSize::Small).color(Color::Muted)
}

fn button(id: &'static str, label: &'static str) -> Button {
    reach::button(id, label)
        .style(ButtonStyle::Outlined)
        .label_size(LabelSize::Small)
}

pub(crate) fn code(text: &str, cx: &App) -> AnyElement {
    let colors = cx.theme().colors();
    let drawn = div()
        .p_2()
        .rounded_md()
        .border_1()
        .border_color(colors.border)
        .bg(colors.editor_background)
        .text_size(px(12.))
        .font_buffer(cx)
        .child(SharedString::from(text.to_owned()));
    reach::said(text.to_owned(), drawn)
}

impl Render for Study {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sliders: Vec<AnyElement> = (0..self.settings.len())
            .map(|at| self.slider(at, &self.settings[at], cx))
            .collect();
        let topic = self.subject.topic;
        let question = topic.map(|topic| self.question(topic, cx));
        let exercise = topic.map(|topic| self.exercise(topic, cx));
        let own_words = topic.map(|_| self.in_own_words(cx));
        let help = self.help(cx);
        let (above, below) = if self.opened {
            (exercise, None)
        } else {
            (None, exercise)
        };
        let trouble = Learner::global(cx).read(cx).problem();
        let border = cx.theme().colors().border;
        v_flex()
            .id("study")
            .size_full()
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .p_4()
            .gap_4()
            .border_l_1()
            .border_t_1()
            .border_color(border)
            .bg(cx.theme().colors().panel_background)
            .children(above.map(|exercise| {
                v_flex()
                    .gap_4()
                    .child(exercise)
                    .child(Divider::horizontal())
            }))
            .children(topic.map(|topic| part("The idea").child(Label::new(topic.idea.clone()))))
            .child(
                part("Change something")
                    .children(topic.map(|topic| Label::new(topic.change.clone())))
                    .children(sliders),
            )
            .children(
                self.problem
                    .clone()
                    .or(trouble)
                    .map(|problem| Label::new(problem).color(Color::Error)),
            )
            .children(help)
            .children(question)
            .children(own_words)
            .children(topic.map(|topic| {
                v_flex()
                    .gap_4()
                    .child(Divider::horizontal())
                    .child(part("The statement").child(code(topic.formal.trim(), cx)))
            }))
            .children(below)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lesson that the window cannot draw in full would hide a part of the idea.
    #[test]
    fn every_lesson_can_be_drawn_and_every_slider_lands_on_its_values() {
        for lesson in gm_explore::all() {
            let subject = Subject {
                lesson,
                topic: None,
            };
            let scene = Arc::new(subject.scene().unwrap());
            let drawing = gm_native::Drawing::new(scene.clone());
            assert!(
                drawing.not_drawn().is_empty(),
                "{}: {:?}",
                scene.id,
                drawing.not_drawn()
            );
            for setting in lesson.settings(&BTreeMap::new()).unwrap() {
                assert_eq!(snap(&setting, setting.min - 5), setting.min);
                assert_eq!(snap(&setting, setting.value), setting.value);
                assert!(snap(&setting, i32::from(u16::MAX)) <= setting.max);
            }
        }
    }
}
