//! What a lesson is drawn on. Lengths are in milli-units. Times count from the start of the
//! present step, and do not depend on the learner's numbers, so that a slider changes the
//! picture and not the place in the lesson.

use gm_author::text_width;
use gm_scene::{
    Canvas, Ease, Key, Kind, Node, Origin, Profile, Prop, Role, Scene, Source, Status, Step, Track,
};

pub const WIDTH: i32 = 1_000_000;
pub const HEIGHT: i32 = 560_000;
/// How long something takes to appear.
pub const FADE: i32 = 400;

pub type Point = [i32; 2];

pub struct Board {
    scene: Scene,
    start: i32,
}

impl Board {
    pub fn new(id: &str, title: &str, summary: &str) -> Self {
        Self {
            scene: Scene {
                format: "grandmath.scene".into(),
                version: 1,
                id: id.into(),
                title: title.into(),
                summary: Some(summary.into()),
                profile: Profile::Core,
                canvas: Canvas {
                    w: WIDTH,
                    h: HEIGHT,
                },
                duration: 0,
                source: Source {
                    origin: Origin::Hand,
                    status: Status::Illustration,
                    repo: None,
                    rev: None,
                    module: None,
                    declaration: None,
                    toolchain: None,
                    axioms: None,
                    content_hash: None,
                },
                nodes: Vec::new(),
                tracks: Vec::new(),
                steps: Vec::new(),
            },
            start: 0,
        }
    }

    /// The lesson stands for a theorem of `repo`, which GrandMath has not checked.
    pub fn claimed(&mut self, (repo, rev): (&str, &str), declaration: &str) {
        let source = &mut self.scene.source;
        source.status = Status::Claimed;
        source.repo = Some(repo.into());
        source.rev = Some(rev.into());
        source.declaration = Some(declaration.into());
    }

    /// Begins a step that takes `length` ticks.
    pub fn step(&mut self, length: i32, title: &str, say: &str) -> &mut Step {
        self.start = self.scene.duration;
        self.scene.duration += length;
        let at = self.scene.steps.len();
        self.scene.steps.push(Step {
            t: self.start,
            title: title.into(),
            say: (!say.is_empty()).then(|| say.into()),
            anchor: None,
            ask: None,
        });
        &mut self.scene.steps[at]
    }

    /// Adds a node that is there from the beginning.
    pub fn put(&mut self, node: Node) {
        self.scene.nodes.push(node);
    }

    /// Adds a node that fades in `after` ticks from the start of this step.
    pub fn show(&mut self, after: i32, node: Node) {
        let full = node.opacity.unwrap_or(1000);
        self.change(
            &node.id,
            Prop::Opacity,
            after,
            FADE,
            [0, full],
            Ease::Smooth,
        );
        self.put(node);
    }

    /// Adds a node that is drawn from its start to its end.
    pub fn draw(&mut self, after: i32, length: i32, node: Node) {
        self.change(&node.id, Prop::Draw, after, length, [0, 1000], Ease::Smooth);
        self.put(node);
    }

    pub fn hide(&mut self, after: i32, id: &str) {
        self.change(id, Prop::Opacity, after, FADE, [1000, 0], Ease::Smooth);
    }

    /// Moves a property between two values. Until then it keeps the first one.
    pub fn change(
        &mut self,
        id: &str,
        prop: Prop,
        after: i32,
        length: i32,
        [from, to]: [i32; 2],
        ease: Ease,
    ) {
        let begin = self.start + after;
        let keys = [
            Key {
                t: begin,
                v: from,
                ease,
            },
            Key {
                t: begin + length,
                v: to,
                ease: Ease::Smooth,
            },
        ];
        let known = self
            .scene
            .tracks
            .iter_mut()
            .find(|track| track.node == id && track.prop == prop);
        match known {
            Some(track) => {
                track.keys.retain(|key| key.t < begin);
                track.keys.extend(keys);
            }
            None => self.scene.tracks.push(Track {
                node: id.into(),
                prop,
                keys: keys.to_vec(),
            }),
        }
    }

    pub fn finish(self) -> Scene {
        self.scene
    }
}

/// Words that describe the picture of a node to those who do not see it.
pub trait Describe {
    fn alt(self, words: &str) -> Self;
    fn inside(self, parent: &str) -> Self;
    fn pale(self, opacity: i32) -> Self;
}

impl Describe for Node {
    fn alt(mut self, words: &str) -> Self {
        self.alt = Some(words.into());
        self
    }

    fn inside(mut self, parent: &str) -> Self {
        self.parent = Some(parent.into());
        self
    }

    fn pale(mut self, opacity: i32) -> Self {
        self.opacity = Some(opacity);
        self
    }
}

fn at(id: impl Into<String>, kind: Kind, [x, y]: Point) -> Node {
    Node {
        x: Some(x),
        y: Some(y),
        ..Node::new(id, kind)
    }
}

pub fn group(id: &str, place: Point) -> Node {
    at(id, Kind::Group, place)
}

pub fn dot(id: impl Into<String>, centre: Point, radius: i32, role: Role) -> Node {
    Node {
        r: Some(radius),
        fill: Some(role),
        ..at(id, Kind::Circle, centre)
    }
}

pub fn ring(id: impl Into<String>, centre: Point, radius: i32, role: Role, width: i32) -> Node {
    Node {
        r: Some(radius),
        stroke: Some(role),
        stroke_width: Some(width),
        ..at(id, Kind::Circle, centre)
    }
}

/// A filled box with a thin edge in paper, so that boxes side by side can be told apart.
pub fn tile(id: impl Into<String>, [x, y]: Point, [w, h]: Point, role: Role) -> Node {
    Node {
        w: Some(w),
        h: Some(h),
        fill: Some(role),
        stroke: Some(Role::Paper),
        stroke_width: Some(1_500),
        ..at(id, Kind::Rect, [x, y])
    }
}

pub fn frame(id: impl Into<String>, place: Point, [w, h]: Point, role: Role, width: i32) -> Node {
    Node {
        w: Some(w),
        h: Some(h),
        stroke: Some(role),
        stroke_width: Some(width),
        ..at(id, Kind::Rect, place)
    }
}

/// A line through places on the canvas.
pub fn line(id: impl Into<String>, points: &[Point], role: Role, width: i32) -> Node {
    Node {
        points: Some(points.to_vec()),
        stroke: Some(role),
        stroke_width: Some(width),
        ..Node::new(id, Kind::Path)
    }
}

pub fn polygon(
    id: impl Into<String>,
    points: &[Point],
    fill: Role,
    edge: Role,
    width: i32,
) -> Node {
    Node {
        closed: Some(true),
        fill: Some(fill),
        ..line(id, points, edge, width)
    }
}

pub fn arrow(id: impl Into<String>, from: &str, to: &str, role: Role, width: i32) -> Node {
    Node {
        from: Some(from.into()),
        to: Some(to.into()),
        stroke: Some(role),
        stroke_width: Some(width),
        ..Node::new(id, Kind::Arrow)
    }
}

pub fn words(id: impl Into<String>, place: Point, size: i32, role: Role, text: &str) -> Node {
    Node {
        size: Some(size),
        fill: Some(role),
        text: Some(text.into()),
        ..at(id, Kind::Text, place)
    }
}

/// Text with its middle at `centre`.
pub fn label(id: impl Into<String>, centre: Point, size: i32, role: Role, text: &str) -> Node {
    let place = [
        centre[0] - text_width(text, size) / 2,
        centre[1] - size * 5 / 8,
    ];
    words(id, place, size, role, text)
}

pub fn formula(id: impl Into<String>, place: Point, size: i32, tex: &str) -> Node {
    Node {
        size: Some(size),
        fill: Some(Role::Ink),
        text: Some(tex.into()),
        ..at(id, Kind::Math, place)
    }
}
