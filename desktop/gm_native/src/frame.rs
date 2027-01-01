//! What a scene looks like at a tick. Everything here is in milli-units of the canvas and
//! can be tested without a window.

use std::collections::HashMap;
use std::sync::Arc;

use gm_scene::{Chart, Data, Form, Graph, Kind, Matrix, Node, Prop, Role, Scene, Track};

use crate::code::Piece;
use crate::composite::{self, Listing};
use crate::formula::Formula;
use crate::geometry::{Affine, Outline, Vector, leave};

pub(crate) const DEFAULT_STROKE_WIDTH: i32 = 2_000;
const DEFAULT_TEXT_SIZE: i32 = 24_000;
/// An arrow's head is this many stroke widths long, and never smaller than the minimum.
const HEAD_WIDTHS: f32 = 5.;
const HEAD_MINIMUM: f32 = 12_000.;

/// A scene with everything prepared that does not depend on time.
pub struct Drawing {
    scene: Arc<Scene>,
    /// For each node, its tracks as positions in `scene.tracks`.
    tracks: Vec<Vec<usize>>,
    parents: Vec<Option<usize>>,
    /// Node positions with every parent before its children.
    parents_first: Vec<usize>,
    ends: Vec<(Option<usize>, Option<usize>)>,
    parts: HashMap<usize, Parts>,
    not_drawn: Vec<NotDrawn>,
}

/// What a node needs besides its fields, worked out once.
enum Parts {
    Formula(Formula),
    Listing(Listing),
    Graph(Graph),
    Chart(Chart),
}

/// A node that this renderer cannot draw. The stage says so instead of hiding it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotDrawn {
    pub node: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub placed: Vec<Placed>,
}

/// One thing to paint, later ones on top.
#[derive(Clone, Debug, PartialEq)]
pub enum Placed {
    /// An upright rectangle or a circle with its whole outline. GPUI draws these without
    /// cutting them into triangles, which is several times faster than an outline.
    Rectangle {
        at: Vector,
        size: Vector,
        corner: f32,
        fill: Role,
        stroke: Role,
        stroke_width: f32,
        opacity: f32,
    },
    Fill {
        outline: Outline,
        role: Role,
        /// A formula and not a shape.
        letters: bool,
        opacity: f32,
    },
    Stroke {
        outline: Outline,
        role: Role,
        width: f32,
        opacity: f32,
    },
    /// Text stays upright: GPUI shapes it and has no turned text. `at` is the top of the
    /// text, at its left edge, middle or right edge.
    Text {
        text: String,
        at: Vector,
        size: f32,
        align: Align,
        face: Face,
        /// The colours from the start of each line.
        colours: Vec<Piece>,
        opacity: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Interface,
    /// Every character has the same width.
    Code,
}

/// A shape of a node that has several, around the node's origin.
pub(crate) enum Mark {
    Box {
        at: Vector,
        size: Vector,
        corner: f32,
        fill: Option<(Role, f32)>,
        stroke: Option<(Role, f32)>,
    },
    Line {
        outline: Outline,
        role: Role,
        width: f32,
        opacity: f32,
    },
    Text {
        text: String,
        at: Vector,
        size: f32,
        align: Align,
        face: Face,
        colours: Vec<Piece>,
    },
}

impl Drawing {
    pub fn new(scene: Arc<Scene>) -> Self {
        let positions: HashMap<&str, usize> = scene
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id.as_str(), index))
            .collect();
        let find = |id: &Option<String>| id.as_deref().and_then(|id| positions.get(id).copied());
        let mut tracks = vec![Vec::new(); scene.nodes.len()];
        for (index, track) in scene.tracks.iter().enumerate() {
            if let Some(node) = positions.get(track.node.as_str()) {
                tracks[*node].push(index);
            }
        }
        let parents: Vec<Option<usize>> =
            scene.nodes.iter().map(|node| find(&node.parent)).collect();
        let ends = scene
            .nodes
            .iter()
            .map(|node| (find(&node.from), find(&node.to)))
            .collect();
        let mut prepared = HashMap::new();
        let mut not_drawn = Vec::new();
        for (index, node) in scene.nodes.iter().enumerate() {
            match parts(node) {
                Ok(Some(found)) => {
                    prepared.insert(index, found);
                }
                Ok(None) => {}
                Err(reason) => not_drawn.push(NotDrawn {
                    node: node.id.clone(),
                    reason,
                }),
            }
        }
        Self {
            parents_first: parents_first(&parents),
            tracks,
            parents,
            ends,
            parts: prepared,
            not_drawn,
            scene,
        }
    }

    pub fn scene(&self) -> &Arc<Scene> {
        &self.scene
    }

    pub fn not_drawn(&self) -> &[NotDrawn] {
        &self.not_drawn
    }

    /// The picture at `tick`. It depends on nothing else.
    pub fn frame(&self, tick: i32) -> Frame {
        let states: Vec<State> = self
            .scene
            .nodes
            .iter()
            .zip(&self.tracks)
            .map(|(node, tracks)| State::new(node, tracks, &self.scene.tracks, tick))
            .collect();

        let mut world = vec![(Affine::IDENTITY, 1_f32); states.len()];
        for index in &self.parents_first {
            let (outer, outer_opacity) =
                self.parents[*index].map_or((Affine::IDENTITY, 1.), |parent| world[parent]);
            let state = &states[*index];
            world[*index] = (outer.after(&state.place), outer_opacity * state.opacity);
        }

        let mut frame = Frame::default();
        for (index, node) in self.scene.nodes.iter().enumerate() {
            let (place, opacity) = world[index];
            if opacity <= 0. {
                continue;
            }
            self.place(index, node, &states, &world, place, opacity, &mut frame);
        }
        frame
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "one call site, in the loop above"
    )]
    fn place(
        &self,
        index: usize,
        node: &Node,
        states: &[State],
        world: &[(Affine, f32)],
        place: Affine,
        opacity: f32,
        frame: &mut Frame,
    ) {
        let state = &states[index];
        let fill = node.fill.unwrap_or(Role::None);
        let stroke = node.stroke.unwrap_or(Role::None);
        let stroke_width = state.stroke_width * place.scale();
        match node.kind {
            Kind::Rect | Kind::Circle if fill == Role::None && stroke == Role::None => {}
            Kind::Rect if state.draw >= 1. && !place.is_turned() => {
                let scale = place.scale();
                frame.placed.push(Placed::Rectangle {
                    at: place.apply(Vector::default()),
                    size: Vector::new(state.size.x * scale, state.size.y * scale),
                    corner: 0.,
                    fill,
                    stroke,
                    stroke_width,
                    opacity,
                });
            }
            Kind::Circle if state.draw >= 1. => {
                let radius = state.radius * place.scale();
                let centre = place.apply(Vector::default());
                frame.placed.push(Placed::Rectangle {
                    at: Vector::new(centre.x - radius, centre.y - radius),
                    size: Vector::new(radius * 2., radius * 2.),
                    corner: radius,
                    fill,
                    stroke,
                    stroke_width,
                    opacity,
                });
            }
            Kind::Rect | Kind::Circle | Kind::Path => {
                let outline = self.outline(index, state).transformed(&place);
                let drawn = outline.first(state.draw);
                frame.fill(outline, fill, opacity);
                frame.stroke(drawn, stroke, stroke_width, opacity);
            }
            Kind::Arrow => {
                let (Some(from), Some(to)) = self.ends[index] else {
                    return;
                };
                let role = node.stroke.unwrap_or(Role::Ink);
                let ends = [(from, to), (to, from)].map(|(near, far)| {
                    let centre = |end: usize| world[end].0.apply(self.centre(end, &states[end]));
                    let edge = self
                        .outline(near, &states[near])
                        .transformed(&world[near].0)
                        .corners();
                    leave(&edge, centre(near), centre(far))
                });
                arrow(ends, state.draw, role, stroke_width, opacity, frame);
            }
            Kind::Text => frame.placed.push(Placed::Text {
                text: node.text.clone().unwrap_or_default(),
                at: place.apply(Vector::default()),
                size: text_size(node) * place.scale(),
                align: Align::Left,
                face: Face::Interface,
                colours: whole(node.text.as_deref(), node.fill.unwrap_or(Role::Ink)),
                opacity,
            }),
            Kind::Math | Kind::Matrix => {
                let outline = self.outline(index, state).transformed(&place);
                if !outline.0.is_empty() {
                    frame.placed.push(Placed::Fill {
                        outline,
                        role: node.fill.unwrap_or(Role::Ink),
                        letters: true,
                        opacity,
                    });
                }
            }
            Kind::Code | Kind::Graph | Kind::Chart => {
                let size = text_size(node);
                let marks = match self.parts.get(&index) {
                    Some(Parts::Listing(listing)) => listing.marks(state.size.x, size, state.draw),
                    Some(Parts::Graph(graph)) => {
                        composite::graph(graph, size, state.stroke_width, state.draw)
                    }
                    Some(Parts::Chart(chart)) => {
                        composite::chart(chart, state.size, size, state.stroke_width, state.draw)
                    }
                    Some(Parts::Formula(_)) | None => Vec::new(),
                };
                for mark in marks {
                    frame.mark(mark, &place, opacity);
                }
            }
            Kind::Group | Kind::Surface3d => {}
        }
    }

    /// The node's outline around its own origin. Empty for kinds without one.
    fn outline(&self, index: usize, state: &State) -> Outline {
        let node = &self.scene.nodes[index];
        match node.kind {
            Kind::Rect => Outline::rectangle(state.size.x, state.size.y),
            Kind::Circle => Outline::circle(state.radius),
            Kind::Path => {
                let points: Vec<Vector> = node
                    .points
                    .iter()
                    .flatten()
                    .map(|[x, y]| Vector::new(*x as f32, *y as f32))
                    .collect();
                Outline::polyline(&points, node.closed.unwrap_or(false))
            }
            Kind::Math | Kind::Matrix => {
                self.formula(index)
                    .map_or_else(Outline::default, |formula| {
                        let grow = Affine::place(Vector::default(), 0., text_size(node));
                        formula.outline.transformed(&grow)
                    })
            }
            _ => Outline::default(),
        }
    }

    fn formula(&self, index: usize) -> Option<&Formula> {
        match self.parts.get(&index) {
            Some(Parts::Formula(formula)) => Some(formula),
            _ => None,
        }
    }

    fn centre(&self, index: usize, state: &State) -> Vector {
        let node = &self.scene.nodes[index];
        match node.kind {
            Kind::Rect => Vector::new(state.size.x / 2., state.size.y / 2.),
            Kind::Math | Kind::Matrix => {
                self.formula(index).map_or_else(Vector::default, |formula| {
                    let size = text_size(node);
                    Vector::new(formula.width * size / 2., formula.height * size / 2.)
                })
            }
            _ => Vector::default(),
        }
    }
}

impl Frame {
    fn mark(&mut self, mark: Mark, place: &Affine, opacity: f32) {
        let scale = place.scale();
        match mark {
            Mark::Box {
                at,
                size,
                corner,
                fill,
                stroke,
            } => {
                let (fill, share) = fill.unwrap_or((Role::None, 1.));
                let (stroke, width) = stroke.unwrap_or((Role::None, 0.));
                if place.is_turned() {
                    let outline = Outline::rectangle(size.x, size.y)
                        .transformed(&Affine::place(at, 0., 1.))
                        .transformed(place);
                    self.fill(outline.clone(), fill, opacity * share);
                    self.stroke(outline, stroke, width * scale, opacity);
                } else {
                    self.placed.push(Placed::Rectangle {
                        at: place.apply(at),
                        size: Vector::new(size.x * scale, size.y * scale),
                        corner: corner * scale,
                        fill,
                        stroke,
                        stroke_width: width * scale,
                        opacity: opacity * share,
                    });
                }
            }
            Mark::Line {
                outline,
                role,
                width,
                opacity: share,
            } => self.stroke(
                outline.transformed(place),
                role,
                width * scale,
                opacity * share,
            ),
            Mark::Text {
                text,
                at,
                size,
                align,
                face,
                colours,
            } => self.placed.push(Placed::Text {
                text,
                at: place.apply(at),
                size: size * scale,
                align,
                face,
                colours,
                opacity,
            }),
        }
    }

    fn fill(&mut self, outline: Outline, role: Role, opacity: f32) {
        if role != Role::None && !outline.0.is_empty() {
            self.placed.push(Placed::Fill {
                outline,
                role,
                letters: false,
                opacity,
            });
        }
    }

    fn stroke(&mut self, outline: Outline, role: Role, width: f32, opacity: f32) {
        if role != Role::None && width > 0. && !outline.0.is_empty() {
            self.placed.push(Placed::Stroke {
                outline,
                role,
                width,
                opacity,
            });
        }
    }
}

fn arrow(
    [start, end]: [Vector; 2],
    draw: f32,
    role: Role,
    width: f32,
    opacity: f32,
    frame: &mut Frame,
) {
    let length = start.distance(end) * draw;
    if length <= 0. {
        return;
    }
    let tip = start.towards(end, draw);
    let head = (width * HEAD_WIDTHS).max(HEAD_MINIMUM).min(length);
    let base = tip.towards(start, head / length);
    let (x, y) = ((tip.x - base.x) * 0.4, (tip.y - base.y) * 0.4);
    frame.stroke(
        Outline::polyline(&[start, base], false),
        role,
        width,
        opacity,
    );
    let corners = [
        tip,
        Vector::new(base.x - y, base.y + x),
        Vector::new(base.x + y, base.y - x),
    ];
    frame.fill(Outline::polyline(&corners, true), role, opacity);
}

/// A node's own values at a tick, before its parents have a say.
struct State {
    place: Affine,
    opacity: f32,
    size: Vector,
    radius: f32,
    draw: f32,
    stroke_width: f32,
}

impl State {
    fn new(node: &Node, own_tracks: &[usize], tracks: &[Track], tick: i32) -> Self {
        let value = |prop: Prop, default: i32| {
            own_tracks
                .iter()
                .map(|index| &tracks[*index])
                .find(|track| track.prop == prop)
                .map(|track| track.value_at(tick))
                .or_else(|| node.field(prop))
                .unwrap_or(default) as f32
        };
        Self {
            place: Affine::place(
                Vector::new(value(Prop::X, 0), value(Prop::Y, 0)),
                value(Prop::Rotate, 0) / 1000.,
                value(Prop::Scale, 1000) / 1000.,
            ),
            opacity: value(Prop::Opacity, 1000) / 1000.,
            size: Vector::new(value(Prop::W, 0), value(Prop::H, 0)),
            radius: value(Prop::R, 0),
            draw: value(Prop::Draw, 1000) / 1000.,
            stroke_width: value(Prop::StrokeWidth, DEFAULT_STROKE_WIDTH),
        }
    }
}

fn text_size(node: &Node) -> f32 {
    node.size.unwrap_or(DEFAULT_TEXT_SIZE) as f32
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Code => "code listing",
        Kind::Graph => "graph",
        Kind::Matrix => "matrix",
        Kind::Chart => "chart",
        Kind::Surface3d => "3D surface",
        Kind::Math => "formula",
        _ => "shape",
    }
}

/// One colour for every line of a text.
fn whole(text: Option<&str>, role: Role) -> Vec<Piece> {
    let length = text
        .unwrap_or_default()
        .lines()
        .map(str::len)
        .max()
        .unwrap_or(0);
    vec![Piece { length, role }]
}

/// The brackets and the spacing are those of KaTeX, in both renderers.
fn bracketed(matrix: &Matrix) -> String {
    let rows: Vec<String> = matrix
        .rows
        .iter()
        .map(|row| {
            let entries: Vec<String> = row.iter().map(|entry| format!("{{{entry}}}")).collect();
            entries.join("&")
        })
        .collect();
    format!("\\begin{{bmatrix}}{}\\end{{bmatrix}}", rows.join("\\\\"))
}

/// What does not change with time, or why the node cannot be drawn.
fn parts(node: &Node) -> Result<Option<Parts>, String> {
    let name = kind_name(node.kind);
    let formula = |tex: &str| {
        Formula::new(tex)
            .map(|formula| Some(Parts::Formula(formula)))
            .map_err(|error| format!("the {name} has a mistake: {error}"))
    };
    let text = node.text.as_deref().unwrap_or_default();
    if node.kind == Kind::Math {
        return formula(text);
    }
    let here = || format!("GrandMath cannot draw this {name} here yet");
    match node.typed_data() {
        Ok(Data::Code(code)) => Ok(Some(Parts::Listing(Listing::new(
            text,
            node.lang.as_deref().unwrap_or_default(),
            code,
        )))),
        Ok(Data::Graph(graph)) => Ok(Some(Parts::Graph(graph))),
        Ok(Data::Matrix(matrix)) => formula(&bracketed(&matrix)),
        Ok(Data::Chart(chart)) if chart.form == Form::Heatmap => Err(here()),
        Ok(Data::Chart(chart)) => Ok(Some(Parts::Chart(chart))),
        Ok(Data::Other) if node.kind == Kind::Surface3d => Err(here()),
        Ok(Data::Other) => Ok(None),
        // Validation has refused such a scene before.
        Err(faults) => Err(faults
            .first()
            .map_or_else(here, |fault| format!("the {name} is refused: {fault}"))),
    }
}

/// Validation has ruled out cycles, so every node is reached.
fn parents_first(parents: &[Option<usize>]) -> Vec<usize> {
    let mut children = vec![Vec::new(); parents.len()];
    let mut order = Vec::with_capacity(parents.len());
    for (index, parent) in parents.iter().enumerate() {
        match parent {
            Some(parent) => children[*parent].push(index),
            None => order.push(index),
        }
    }
    let mut next = 0;
    while let Some(index) = order.get(next).copied() {
        order.append(&mut children[index]);
        next += 1;
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawing(nodes: &str, tracks: &str) -> Drawing {
        let scene = format!(
            r#"{{"format":"grandmath.scene","version":1,"id":"test","title":"Test",
            "canvas":{{"w":1000,"h":1000}},"duration":100,
            "source":{{"origin":"hand","status":"illustration"}},
            "nodes":[{nodes}],"tracks":[{tracks}],"steps":[{{"t":0,"title":"Start"}}]}}"#
        );
        Drawing::new(Arc::new(Scene::from_json(scene.as_bytes()).unwrap()))
    }

    fn euclid() -> Drawing {
        let bytes = include_bytes!("../../../spec/examples/euclid-gcd.scene.json");
        Drawing::new(Arc::new(Scene::from_json(bytes).unwrap()))
    }

    #[test]
    fn a_child_moves_and_fades_with_a_parent_that_comes_later() {
        let drawing = drawing(
            r#"{"id":"child","kind":"rect","parent":"group","x":10,"w":5,"h":5,"opacity":500,"fill":"teal"},
               {"id":"group","kind":"group","scale":2000}"#,
            r#"{"node":"group","prop":"x","keys":[{"t":0,"v":0,"ease":"linear"},{"t":100,"v":100}]},
               {"node":"group","prop":"opacity","keys":[{"t":0,"v":500}]}"#,
        );
        assert_eq!(
            drawing.frame(50).placed,
            [Placed::Rectangle {
                at: Vector::new(70., 0.),
                size: Vector::new(10., 10.),
                corner: 0.,
                fill: Role::Teal,
                stroke: Role::None,
                stroke_width: 4000.,
                opacity: 0.25,
            }]
        );
    }

    #[test]
    fn an_arrow_joins_the_edges_of_two_shapes() {
        let drawing = drawing(
            r#"{"id":"a","kind":"circle","r":10000},{"id":"b","kind":"circle","x":100000,"r":10000},
               {"id":"to","kind":"arrow","from":"a","to":"b"}"#,
            "",
        );
        let placed = drawing.frame(0).placed;
        let [
            Placed::Stroke { outline: line, .. },
            Placed::Fill { outline: head, .. },
        ] = placed.as_slice()
        else {
            panic!("expected a line and a head, found {placed:?}");
        };
        assert!((line.corners()[0].x - 10_000.).abs() < 50.);
        assert!((head.corners()[0].x - 90_000.).abs() < 50.);
    }

    #[test]
    fn says_what_it_cannot_draw() {
        let drawing = drawing(
            r#"{"id":"m","kind":"surface3d"},{"id":"f","kind":"math","text":"\\frac{"}"#,
            "",
        );
        let nodes: Vec<&str> = drawing
            .not_drawn()
            .iter()
            .map(|n| n.node.as_str())
            .collect();
        assert_eq!(nodes, ["m", "f"]);
        assert!(drawing.frame(0).placed.is_empty());
    }

    #[test]
    fn euclid_appears_piece_by_piece() {
        let drawing = euclid();
        assert!(drawing.not_drawn().is_empty());
        let count = |tick| drawing.frame(tick).placed.len();
        assert_eq!(count(0), 0);
        assert_eq!(count(600), 1);
        assert_eq!(count(4000), 3);
        assert_eq!(count(11_000), 7);
    }

    #[test]
    fn going_back_shows_the_same_frame() {
        let drawing = euclid();
        let first = drawing.frame(7450).placed;
        drawing.frame(11_000);
        assert_eq!(drawing.frame(7450).placed, first);
    }

    #[test]
    fn code_is_written_from_left_to_right_and_marks_its_lines() {
        let drawing = drawing(
            r#"{"id":"c","kind":"code","lang":"lean","w":9000,"size":1000,"draw":500,
                "text":"def a\n  := 12","data":{"highlight":[[2,2]]}}"#,
            "",
        );
        let placed = drawing.frame(0).placed;
        let texts: Vec<&str> = placed
            .iter()
            .filter_map(|placed| match placed {
                Placed::Text { text, colours, .. } => {
                    let length: usize = colours.iter().map(|piece| piece.length).sum();
                    assert_eq!(length, text.len());
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect();
        assert_eq!(texts, ["def a", " "]);
        assert!(matches!(placed[0], Placed::Rectangle { at, .. } if at.y == 1500.));
    }

    #[test]
    fn a_matrix_is_as_wide_as_its_columns() {
        let width = |rows: &str| {
            let data = format!(r#"{{"id":"m","kind":"matrix","data":{{"rows":{rows}}}}}"#);
            let drawing = drawing(&data, "");
            assert!(drawing.not_drawn().is_empty(), "{:?}", drawing.not_drawn());
            drawing.formula(0).unwrap().width
        };
        assert!(width(r#"[["1","\\frac{1}{2}"],["0","1"]]"#) > width(r#"[["1"],["0"]]"#));
    }

    #[test]
    fn a_chart_puts_values_in_its_box_and_bars_grow_from_zero() {
        let drawing = drawing(
            r#"{"id":"c","kind":"chart","w":100,"h":100,"draw":500,"data":{"type":"bar",
                "x":{"min":0,"max":10},"y":{"min":-10,"max":10},
                "series":[{"name":"a","role":"teal","points":[[2,10],[4,-10]]}]}}"#,
            "",
        );
        let bars: Vec<(Vector, Vector)> = drawing
            .frame(0)
            .placed
            .iter()
            .filter_map(|placed| match placed {
                Placed::Rectangle { at, size, .. } => Some((*at, *size)),
                _ => None,
            })
            .collect();
        let bar = Vector::new(16., 25.);
        assert_eq!(
            bars,
            [(Vector::new(12., 25.), bar), (Vector::new(32., 50.), bar)]
        );
    }

    #[test]
    fn a_graph_draws_boxes_above_its_edges() {
        let drawing = drawing(
            r#"{"id":"g","kind":"graph","x":5,"data":{"vertices":[
                {"id":"a","label":"A","x":0,"y":0,"w":10,"h":4},
                {"id":"b","label":"B","role":"teal","x":0,"y":8,"w":10,"h":4}],
                "edges":[{"from":"a","to":"b","points":[[5,4],[5,8]]}]}}"#,
            "",
        );
        let placed = drawing.frame(0).placed;
        assert!(matches!(placed[0], Placed::Stroke { .. }));
        assert!(
            matches!(&placed[2], Placed::Text { text, at, align: Align::Centre, .. }
            if text == "A" && at.x == 10.)
        );
    }
}
