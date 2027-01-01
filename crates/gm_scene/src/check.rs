//! Validation: everything in `spec/scene.schema.json` that the types do not express, and
//! every rule of `spec/check_scene.py`. A scene with a fault is refused whole, and each
//! fault carries its path in the document (`GM-SCENE-3`).

use std::collections::{HashMap, HashSet};
use std::fmt;

use serde::Deserialize;

use crate::model::{Node, Prop, Scene, Source, Status, Step, Track};

pub(crate) const FORMAT: &str = "grandmath.scene";
pub(crate) const VERSION: u32 = 1;

/// The sizes a scene may have (`GM-SCENE-4`).
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub bytes: usize,
    pub nodes: usize,
    pub tracks: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            bytes: 16 * 1024 * 1024,
            nodes: 20_000,
            tracks: 50_000,
        }
    }
}

/// One fault and where it is, such as `tracks[3].keys[1].t`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    pub path: String,
    pub message: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path, self.message)
    }
}

/// Why a scene was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneError {
    TooLarge { bytes: usize, limit: usize },
    UnsupportedVersion(String),
    Invalid(Vec<Violation>),
}

impl fmt::Display for SceneError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { bytes, limit } => {
                write!(
                    formatter,
                    "the scene has {bytes} bytes; the limit is {limit}"
                )
            }
            Self::UnsupportedVersion(found) => write!(
                formatter,
                "this is not a {FORMAT} document of version {VERSION}: found {found}"
            ),
            Self::Invalid(violations) => {
                for (index, violation) in violations.iter().enumerate() {
                    if index > 0 {
                        writeln!(formatter)?;
                    }
                    write!(formatter, "{violation}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for SceneError {}

/// Only the fields that say how to read the rest.
#[derive(Deserialize)]
struct Header {
    #[serde(default)]
    format: serde_json::Value,
    #[serde(default)]
    version: serde_json::Value,
}

/// Reads and validates a scene.
pub fn load(bytes: &[u8], limits: &Limits) -> Result<Scene, SceneError> {
    if bytes.len() > limits.bytes {
        return Err(SceneError::TooLarge {
            bytes: bytes.len(),
            limit: limits.bytes,
        });
    }
    // The version comes first: a later version may have fields that this one refuses, and
    // the learner should hear about the version and not about the field.
    let header: Header = read(bytes)?;
    if header.format != FORMAT || header.version != VERSION {
        return Err(SceneError::UnsupportedVersion(format!(
            "format {}, version {}",
            header.format, header.version
        )));
    }
    let scene: Scene = read(bytes)?;
    check(&scene, limits)?;
    Ok(scene)
}

/// Validates a scene that was made in code and not read.
pub(crate) fn check(scene: &Scene, limits: &Limits) -> Result<(), SceneError> {
    let violations = Checker::new(limits).run(scene);
    if violations.is_empty() {
        Ok(())
    } else {
        Err(SceneError::Invalid(violations))
    }
}

fn read<'bytes, T: Deserialize<'bytes>>(bytes: &'bytes [u8]) -> Result<T, SceneError> {
    let invalid = |path: String, message: String| {
        SceneError::Invalid(vec![Violation {
            path: if path == "." { "document".into() } else { path },
            message,
        }])
    };
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    let value = serde_path_to_error::deserialize(&mut reader)
        .map_err(|error| invalid(error.path().to_string(), error.inner().to_string()))?;
    reader
        .end()
        .map_err(|error| invalid("document".into(), error.to_string()))?;
    Ok(value)
}

struct Checker<'limits> {
    limits: &'limits Limits,
    violations: Vec<Violation>,
}

impl<'limits> Checker<'limits> {
    fn new(limits: &'limits Limits) -> Self {
        Self {
            limits,
            violations: Vec::new(),
        }
    }

    fn refuse(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.violations.push(Violation {
            path: path.into(),
            message: message.into(),
        });
    }

    fn require(&mut self, holds: bool, path: impl Into<String>, message: impl Into<String>) {
        if !holds {
            self.refuse(path, message);
        }
    }

    fn run(mut self, scene: &Scene) -> Vec<Violation> {
        self.identifier("id", &scene.id);
        self.require(!scene.title.is_empty(), "title", "must not be empty");
        self.positive("canvas.w", scene.canvas.w);
        self.positive("canvas.h", scene.canvas.h);
        self.positive("duration", scene.duration);
        self.source(&scene.source);
        for (path, found, limit) in [
            ("nodes", scene.nodes.len(), self.limits.nodes),
            ("tracks", scene.tracks.len(), self.limits.tracks),
        ] {
            self.require(
                found <= limit,
                path,
                format!("{found} entries; the limit is {limit}"),
            );
        }
        // Past the limits the remaining checks would spend time on a scene that is refused.
        if scene.nodes.len() > self.limits.nodes || scene.tracks.len() > self.limits.tracks {
            return self.violations;
        }
        self.nodes(&scene.nodes);
        self.tracks(&scene.tracks, &scene.nodes, scene.duration);
        self.steps(&scene.steps, scene.duration);
        self.violations
    }

    fn identifier(&mut self, path: impl Into<String>, id: &str) {
        let letter = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
        let bytes = id.as_bytes();
        let valid = bytes.len() <= 128
            && bytes.first().is_some_and(|first| letter(*first))
            && bytes
                .iter()
                .all(|byte| letter(*byte) || matches!(byte, b'.' | b'_' | b'-'));
        self.require(
            valid,
            path,
            format!(
                "{id:?} is not an identifier: use up to 128 of a-z, 0-9, '.', '_' and '-', starting with a letter or digit"
            ),
        );
    }

    fn positive(&mut self, path: impl Into<String>, value: i32) {
        self.require(value >= 1, path, "must be at least 1");
    }

    /// A tweened value never leaves the range of its two keys (theorem `lerp_bounds`), so
    /// it is enough to check what the document writes down.
    fn in_range(&mut self, path: impl Into<String>, prop: Prop, value: i32) {
        match prop {
            Prop::Opacity | Prop::Draw => {
                self.require((0..=1000).contains(&value), path, "must be from 0 to 1000");
            }
            Prop::W | Prop::H | Prop::R | Prop::StrokeWidth => {
                self.require(value >= 0, path, "must not be negative");
            }
            Prop::X | Prop::Y | Prop::Rotate | Prop::Scale => {}
        }
    }

    fn source(&mut self, source: &Source) {
        let hexadecimal = |text: &str, length: usize| {
            text.len() == length
                && text
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        };
        if let Some(revision) = &source.rev {
            self.require(
                hexadecimal(revision, 40),
                "source.rev",
                "must be a full commit: 40 lower-case hexadecimal digits",
            );
        }
        if let Some(hash) = &source.content_hash {
            self.require(
                hash.strip_prefix("blake3:")
                    .is_some_and(|digits| hexadecimal(digits, 64)),
                "source.contentHash",
                "must be \"blake3:\" and 64 lower-case hexadecimal digits",
            );
        }
        self.require(
            source.status == Status::Illustration || source.declaration.is_some(),
            "source.declaration",
            "a claimed or checked status needs a declaration",
        );
    }

    fn nodes(&mut self, nodes: &[Node]) {
        let mut positions = HashMap::with_capacity(nodes.len());
        for (index, node) in nodes.iter().enumerate() {
            self.identifier(format!("nodes[{index}].id"), &node.id);
            if positions.insert(node.id.as_str(), index).is_some() {
                self.refuse(
                    format!("nodes[{index}].id"),
                    format!("{:?} is used twice", node.id),
                );
            }
        }
        for (index, node) in nodes.iter().enumerate() {
            let path = |field: &str| format!("nodes[{index}].{field}");
            for (field, target) in [
                ("parent", &node.parent),
                ("from", &node.from),
                ("to", &node.to),
            ] {
                if let Some(target) = target {
                    self.require(
                        positions.contains_key(target.as_str()),
                        path(field),
                        format!("there is no node {target:?}"),
                    );
                }
            }
            for prop in Prop::ALL {
                if let Some(value) = node.field(prop) {
                    self.in_range(path(prop.name()), prop, value);
                }
            }
            if let Some(size) = node.size {
                self.positive(path("size"), size);
            }
            if let Some(points) = &node.points {
                self.require(points.len() >= 2, path("points"), "needs two points");
            }
            if let Err(faults) = node.typed_data() {
                for fault in faults {
                    self.refuse(path(&fault.path), fault.message);
                }
            }
        }
        self.parent_cycles(nodes, &positions);
    }

    /// Follows each chain of parents once, so that a deep scene stays linear to check.
    fn parent_cycles(&mut self, nodes: &[Node], positions: &HashMap<&str, usize>) {
        const UNSEEN: usize = usize::MAX;
        let mut walk_of = vec![UNSEEN; nodes.len()];
        for start in 0..nodes.len() {
            let mut current = Some(start);
            while let Some(index) = current {
                if walk_of[index] == start {
                    self.refuse(
                        format!("nodes[{index}].parent"),
                        "a node cannot be inside itself",
                    );
                    break;
                }
                if walk_of[index] != UNSEEN {
                    break;
                }
                walk_of[index] = start;
                current = nodes[index]
                    .parent
                    .as_deref()
                    .and_then(|parent| positions.get(parent).copied());
            }
        }
    }

    fn tracks(&mut self, tracks: &[Track], nodes: &[Node], duration: i32) {
        let names: HashSet<&str> = nodes.iter().map(|node| node.id.as_str()).collect();
        let mut animated = HashSet::with_capacity(tracks.len());
        for (index, track) in tracks.iter().enumerate() {
            let keys_path = format!("tracks[{index}].keys");
            self.require(
                names.contains(track.node.as_str()),
                format!("tracks[{index}].node"),
                format!("there is no node {:?}", track.node),
            );
            self.require(
                animated.insert((track.node.as_str(), track.prop)),
                format!("tracks[{index}]"),
                format!("{}.{} already has a track", track.node, track.prop.name()),
            );
            self.require(!track.keys.is_empty(), keys_path.as_str(), "needs a key");
            for (position, key) in track.keys.iter().enumerate() {
                self.in_range(format!("{keys_path}[{position}].v"), track.prop, key.v);
            }
            self.times(&keys_path, track.keys.iter().map(|key| key.t), duration);
        }
    }

    fn steps(&mut self, steps: &[Step], duration: i32) {
        self.require(
            steps.first().is_some_and(|step| step.t == 0),
            "steps",
            "the first step must start at 0",
        );
        self.times("steps", steps.iter().map(|step| step.t), duration);
        for (index, step) in steps.iter().enumerate() {
            let line = step.anchor.as_ref().and_then(|anchor| anchor.line);
            self.require(
                line != Some(0),
                format!("steps[{index}].anchor.line"),
                "must be at least 1",
            );
        }
    }

    fn times(&mut self, path: &str, times: impl Iterator<Item = i32>, duration: i32) {
        let mut previous = None;
        for (index, time) in times.enumerate() {
            let at = || format!("{path}[{index}].t");
            self.require(time >= 0, at(), "must not be negative");
            self.require(
                previous.is_none_or(|previous| previous < time),
                at(),
                "must be later than the one before",
            );
            self.require(
                time <= duration,
                at(),
                format!("is after the end, {duration}"),
            );
            previous = Some(time);
        }
    }
}
