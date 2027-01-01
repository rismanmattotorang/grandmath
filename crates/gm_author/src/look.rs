//! The layout check (`GM-AGT-22`): looks at a scene at the start, the middle and the end
//! of every step and reports what a reader would stumble over. Plain geometry, no model.

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use gm_scene::{Data, Kind, Node, Prop, Role, Scene, Track};

use crate::measure::{
    CODE_LINE, TEXT_LINE, code_width, count, formula_size, narrow, share, text_width,
};

/// What is wrong, with which node, and when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub node: String,
    pub tick: i32,
    pub trouble: Trouble,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trouble {
    /// Text that reaches over the edge of the canvas.
    Outside,
    /// Text on top of other text.
    Covers(String),
    /// A label that is wider than its box.
    LabelTooWide(String),
    /// A shape with neither a fill nor a stroke, which nobody can see.
    NoRole,
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            node,
            tick,
            trouble,
        } = self;
        match trouble {
            Trouble::Outside => write!(formatter, "{node} reaches outside the picture at {tick}"),
            Trouble::Covers(other) => write!(formatter, "{node} covers {other} at {tick}"),
            Trouble::LabelTooWide(label) => {
                write!(
                    formatter,
                    "the label {label:?} in {node} is wider than its box"
                )
            }
            Trouble::NoRole => write!(formatter, "{node} has no colour"),
        }
    }
}

/// A node below this share of opacity is on its way in or out.
const VISIBLE: i64 = 300;

#[derive(Clone, Copy, Debug)]
struct Area {
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
}

impl Area {
    fn overlaps(&self, other: &Self) -> bool {
        // Letters do not fill their line, so lines may touch.
        let slack = |area: &Self| (area.bottom - area.top) / 8;
        let slack = slack(self).min(slack(other));
        self.left + slack < other.right
            && other.left + slack < self.right
            && self.top + slack < other.bottom
            && other.top + slack < self.bottom
    }
}

/// Where a node is, after its parents: a shift, a scale and an opacity, both per mille.
#[derive(Clone, Copy)]
struct Place {
    x: i64,
    y: i64,
    scale: i64,
    opacity: i64,
}

/// Reports each problem once, at the first tick where it shows.
pub fn check_layout(scene: &Scene) -> Vec<Problem> {
    let look = Look::new(scene);
    let mut problems = look.timeless();
    let mut known: BTreeSet<(usize, Trouble)> = BTreeSet::new();
    for tick in ticks(scene) {
        let mut areas: Vec<(usize, Area)> = Vec::new();
        for index in 0..scene.nodes.len() {
            let place = look.place(index, tick);
            if place.opacity >= VISIBLE {
                areas.extend(look.texts(index, tick).into_iter().map(|[x, y, w, h]| {
                    let at = |base: i64, value: i32| {
                        base + (i64::from(value) * place.scale).div_euclid(1000)
                    };
                    let area = Area {
                        left: at(place.x, x),
                        top: at(place.y, y),
                        right: at(place.x, x.saturating_add(w)),
                        bottom: at(place.y, y.saturating_add(h)),
                    };
                    (index, area)
                }));
            }
        }
        let mut report = |node: usize, trouble: Trouble| {
            if known.insert((node, trouble.clone())) {
                problems.push(Problem {
                    node: scene.nodes[node].id.clone(),
                    tick,
                    trouble,
                });
            }
        };
        for (at, (node, area)) in areas.iter().enumerate() {
            if area.left < 0
                || area.top < 0
                || area.right > i64::from(scene.canvas.w)
                || area.bottom > i64::from(scene.canvas.h)
            {
                report(*node, Trouble::Outside);
            }
            for (other, below) in &areas[..at] {
                if other != node && area.overlaps(below) {
                    report(*node, Trouble::Covers(scene.nodes[*other].id.clone()));
                }
            }
        }
    }
    problems
}

/// The start, the middle and the end of every step.
fn ticks(scene: &Scene) -> BTreeSet<i32> {
    let mut ticks = BTreeSet::new();
    for (at, step) in scene.steps.iter().enumerate() {
        let end = scene
            .steps
            .get(at + 1)
            .map_or(scene.duration, |next| next.t - 1)
            .max(step.t);
        ticks.extend([step.t, step.t + (end - step.t) / 2, end]);
    }
    ticks
}

struct Look<'scene> {
    scene: &'scene Scene,
    tracks: Vec<Vec<&'scene Track>>,
    parents: Vec<Option<usize>>,
    data: Vec<Option<Data>>,
    formulas: HashMap<usize, [i32; 2]>,
}

impl<'scene> Look<'scene> {
    fn new(scene: &'scene Scene) -> Self {
        let positions: HashMap<&str, usize> = scene
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id.as_str(), index))
            .collect();
        let mut tracks = vec![Vec::new(); scene.nodes.len()];
        for track in &scene.tracks {
            if let Some(node) = positions.get(track.node.as_str()) {
                tracks[*node].push(track);
            }
        }
        let parents = scene
            .nodes
            .iter()
            .map(|node| {
                node.parent
                    .as_deref()
                    .and_then(|id| positions.get(id).copied())
            })
            .collect();
        let data: Vec<Option<Data>> = scene
            .nodes
            .iter()
            .map(|node| node.typed_data().ok())
            .collect();
        let formulas = scene
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| {
                let size = node.size.unwrap_or(DEFAULT_TEXT);
                let tex = match (&node.kind, &data[index]) {
                    (Kind::Math, _) => node.text.clone()?,
                    (Kind::Matrix, Some(Data::Matrix(matrix))) => matrix.tex(),
                    _ => return None,
                };
                Some((index, formula_size(&tex, size)?))
            })
            .collect();
        Self {
            scene,
            tracks,
            parents,
            data,
            formulas,
        }
    }

    fn value(&self, index: usize, prop: Prop, tick: i32, missing: i32) -> i64 {
        let node: &Node = &self.scene.nodes[index];
        i64::from(
            self.tracks[index]
                .iter()
                .find(|track| track.prop == prop)
                .map(|track| track.value_at(tick))
                .or_else(|| node.field(prop))
                .unwrap_or(missing),
        )
    }

    fn place(&self, index: usize, tick: i32) -> Place {
        let mut place = Place {
            x: 0,
            y: 0,
            scale: 1000,
            opacity: 1000,
        };
        let mut next = Some(index);
        while let Some(index) = next {
            let scale = self.value(index, Prop::Scale, tick, 1000);
            place.x = self.value(index, Prop::X, tick, 0) + (place.x * scale).div_euclid(1000);
            place.y = self.value(index, Prop::Y, tick, 0) + (place.y * scale).div_euclid(1000);
            place.scale = (place.scale * scale).div_euclid(1000);
            place.opacity =
                (place.opacity * self.value(index, Prop::Opacity, tick, 1000)).div_euclid(1000);
            next = self.parents[index];
        }
        // The node's own scale acts around its place, so it does not move the place.
        place
    }

    /// The boxes of the texts of a node, around its own place: x, y, width, height.
    fn texts(&self, index: usize, tick: i32) -> Vec<[i32; 4]> {
        let node = &self.scene.nodes[index];
        let size = node.size.unwrap_or(DEFAULT_TEXT);
        let words = node.text.as_deref().unwrap_or_default();
        let rows = count(words.lines().count());
        match (&node.kind, &self.data[index]) {
            (Kind::Text, _) if !words.trim().is_empty() => {
                let width = words.lines().map(|line| text_width(line, size)).max();
                vec![[0, 0, width.unwrap_or(0), rows * share(size, TEXT_LINE)]]
            }
            (Kind::Code, _) if !words.trim().is_empty() => {
                let width = words.lines().map(|line| line.chars().count()).max();
                let width = code_width(width.unwrap_or(0), size);
                vec![[0, 0, width, rows * share(size, CODE_LINE)]]
            }
            (Kind::Math | Kind::Matrix, _) => self
                .formulas
                .get(&index)
                .map(|[w, h]| [0, 0, *w, *h])
                .into_iter()
                .collect(),
            (Kind::Graph, Some(Data::Graph(graph))) => graph
                .vertices
                .iter()
                .map(|vertex| [vertex.x, vertex.y, vertex.w, vertex.h])
                .collect(),
            (Kind::Chart, Some(Data::Chart(_))) => {
                let side = |prop| narrow(self.value(index, prop, tick, 0));
                // Room for the numbers beside the axes.
                vec![[0, 0, side(Prop::W), side(Prop::H).saturating_add(size * 2)]]
            }
            _ => Vec::new(),
        }
    }

    /// What does not depend on the tick.
    fn timeless(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (index, node) in self.scene.nodes.iter().enumerate() {
            let unseen = |role: Option<Role>| role.is_none_or(|role| role == Role::None);
            let mut report = |trouble| {
                problems.push(Problem {
                    node: node.id.clone(),
                    tick: 0,
                    trouble,
                });
            };
            if matches!(node.kind, Kind::Rect | Kind::Circle | Kind::Path)
                && unseen(node.fill)
                && unseen(node.stroke)
            {
                report(Trouble::NoRole);
            }
            if let Some(Data::Graph(graph)) = &self.data[index] {
                let size = node.size.unwrap_or(DEFAULT_TEXT);
                for vertex in &graph.vertices {
                    if text_width(&vertex.label, size) > vertex.w {
                        report(Trouble::LabelTooWide(vertex.label.clone()));
                    }
                }
            }
        }
        problems
    }
}

const DEFAULT_TEXT: i32 = 24_000;
