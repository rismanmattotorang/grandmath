//! `T-translation`: a function in Rust, the same function in Lean, and what the translation
//! adds or leaves open.

use gm_scene::{Kind, Node, Prop, Role};

use crate::listing::Listing;
use crate::measure::{TEXT_LINE, count, share, shorten};
use crate::picture::{HEIGHT, MARGIN, Picture, QUICK, WIDTH, first_sentence, node, text};
use crate::statement::{NARROW, last_part};
use crate::{AuthorError, Language, Subject};

/// The other side of the translation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translated {
    /// The name in Lean.
    pub name: String,
    pub source: String,
    pub notes: Vec<Note>,
}

/// Something to know about the translation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// What a storyboard calls it.
    pub name: String,
    pub title: String,
    pub say: String,
}

const HEADING: i32 = 24_000;
const HEADING_ROOM: i32 = 44_000;
const GAP: i32 = 50_000;
const NOTE: i32 = 26_000;
const NOTE_ROOM: i32 = 62_000;
const BAR: i32 = 6_000;
const LOWEST: i32 = 620_000;

/// Where the two listings go.
struct Page {
    size: [i32; 2],
    width: i32,
    rust: [i32; 2],
    lean: [i32; 2],
    notes: i32,
}

/// The picture of a translation. `subject` is the Rust function, with its whole source.
pub fn translation(subject: &Subject, translated: &Translated) -> Result<Picture, AuthorError> {
    let rust = subject.source.as_deref().unwrap_or(&subject.statement);
    let (rust, lean) = (rust.trim_end(), translated.source.trim_end());
    if rust.is_empty() || lean.is_empty() {
        return Err(AuthorError::Empty("an empty translation"));
    }
    let notes = count(translated.notes.len()) * NOTE_ROOM;
    let (page, from, to) = set(rust, lean, notes);
    let mut picture = Picture {
        size: Some(page.size),
        ..Picture::default()
    };
    let name = last_part(&subject.name.replace("::", ".")).to_owned();

    let sides = [
        (Language::Rust, &from, page.rust, rust, &subject.name),
        (Language::Lean, &to, page.lean, lean, &translated.name),
    ];
    for (language, listing, at, code, full) in sides {
        let (id, title) = match language {
            Language::Rust => ("rust", format!("{name} in Rust")),
            Language::Lean => ("lean", "The same in Lean".to_owned()),
        };
        let words = match language {
            Language::Rust => subject
                .doc
                .as_deref()
                .map_or_else(String::new, first_sentence),
            Language::Lean => {
                "Charon read the compiled form of the Rust code, and Aeneas wrote it as a Lean function.".to_owned()
            }
        };
        let cut = if listing.hidden > 0 {
            " The end is cut off here; the editor shows all of it."
        } else {
            ""
        };
        let start = picture.now;
        let heading = match language {
            Language::Rust => "Rust",
            Language::Lean => "Lean",
        };
        picture.appear(
            text(format!("{id}-heading"), at, HEADING, Role::Teal, heading),
            start,
        );
        let below = [at[0], at[1] + HEADING_ROOM];
        let mut source = listing.node(id, below, page.width, language);
        source.alt = Some(format!("The source text of {full}"));
        let writing = count(code.chars().count())
            .saturating_mul(10)
            .clamp(QUICK, 1_800);
        picture.sketch(source, start, writing);
        picture.moment(id, &title, format!("{words}{cut}").trim());
        picture.now = start + writing;
        picture.rest();
    }
    let width = page.size[0] - MARGIN * 2 - 30_000;
    for (at, note) in translated.notes.iter().enumerate() {
        let top = page.notes + count(at) * NOTE_ROOM;
        let start = picture.now;
        let bar = Node {
            x: Some(MARGIN),
            y: Some(top),
            w: Some(BAR),
            h: Some(0),
            fill: Some(Role::Accent),
            ..node(format!("bar-{at}"), Kind::Rect)
        };
        picture.nodes.push(bar);
        picture.change(
            &format!("bar-{at}"),
            Prop::H,
            start,
            start + QUICK,
            share(NOTE, TEXT_LINE),
        );
        picture.appear(
            text(
                format!("note-{at}"),
                [MARGIN + 30_000, top],
                NOTE,
                Role::Ink,
                &shorten(&note.title, NOTE, width),
            ),
            start,
        );
        picture.moment(note.name.clone(), &note.title, &note.say);
        picture.rest();
    }
    Ok(picture)
}

/// Above each other if both fit, because that is readable next to an editor, and otherwise
/// side by side.
fn set(rust: &str, lean: &str, notes: i32) -> (Page, Listing, Listing) {
    let width = NARROW - MARGIN * 2;
    let room = HEIGHT - MARGIN * 2 - HEADING_ROOM * 2 - GAP * 2 - notes;
    let from = Listing::new(rust, width, room * 2 / 5);
    let to = Listing::new(lean, width, room - from.height());
    if from.hidden == 0 && to.hidden == 0 {
        let second = MARGIN + HEADING_ROOM + from.height() + GAP;
        let end = second + HEADING_ROOM + to.height() + GAP;
        let page = Page {
            size: [NARROW, (end + notes + MARGIN).max(LOWEST)],
            width,
            rust: [MARGIN, MARGIN],
            lean: [MARGIN, second],
            notes: end,
        };
        return (page, from, to);
    }
    let width = (WIDTH - MARGIN * 2 - GAP) / 2;
    let end = HEIGHT - MARGIN - notes;
    let room = end - MARGIN - HEADING_ROOM - GAP;
    let page = Page {
        size: [WIDTH, HEIGHT],
        width,
        rust: [MARGIN, MARGIN],
        lean: [MARGIN + width + GAP, MARGIN],
        notes: end,
    };
    (
        page,
        Listing::new(rust, width, room),
        Listing::new(lean, width, room),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{check_layout, scene};
    use gm_scene::{Origin, Status};

    fn subject(source: &str) -> Subject {
        Subject {
            name: "euclid::gcd".into(),
            word: "fn".into(),
            language: Language::Rust,
            module: "src.lib".into(),
            path: "src/lib.rs".into(),
            line: 4,
            doc: Some("The greatest common divisor. More.".into()),
            statement: String::new(),
            source: Some(source.into()),
            repo: None,
            rev: None,
            toolchain: None,
            status: Status::Illustration,
            axioms: None,
        }
    }

    fn translated(source: &str) -> Translated {
        let note = |name: &str| Note {
            name: name.into(),
            title: "It may stop with an error".into(),
            say: "Words.".into(),
        };
        Translated {
            name: "euclid.gcd".into(),
            source: source.into(),
            notes: vec![note("fail"), note("trust")],
        }
    }

    #[test]
    fn both_sides_and_every_note_have_a_step() {
        let rust =
            "pub fn gcd(a: u32, b: u32) -> u32 {\n    if b == 0 { a } else { gcd(b, a % b) }\n}";
        let lean = "def gcd (a : Std.U32) (b : Std.U32) : Result Std.U32 := do\n  if b = 0#u32\n  then ok a\n  else let i ← a % b\n       gcd b i\npartial_fixpoint";
        for (rust, lean) in [
            (rust.to_owned(), lean.to_owned()),
            // Too long for one column.
            (
                format!("{rust}\n").repeat(12),
                format!("{lean}\n").repeat(12),
            ),
        ] {
            let about = subject(&rust);
            let scene = scene(&about, translation(&about, &translated(&lean)).unwrap()).unwrap();
            assert_eq!(scene.source.origin, Origin::Rust);
            assert_eq!(scene.steps.len(), 4);
            assert_eq!(scene.steps[0].title, "gcd in Rust");
            assert_eq!(check_layout(&scene), []);
            let said = |id: &str| scene.nodes.iter().find(|node| node.id == id).unwrap();
            let note = said("note-1").text.as_deref();
            assert_eq!(note, Some("It may stop with an error"));
        }
        let nothing = subject("");
        assert!(translation(&nothing, &translated("")).is_err());
    }
}
