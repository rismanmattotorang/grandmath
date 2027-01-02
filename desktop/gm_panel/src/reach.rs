//! What a mouse can press, Tab reaches too, and what eyes read, a screen reader can say
//! (`GM-A11Y-1`, `GM-A11Y-4`). Zed's own labels have no place in the tree that screen readers
//! walk, so the panels use these instead.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use gpui::accesskit::Live;
use gpui::{
    AnyElement, App, Context, FocusHandle, FontWeight, KeyBinding, Role, Stateful, Window, actions,
};
use ui::{Tooltip, prelude::*};
use workspace::Workspace;

actions!(
    grandmath,
    [
        /// Goes to the next control.
        FocusNext,
        /// Goes to the control before.
        FocusPrevious,
    ]
);

/// Inside of these Tab walks through the controls.
const CONTEXTS: [&str; 6] = [
    "GrandMathAtlas",
    "GrandMathStage",
    "GrandMathLens",
    "GrandMathAssistant",
    "GrandMathMap",
    "GrandMathGraph",
];
/// Around controls in a place where Space and Enter have another meaning.
pub(crate) const CONTROLS: &str = "GrandMathControls";

pub(crate) fn bind_keys(cx: &mut App) {
    for context in CONTEXTS {
        // A text field inside would keep Tab for itself.
        for context in [context.to_owned(), format!("{context} > Editor")] {
            cx.bind_keys([
                KeyBinding::new("tab", FocusNext, Some(&context)),
                KeyBinding::new("shift-tab", FocusPrevious, Some(&context)),
            ]);
        }
    }
}

pub(crate) fn register(workspace: &mut Workspace, _: &mut Context<Workspace>) {
    workspace.register_action(|_, _: &FocusNext, window, cx| window.focus_next(cx));
    workspace.register_action(|_, _: &FocusPrevious, window, cx| window.focus_prev(cx));
}

pub(crate) fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id, label).tab_index(0_isize)
}

/// A button without words says its name to the mouse and to a screen reader.
pub(crate) fn icon_button(
    id: impl Into<ElementId>,
    icon: IconName,
    name: &'static str,
) -> IconButton {
    IconButton::new(id, icon)
        .tab_index(0_isize)
        .aria_label(name)
        .tooltip(Tooltip::text(name))
}

/// Something larger that can be pressed, such as a card.
pub(crate) fn pressed(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let ring = cx.theme().colors().border_focused;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(name)
        .tab_index(0)
        .cursor_pointer()
        .focus_visible(move |style| style.border_color(ring))
}

/// Whether Enter is for a button that Tab has reached, and not for the text field of a panel or
/// for the panel itself. It then goes on to the button.
pub(crate) fn meant_for_control(panel: &FocusHandle, window: &Window, cx: &mut App) -> bool {
    let typing = window
        .context_stack()
        .iter()
        .any(|context| context.contains("Editor"));
    let control = !typing && !panel.is_focused(window);
    if control {
        cx.propagate();
    }
    control
}

/// GPUI keeps the drawing of a panel that has not changed, but forgets what it said to a screen
/// reader, and the panel would fall silent after its first frame. Asked during a draw, this marks
/// the panel as changed for the next frame and causes none by itself.
pub(crate) fn stay_in_tree<T: 'static>(window: &Window, cx: &mut Context<T>) {
    if window.is_a11y_active() {
        cx.notify();
    }
}

/// Gives words to something that draws them in its own way.
pub(crate) fn said(words: impl Into<SharedString>, drawn: impl IntoElement) -> AnyElement {
    spoken(Role::Label, words.into(), drawn).into_any_element()
}

/// A message that a screen reader says by itself when it appears or changes.
pub(crate) fn announced(
    id: impl Into<ElementId>,
    words: impl Into<SharedString>,
    drawn: impl IntoElement,
) -> AnyElement {
    div()
        .id(id)
        .role(Role::Status)
        .aria_label(words)
        .a11y_synthetic_children(|tree| tree.parent_node().set_live(Live::Polite))
        .child(drawn)
        .into_any_element()
}

fn spoken(role: Role, words: SharedString, drawn: impl IntoElement) -> Stateful<Div> {
    // The same words twice in one place would be said once, which is no loss.
    let mut hash = DefaultHasher::new();
    words.hash(&mut hash);
    div()
        .id(("words", hash.finish()))
        .role(role)
        // The name of a plain text is its value; everything else has a name of its own.
        .map(|this| match role {
            Role::Label => this.aria_value(words),
            _ => this.aria_label(words),
        })
        .child(drawn)
}

/// Zed's label, with a place in the tree of a screen reader.
#[derive(IntoElement)]
pub(crate) struct Label {
    words: SharedString,
    drawn: ui::Label,
}

impl Label {
    pub(crate) fn new(words: impl Into<SharedString>) -> Self {
        let words = words.into();
        Self {
            drawn: ui::Label::new(words.clone()),
            words,
        }
    }

    fn with(mut self, change: impl FnOnce(ui::Label) -> ui::Label) -> Self {
        self.drawn = change(self.drawn);
        self
    }

    pub(crate) fn size(self, size: LabelSize) -> Self {
        self.with(|label| label.size(size))
    }

    pub(crate) fn color(self, color: Color) -> Self {
        self.with(|label| label.color(color))
    }

    pub(crate) fn weight(self, weight: FontWeight) -> Self {
        self.with(|label| label.weight(weight))
    }

    pub(crate) fn truncate(self) -> Self {
        self.with(LabelCommon::truncate)
    }

    pub(crate) fn truncate_start(self) -> Self {
        self.with(ui::Label::truncate_start)
    }
}

impl RenderOnce for Label {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        if window.is_a11y_active() {
            let words = self.words;
            spoken(Role::Label, words, self.drawn)
                .min_w_0()
                .into_any_element()
        } else {
            self.drawn.into_any_element()
        }
    }
}

/// The name of a panel or of a part of it.
pub(crate) fn headline(words: impl Into<SharedString>, size: HeadlineSize) -> impl IntoElement {
    let words = words.into();
    spoken(
        Role::Heading,
        words.clone(),
        Headline::new(words).size(size),
    )
}
