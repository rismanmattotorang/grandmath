//! The document, one type per definition in `spec/scene.schema.json`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub format: String,
    pub version: u32,
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default)]
    pub profile: Profile,
    pub canvas: Canvas,
    /// Length in ticks, 1000 per second.
    pub duration: i32,
    pub source: Source,
    pub nodes: Vec<Node>,
    pub tracks: Vec<Track>,
    pub steps: Vec<Step>,
}

/// What a renderer must be able to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    /// Every renderer draws it.
    #[default]
    Core,
    /// Only the React renderer draws it.
    Extended,
}

/// Size in milli-units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Canvas {
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    pub origin: Origin,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declaration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toolchain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axioms: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Lean,
    Rust,
    Ai,
    Hand,
}

/// How far the mathematics behind a scene has been checked. See `SPECS.md`, section 8.3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Illustration,
    Claimed,
    KernelChecked,
    ComparatorChecked,
}

impl Status {
    /// The words the learner sees.
    pub fn label(self) -> &'static str {
        match self {
            Self::Illustration => "Picture",
            Self::Claimed => "Claimed by the repository",
            Self::KernelChecked => "Checked here",
            Self::ComparatorChecked => "Checked against the statement",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Group,
    Rect,
    Circle,
    Path,
    Text,
    Math,
    Arrow,
    Code,
    Graph,
    Matrix,
    Chart,
    Surface3d,
}

/// A colour by purpose. Renderers map it to the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Ink,
    Paper,
    Accent,
    Rust,
    Teal,
    Muted,
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r: Option<i32>,
    /// Millidegrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate: Option<i32>,
    /// Per mille.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<i32>,
    /// Per mille.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<i32>,
    /// Share of the outline that is drawn, per mille.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draw: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Role>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Role>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[i32; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<i32>,
    /// Read it with [`Node::typed_data`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
}

impl Node {
    /// A node with only an identifier and a kind.
    pub fn new(id: impl Into<String>, kind: Kind) -> Self {
        Self {
            id: id.into(),
            kind,
            parent: None,
            x: None,
            y: None,
            w: None,
            h: None,
            r: None,
            rotate: None,
            scale: None,
            opacity: None,
            draw: None,
            fill: None,
            stroke: None,
            stroke_width: None,
            points: None,
            closed: None,
            from: None,
            to: None,
            text: None,
            lang: None,
            size: None,
            data: None,
            alt: None,
        }
    }

    /// What the node itself says about a property that tracks can animate.
    pub fn field(&self, prop: Prop) -> Option<i32> {
        match prop {
            Prop::X => self.x,
            Prop::Y => self.y,
            Prop::W => self.w,
            Prop::H => self.h,
            Prop::R => self.r,
            Prop::Rotate => self.rotate,
            Prop::Scale => self.scale,
            Prop::Opacity => self.opacity,
            Prop::Draw => self.draw,
            Prop::StrokeWidth => self.stroke_width,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub node: String,
    pub prop: Prop,
    pub keys: Vec<Key>,
}

/// A property that a track can animate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Prop {
    X,
    Y,
    W,
    H,
    R,
    Rotate,
    Scale,
    Opacity,
    Draw,
    StrokeWidth,
}

impl Prop {
    pub const ALL: [Self; 10] = [
        Self::X,
        Self::Y,
        Self::W,
        Self::H,
        Self::R,
        Self::Rotate,
        Self::Scale,
        Self::Opacity,
        Self::Draw,
        Self::StrokeWidth,
    ];

    /// The name used in the document.
    pub fn name(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::Y => "y",
            Self::W => "w",
            Self::H => "h",
            Self::R => "r",
            Self::Rotate => "rotate",
            Self::Scale => "scale",
            Self::Opacity => "opacity",
            Self::Draw => "draw",
            Self::StrokeWidth => "strokeWidth",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub t: i32,
    pub v: i32,
    /// Easing from this key to the next.
    #[serde(default)]
    pub ease: Ease,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ease {
    Hold,
    Linear,
    #[default]
    Smooth,
}

/// A chapter of the scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub t: i32,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub say: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Anchor>,
    /// A question shown before the animation continues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
}

/// A place in source code that a step explains.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declaration: Option<String>,
}
