//! What a template builds: nodes, tracks and named moments. Steps are added at the end, so
//! the same picture can carry the template's own words or those of a storyboard.

use gm_scene::{
    Anchor, Canvas, Ease, Key, Kind, Node, Origin, Profile, Prop, Role, Scene, Source, Status,
    Step, Track,
};

use crate::measure::narrow;
use crate::{AuthorError, Subject};

pub(crate) const WIDTH: i32 = 1_600_000;
pub(crate) const HEIGHT: i32 = 900_000;
pub(crate) const MARGIN: i32 = 70_000;
/// How long something takes to appear or move, in ticks.
pub(crate) const QUICK: i32 = 400;

/// A point of the animation that a step can stand for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment {
    /// What a storyboard calls it, such as `call:0`.
    pub name: String,
    pub start: i32,
    pub title: String,
    pub say: String,
    /// The line of the source that it explains, if it is not the declaration's first.
    pub line: Option<u32>,
    pub ask: Option<String>,
}

impl Moment {
    /// How long a reader needs, at a calm pace.
    fn reading_time(&self) -> i32 {
        const SHORTEST: i64 = 2_200;
        const LONGEST: i64 = 9_000;
        const PER_CHARACTER: i64 = 42;
        let characters = self.title.chars().count() + self.say.chars().count();
        let time = i64::try_from(characters).unwrap_or(LONGEST) * PER_CHARACTER;
        narrow(time.clamp(SHORTEST, LONGEST))
    }
}

/// An animation without its final words. Templates make it; [`crate::scene`] and
/// [`crate::told`] finish it.
#[derive(Clone, Debug, Default)]
pub struct Picture {
    pub(crate) nodes: Vec<Node>,
    pub(crate) tracks: Vec<Track>,
    pub(crate) moments: Vec<Moment>,
    /// Where the next thing starts.
    pub(crate) now: i32,
    /// Width and height, if not the usual ones.
    pub(crate) size: Option<[i32; 2]>,
}

pub(crate) fn node(id: impl Into<String>, kind: Kind) -> Node {
    Node::new(id, kind)
}

pub(crate) fn text(
    id: impl Into<String>,
    at: [i32; 2],
    size: i32,
    role: Role,
    words: &str,
) -> Node {
    Node {
        x: Some(at[0]),
        y: Some(at[1]),
        size: Some(size),
        fill: Some(role),
        text: Some(words.to_owned()),
        ..node(id, Kind::Text)
    }
}

impl Picture {
    /// Names the present moment, and gives a reader time for its words before the next.
    pub(crate) fn moment(
        &mut self,
        name: impl Into<String>,
        title: &str,
        say: &str,
    ) -> &mut Moment {
        let at = self.moments.len();
        self.moments.push(Moment {
            name: name.into(),
            start: self.now,
            title: title.to_owned(),
            say: say.to_owned(),
            line: None,
            ask: None,
        });
        &mut self.moments[at]
    }

    /// Ends the present moment: waits until its words can be read.
    pub(crate) fn rest(&mut self) {
        if let Some(moment) = self.moments.last() {
            self.now = (moment.start + moment.reading_time()).max(self.now + QUICK);
        }
    }

    /// Puts pauses where the words of a moment take longer than its animation.
    pub(crate) fn wait_for_words(&mut self) {
        for at in 0..self.moments.len() {
            let end = self.moments.get(at + 1).map_or(self.now, |next| next.start);
            let missing = self.moments[at].start + self.moments[at].reading_time() - end;
            if missing <= 0 {
                continue;
            }
            for moment in &mut self.moments[at + 1..] {
                moment.start += missing;
            }
            for key in self.tracks.iter_mut().flat_map(|track| &mut track.keys) {
                if key.t >= end {
                    key.t += missing;
                }
            }
            self.now += missing;
        }
    }

    pub(crate) fn key(&mut self, id: &str, prop: Prop, t: i32, v: i32, ease: Ease) {
        let key = Key { t, v, ease };
        let track = self
            .tracks
            .iter_mut()
            .rev()
            .find(|track| track.node == id && track.prop == prop);
        match track {
            Some(track) => {
                // A later key at the same time replaces the earlier one.
                track.keys.retain(|known| known.t < t);
                track.keys.push(key);
            }
            None => self.tracks.push(Track {
                node: id.to_owned(),
                prop,
                keys: vec![key],
            }),
        }
    }

    /// Moves a property to `to` during `[start, end]`, from where the last key left it.
    pub(crate) fn change(&mut self, id: &str, prop: Prop, start: i32, end: i32, to: i32) {
        let before = self
            .tracks
            .iter()
            .rev()
            .find(|track| track.node == id && track.prop == prop)
            .and_then(|track| track.keys.last())
            .map(|key| key.v)
            .or_else(|| {
                self.nodes
                    .iter()
                    .find(|node| node.id == id)
                    .and_then(|node| node.field(prop))
            })
            .unwrap_or(0);
        self.key(id, prop, start, before, Ease::Smooth);
        self.key(id, prop, end, to, Ease::Smooth);
    }

    /// Adds a node that fades in at `t`.
    pub(crate) fn appear(&mut self, node: Node, t: i32) {
        let id = node.id.clone();
        self.nodes.push(node);
        self.key(&id, Prop::Opacity, t, 0, Ease::Smooth);
        self.key(&id, Prop::Opacity, t + QUICK, 1000, Ease::Smooth);
    }

    /// Adds a node that is drawn from its start to its end.
    pub(crate) fn sketch(&mut self, node: Node, t: i32, length: i32) {
        let id = node.id.clone();
        self.nodes.push(node);
        self.key(&id, Prop::Draw, t, 0, Ease::Linear);
        self.key(&id, Prop::Draw, t + length, 1000, Ease::Linear);
    }

    /// Makes the scene. The source and its status come from the host and never from a
    /// template or a model (`GM-AGT-12`).
    pub(crate) fn into_scene(self, subject: &Subject) -> Result<Scene, AuthorError> {
        let steps = self
            .moments
            .iter()
            .map(|moment| Step {
                t: moment.start,
                title: moment.title.clone(),
                say: (!moment.say.is_empty()).then(|| moment.say.clone()),
                anchor: Some(Anchor {
                    path: subject.path.clone(),
                    line: Some(moment.line.unwrap_or(subject.line)),
                    declaration: Some(subject.name.clone()),
                }),
                ask: moment.ask.clone(),
            })
            .collect();
        let [w, h] = self.size.unwrap_or([WIDTH, HEIGHT]);
        let canvas = Canvas { w, h };
        let scene = Scene {
            format: "grandmath.scene".into(),
            version: 1,
            id: identifier(&subject.name),
            title: subject.name.clone(),
            summary: subject.doc.as_deref().map(first_sentence),
            profile: Profile::Core,
            canvas,
            duration: self.now.max(1),
            source: Source {
                origin: match subject.language {
                    crate::Language::Lean => Origin::Lean,
                    crate::Language::Rust => Origin::Rust,
                },
                status: subject.status,
                repo: subject.repo.clone(),
                rev: subject.rev.clone(),
                module: Some(subject.module.clone()),
                declaration: Some(subject.name.clone()),
                toolchain: subject.toolchain.clone(),
                axioms: (subject.status != Status::Illustration)
                    .then(|| subject.axioms.clone())
                    .flatten(),
                content_hash: None,
            },
            nodes: self.nodes,
            tracks: self.tracks,
            steps,
        };
        scene.check().map_err(AuthorError::Scene)?;
        Ok(scene)
    }
}

/// A scene identifier from any name.
pub(crate) fn identifier(name: &str) -> String {
    const LONGEST: usize = 100;
    let mut id: String = name
        .chars()
        .map(|character| match character {
            'a'..='z' | '0'..='9' | '.' | '_' => character,
            'A'..='Z' => character.to_ascii_lowercase(),
            _ => '-',
        })
        .collect();
    id.truncate(LONGEST);
    if !id.starts_with(|first: char| first.is_ascii_lowercase() || first.is_ascii_digit()) {
        id.insert(0, 'x');
    }
    id
}

/// Up to the first full stop that ends a sentence, in one line.
pub(crate) fn first_sentence(text: &str) -> String {
    const LONGEST: usize = 240;
    let text = plain(text);
    let end = text
        .match_indices(". ")
        .map(|(at, _)| at)
        .find(|at| !text[..*at].ends_with("e.g") && !text[..*at].ends_with("i.e"))
        .map_or(text.len(), |at| at + 1);
    let sentence = &text[..end];
    match sentence.char_indices().nth(LONGEST) {
        Some((cut, _)) => format!("{}…", sentence[..cut].trim_end()),
        None => sentence.to_owned(),
    }
}

/// Without the marks of Markdown, in one line.
pub(crate) fn plain(text: &str) -> String {
    let text = text.replace("**", "").replace('`', "");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_identifiers() {
        assert_eq!(identifier("Nat.gcd_comm'"), "nat.gcd_comm-");
        assert_eq!(identifier("«α β»"), "x-----");
    }

    #[test]
    fn the_first_sentence_is_plain() {
        let doc = "**The Riemann\n Hypothesis**, e.g. `ζ`. More.";
        assert_eq!(first_sentence(doc), "The Riemann Hypothesis, e.g. ζ.");
    }

    #[test]
    fn a_change_starts_where_the_last_one_ended() {
        let mut picture = Picture::default();
        picture.nodes.push(Node {
            x: Some(5),
            ..node("a", Kind::Rect)
        });
        picture.change("a", Prop::X, 10, 20, 50);
        picture.change("a", Prop::X, 20, 30, 70);
        let keys: Vec<(i32, i32)> = picture.tracks[0]
            .keys
            .iter()
            .map(|key| (key.t, key.v))
            .collect();
        assert_eq!(keys, [(10, 5), (20, 50), (30, 70)]);
    }
}
