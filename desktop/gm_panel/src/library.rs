//! One library in the Atlas: search, the main theorems, and the modules as a tree.

use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use gm_index::{Declaration, Kind, ModuleId};
use gm_layout::{ClusterId, Clusters};
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, IntoElement, Render, ScrollStrategy,
    SharedString, Subscription, Task, UniformListScrollHandle, Window, uniform_list,
};
use ui::{ListItem, ListItemSpacing, Tooltip, prelude::*};
use ui_input::{ErasedEditorEvent, InputField};

use crate::catalog::Shelf;
use crate::reach::{self, Label};

const MOST_FOUND: usize = 200;
const FIRST_GOALS: usize = 8;

/// What the learner asks for here. The Atlas carries it out.
pub(crate) enum Wish {
    Animate(Declaration),
    Map,
    /// The graph, of the whole library or around one declaration.
    Graph(Option<Declaration>),
    Back,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Row {
    Heading(SharedString),
    Note(SharedString),
    Declaration {
        found: Declaration,
        depth: usize,
    },
    MoreGoals(usize),
    /// A folder or a module.
    Cluster {
        cluster: ClusterId,
        depth: usize,
    },
}

impl Row {
    fn can_be_chosen(&self) -> bool {
        !matches!(self, Self::Heading(_) | Self::Note(_))
    }
}

pub(crate) struct LibraryView {
    shelf: Arc<Shelf>,
    search: Entity<InputField>,
    /// What the search found, if there is one.
    found: Option<Vec<Declaration>>,
    searching: Task<()>,
    open: HashSet<ClusterId>,
    all_goals: bool,
    rows: Vec<Row>,
    chosen: Option<usize>,
    scroll: UniformListScrollHandle,
    _typing: Subscription,
}

impl EventEmitter<Wish> for LibraryView {}

impl LibraryView {
    pub fn new(shelf: Arc<Shelf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| {
            InputField::new(window, cx, "Search by name").start_icon(IconName::MagnifyingGlass)
        });
        let this = cx.entity().downgrade();
        let editor = search.read(cx).editor().clone();
        let typing = editor.subscribe(
            Box::new(move |event, _, cx| {
                if event == ErasedEditorEvent::BufferEdited {
                    this.update(cx, |this, cx| this.search(cx)).ok();
                }
            }),
            window,
            cx,
        );
        editor.focus_handle(cx).focus(window, cx);
        let open = HashSet::from([gm_author::start(&shelf.clusters)]);
        let mut view = Self {
            shelf,
            search,
            found: None,
            searching: Task::ready(()),
            open,
            all_goals: false,
            rows: Vec::new(),
            chosen: None,
            scroll: UniformListScrollHandle::new(),
            _typing: typing,
        };
        view.arrange();
        view
    }

    pub fn shelf(&self) -> &Arc<Shelf> {
        &self.shelf
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).text(cx);
        if query.trim().is_empty() {
            self.searching = Task::ready(());
            self.show(None, cx);
            return;
        }
        let shelf = self.shelf.clone();
        let looking = cx.background_spawn(async move { shelf.library.search(&query, MOST_FOUND) });
        // A newer search replaces this one.
        self.searching = cx.spawn(async move |this, cx| {
            let found = looking.await;
            this.update(cx, |this, cx| {
                log::debug!("the search found {} names", found.len());
                this.show(Some(found), cx);
            })
            .ok();
        });
    }

    fn show(&mut self, found: Option<Vec<Declaration>>, cx: &mut Context<Self>) {
        self.found = found;
        self.arrange();
        self.chosen = self
            .found
            .is_some()
            .then(|| self.rows.iter().position(Row::can_be_chosen))
            .flatten();
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn arrange(&mut self) {
        self.rows = match &self.found {
            Some(found) => found_rows(found),
            None => browse_rows(&self.shelf, &self.open, self.all_goals),
        };
    }

    pub fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let allowed = |at: &usize| self.rows.get(*at).is_some_and(Row::can_be_chosen);
        let next = match (self.chosen, forward) {
            (Some(now), true) => (now + 1..self.rows.len()).find(allowed),
            (Some(now), false) => (0..now).rev().find(allowed),
            (None, _) => (0..self.rows.len()).find(allowed),
        };
        if let Some(next) = next {
            self.chosen = Some(next);
            self.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    pub fn confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(at) = self.chosen {
            self.choose(at, cx);
        }
    }

    fn choose(&mut self, at: usize, cx: &mut Context<Self>) {
        self.chosen = Some(at);
        match self.rows.get(at) {
            Some(Row::Declaration { found, .. }) => cx.emit(Wish::Animate(found.clone())),
            Some(Row::MoreGoals(_)) => {
                self.all_goals = true;
                self.arrange();
            }
            Some(Row::Cluster { cluster, .. }) => {
                let cluster = *cluster;
                if !self.open.remove(&cluster) {
                    self.open.insert(cluster);
                }
                self.arrange();
            }
            Some(Row::Heading(_) | Row::Note(_)) | None => {}
        }
        cx.notify();
    }

    fn row(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.rows.get(at) else {
            return div().into_any_element();
        };
        let item = ListItem::new(("row", at))
            .spacing(ListItemSpacing::Dense)
            .toggle_state(self.chosen == Some(at));
        let item = match row {
            Row::Heading(text) => item.selectable(false).child(
                Label::new(text.clone())
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            ),
            Row::Note(text) => item
                .selectable(false)
                .child(Label::new(text.clone()).color(Color::Muted)),
            Row::MoreGoals(number) => item.child(
                Label::new(format!("Show {number} more"))
                    .size(LabelSize::Small)
                    .color(Color::Accent),
            ),
            Row::Declaration { found, depth } => {
                let module = self.shelf.library.module_name(found.module);
                let hint = format!("{} {} in {module}", found.kind.word(), found.name);
                let about = found.clone();
                item.indent_level(*depth)
                    .start_slot(kind_mark(found.kind))
                    .child(
                        h_flex()
                            .min_w_0()
                            .gap_2()
                            .child(
                                Label::new(found.name.clone())
                                    .size(LabelSize::Small)
                                    .truncate_start(),
                            )
                            // Several modules may declare the same name.
                            .when(self.found.is_some(), |row| {
                                row.child(
                                    Label::new(module.to_owned())
                                        .size(LabelSize::XSmall)
                                        .color(Color::Muted)
                                        .truncate(),
                                )
                            }),
                    )
                    .end_slot(
                        reach::icon_button(("graph", at), IconName::GitGraph, "What belongs to it")
                            .icon_size(IconSize::XSmall)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.stop_propagation();
                                cx.emit(Wish::Graph(Some(about.clone())));
                            })),
                    )
                    .show_end_slot_on_hover()
                    .tooltip(Tooltip::text(hint))
            }
            Row::Cluster { cluster, depth } => {
                let about = self.shelf.clusters.get(*cluster);
                let name = about.name.rsplit('.').next().unwrap_or_default();
                let number = match about.leaf {
                    Some(_) => None,
                    None => Some(
                        Label::new(about.count.to_string())
                            .size(LabelSize::XSmall)
                            .color(Color::Muted),
                    ),
                };
                // The arrow sits in the space before the name.
                item.indent_level(*depth + 1)
                    .toggle(self.open.contains(cluster))
                    .always_show_disclosure_icon(true)
                    .on_toggle(cx.listener(move |this, _, _, cx| this.choose(at, cx)))
                    .child(
                        Label::new(name.to_owned())
                            .size(LabelSize::Small)
                            .truncate(),
                    )
                    .end_slot::<Label>(number)
                    .tooltip(Tooltip::text(about.name.clone()))
            }
        };
        item.on_click(cx.listener(move |this, _, _, cx| this.choose(at, cx)))
            .into_any_element()
    }
}

/// A letter for the kind, in the colour that the same kind has in pictures.
fn kind_mark(kind: Kind) -> Label {
    let (letter, color) = match kind {
        Kind::Theorem | Kind::Lemma => ("T", Color::Accent),
        Kind::Axiom => ("A", Color::Warning),
        _ => ("D", Color::Muted),
    };
    Label::new(letter).size(LabelSize::XSmall).color(color)
}

fn found_rows(found: &[Declaration]) -> Vec<Row> {
    let heading = match found.len() {
        0 => return vec![Row::Note("No name has all of these words.".into())],
        1 => "1 name".to_owned(),
        MOST_FOUND => format!("The first {MOST_FOUND} names"),
        number => format!("{number} names"),
    };
    let rows = found.iter().map(|found| Row::Declaration {
        found: found.clone(),
        depth: 0,
    });
    std::iter::once(Row::Heading(heading.into()))
        .chain(rows)
        .collect()
}

fn browse_rows(shelf: &Shelf, open: &HashSet<ClusterId>, all_goals: bool) -> Vec<Row> {
    let mut rows = Vec::new();
    if !shelf.goals.is_empty() {
        let shown = if all_goals {
            shelf.goals.len()
        } else {
            FIRST_GOALS.min(shelf.goals.len())
        };
        let count = shelf.goals.len();
        rows.push(Row::Heading(format!("Main theorems ({count})").into()));
        rows.extend(shelf.goals[..shown].iter().map(|found| Row::Declaration {
            found: found.clone(),
            depth: 0,
        }));
        if shown < count {
            rows.push(Row::MoreGoals(count - shown));
        }
    }
    rows.push(Row::Heading("Modules".into()));
    let declarations = |module: usize| -> Vec<Declaration> {
        u32::try_from(module).map_or_else(
            |_| Vec::new(),
            |module| shelf.library.declarations(ModuleId(module)).collect(),
        )
    };
    tree(
        &shelf.clusters,
        open,
        &declarations,
        ClusterId(0),
        0,
        &mut rows,
    );
    rows
}

fn tree(
    clusters: &Clusters,
    open: &HashSet<ClusterId>,
    declarations: &dyn Fn(usize) -> Vec<Declaration>,
    parent: ClusterId,
    depth: usize,
    rows: &mut Vec<Row>,
) {
    for child in &clusters.get(parent).children {
        rows.push(Row::Cluster {
            cluster: *child,
            depth,
        });
        if !open.contains(child) {
            continue;
        }
        match clusters.get(*child).leaf {
            Some(module) => {
                let found = declarations(module);
                rows.extend(found.into_iter().map(|found| Row::Declaration {
                    found,
                    depth: depth + 1,
                }));
            }
            None => tree(clusters, open, declarations, *child, depth + 1, rows),
        }
    }
}

impl Render for LibraryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let statistics = self.shelf.library.statistics();
        let about = format!(
            "{} modules, {} declarations",
            statistics.modules, statistics.declarations
        );
        let list = uniform_list(
            "library",
            self.rows.len(),
            cx.processor(|this, range: Range<usize>, _, cx| {
                range.map(|at| this.row(at, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        v_flex()
            .size_full()
            .gap_2()
            .child(
                h_flex()
                    .px_3()
                    .pt_3()
                    .gap_1()
                    .child(
                        reach::icon_button("back", IconName::ArrowLeft, "Back to the Atlas")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Wish::Back))),
                    )
                    .child(div().flex_1().min_w_0().child(reach::headline(
                        self.shelf.title.clone(),
                        HeadlineSize::Small,
                    )))
                    .child(
                        reach::button("map", "Map")
                            .style(ButtonStyle::Outlined)
                            .start_icon(Icon::new(IconName::ListTree).size(IconSize::XSmall))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Wish::Map))),
                    )
                    .child(
                        reach::button("graph", "Graph")
                            .style(ButtonStyle::Outlined)
                            .start_icon(Icon::new(IconName::GitGraph).size(IconSize::XSmall))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Wish::Graph(None)))),
                    ),
            )
            .child(
                v_flex()
                    .px_3()
                    .gap_2()
                    .child(
                        Label::new(about)
                            .size(LabelSize::XSmall)
                            .color(Color::Muted),
                    )
                    .child(self.search.clone()),
            )
            .child(div().flex_1().min_h_0().px_1().child(list))
            .child(
                div().px_3().pb_2().child(
                    Label::new("From source text. What is claimed here was not checked here.")
                        .size(LabelSize::XSmall)
                        .color(Color::Muted),
                ),
            )
    }
}

/// So that the search field keeps the keyboard.
impl gpui::Focusable for LibraryView {
    fn focus_handle(&self, cx: &App) -> gpui::FocusHandle {
        self.search.read(cx).editor().focus_handle(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tree_shows_what_is_open_and_nothing_else() {
        let clusters = Clusters::new(["A", "A.B", "A.C.D", "E"]);
        let none = |_| Vec::new();
        let names = |open: &[&str]| {
            let open = open
                .iter()
                .filter_map(|name| clusters.named(name))
                .collect();
            let mut rows = Vec::new();
            tree(&clusters, &open, &none, ClusterId(0), 0, &mut rows);
            rows.iter()
                .filter_map(|row| match row {
                    Row::Cluster { cluster, depth } => {
                        Some(format!("{depth}{}", clusters.get(*cluster).name))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&[]), ["0A", "0E"]);
        assert_eq!(names(&["A.C"]), ["0A", "0E"]);
        assert_eq!(names(&["A"]), ["0A", "1A", "1A.B", "1A.C", "0E"]);
        assert_eq!(names(&["A", "A.C"]).len(), 6);
    }
}
