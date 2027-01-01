//! `T-statement`: reads a statement part by part. Every declaration can have this picture
//! (`GM-AUT-1`).

use gm_scene::{Kind, Node, Prop, Role};

use crate::listing::Listing;
use crate::measure::{TEXT_LINE, count, share, wrap};
use crate::picture::{HEIGHT, MARGIN, Picture, QUICK, WIDTH, first_sentence, node, text};
use crate::reading::{Given, read, thing};
use crate::{AuthorError, Subject};

const CODE_WIDTH: i32 = 900_000;
const CARD_PADDING: i32 = 20_000;
const CARD_GAP: i32 = 18_000;
const CARD_TEXT: i32 = 28_000;
const SMALL_TEXT: i32 = 22_000;
/// Room that is kept for the last card.
const CONCLUSION_HEIGHT: i32 = 230_000;
const GLOW: i32 = 280;
/// A short statement has its cards below it on a narrower canvas, because it is most often
/// seen in half a window, next to its code.
pub(crate) const NARROW: i32 = 1_100_000;
const LOWEST: i32 = 620_000;

/// Where things go.
#[derive(Clone, Copy)]
struct Page {
    height: i32,
    code_width: i32,
    code_top: i32,
    card_left: i32,
    card_width: i32,
    card_top: i32,
}

impl Page {
    fn beside() -> Self {
        let card_left = MARGIN + CODE_WIDTH + 80_000;
        Self {
            height: HEIGHT,
            code_width: CODE_WIDTH,
            code_top: MARGIN,
            card_left,
            card_width: WIDTH - MARGIN - card_left,
            card_top: MARGIN,
        }
    }

    /// Nothing if it does not fit.
    fn below(code: &str, given: &[Given]) -> Option<Self> {
        let width = NARROW - MARGIN * 2;
        let listing = Listing::new(code, width, HEIGHT / 3);
        let card_top = MARGIN + listing.height() + 50_000;
        let cards = needed(&one_by_one(given), width) + CONCLUSION_HEIGHT;
        let height = (card_top + cards + MARGIN).max(LOWEST);
        (listing.hidden == 0 && height <= HEIGHT).then_some(Self {
            height,
            code_width: width,
            code_top: MARGIN,
            card_left: MARGIN,
            card_width: width,
            card_top,
        })
    }
}

/// The picture of a statement: the code on the left, its meaning in cards on the right.
pub fn statement(subject: &Subject) -> Result<Picture, AuthorError> {
    let stated = subject.statement.trim_end();
    if stated.is_empty() {
        return Err(AuthorError::Empty("an empty statement"));
    }
    // With the whole source, the statement starts after attributes and modifiers.
    let (code, before) = subject
        .source
        .as_deref()
        .map(str::trim_end)
        .and_then(|source| Some((source, source.find(stated)?)))
        .unwrap_or((stated, 0));
    let around = |part: &std::ops::Range<usize>| (part.start + before)..(part.end + before);
    let reading = read(stated);
    let mut picture = Picture::default();
    let (page, listing) = if let Some(page) = Page::below(code, &reading.given) {
        picture.size = Some([NARROW, page.height]);
        (page, Listing::new(code, page.code_width, HEIGHT / 3))
    } else {
        let mut page = Page::beside();
        let listing = Listing::new(code, page.code_width, HEIGHT - MARGIN * 2);
        page.code_top += ((HEIGHT - MARGIN * 2 - listing.height()) / 4).min(120_000);
        page.card_top = page.code_top;
        (page, listing)
    };
    let top = page.code_top;
    picture.nodes.push(Node {
        x: Some(MARGIN),
        y: Some(top),
        w: Some(0),
        h: Some(0),
        fill: Some(Role::Accent),
        opacity: Some(0),
        ..node("focus", Kind::Rect)
    });
    let mut source = listing.node("code", [MARGIN, top], page.code_width, subject.language);
    source.alt = Some(format!("The source text of {}", subject.name));
    let writing = count(code.chars().count())
        .saturating_mul(12)
        .clamp(QUICK, 1_800);
    picture.sketch(source, 0, writing);

    let about = subject
        .doc
        .as_deref()
        .map_or_else(String::new, first_sentence);
    let more = if listing.hidden > 0 {
        " The end is cut off here; the editor shows all of it."
    } else {
        ""
    };
    picture.moment(
        "statement",
        &format!("{} {}", title_word(&subject.word), last_part(&subject.name)),
        &format!("{about}{more}"),
    );
    picture.now = writing;
    picture.rest();

    let mut cards = Cards {
        page,
        top: page.card_top,
        focused: false,
    };
    let is_theorem = is_theorem(&subject.word);
    let groups = grouped(&reading.given, page);
    let last = groups.len().saturating_sub(1);
    for (index, group) in groups.iter().enumerate() {
        let assumption = group.iter().any(|given| given.is_assumption());
        let words: Vec<String> = group.iter().map(|given| given.words()).collect();
        let title = if assumption {
            "What has to hold"
        } else {
            "What is given"
        };
        picture.moment(format!("given:{index}"), title, &sentence(&words));
        if index == last && is_theorem && reading.conclusion.is_some() && assumption {
            picture.moments[index + 1].ask =
                Some("What could follow from this? Think of an answer, then go on.".into());
        }
        let parts = group
            .iter()
            .filter_map(|given| listing.around(&around(&given.at)));
        cards.focus(&mut picture, parts, top);
        let role = if assumption { Role::Rust } else { Role::Teal };
        cards.add(
            &mut picture,
            &format!("given-{index}"),
            role,
            &words.join("\n"),
        );
        picture.rest();
    }

    if let Some(part) = &reading.conclusion {
        let (title, heading) = match subject.word.as_str() {
            "theorem" | "lemma" => ("What follows", "Then"),
            "axiom" => ("What is taken as true", "Without proof"),
            _ => ("What it gives", "The result"),
        };
        picture.moment("conclusion", title, &conclusion_words(subject, is_theorem));
        cards.focus(&mut picture, listing.around(&around(part)).into_iter(), top);
        let conclusion = &stated[part.clone()];
        let in_words = (!is_theorem).then(|| thing(conclusion, false)).flatten();
        match in_words {
            Some(words) => cards.add(
                &mut picture,
                "conclusion",
                Role::Accent,
                &format!("{heading} is {words}"),
            ),
            None => cards.conclusion(&mut picture, heading, conclusion, subject),
        }
        picture.rest();
    }
    Ok(picture)
}

pub(crate) fn is_theorem(word: &str) -> bool {
    matches!(word, "theorem" | "lemma")
}

fn conclusion_words(subject: &Subject, is_theorem: bool) -> String {
    if !is_theorem {
        return String::new();
    }
    // Nothing here has looked at the proof, so this says who claims it.
    match &subject.repo {
        Some(_) => format!(
            "This is what {} claims. The proof is in the source.",
            last_part(&subject.name)
        ),
        None => "The proof is in the source.".to_owned(),
    }
}

pub(crate) fn title_word(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The name without its namespaces.
pub(crate) fn last_part(name: &str) -> &str {
    if name.ends_with('»') {
        return name.rfind('«').map_or(name, |at| &name[at..]);
    }
    name.rfind('.').map_or(name, |at| &name[at + 1..])
}

fn sentence(words: &[String]) -> String {
    format!("{}.", words.join(". "))
}

/// Joins neighbours until all cards fit into `height`. Things and assumptions stay apart
/// as long as there is room.
fn grouped(given: &[Given], page: Page) -> Vec<Vec<&Given>> {
    let height = page.height - MARGIN - CONCLUSION_HEIGHT - page.card_top;
    let mut groups = one_by_one(given);
    while groups.len() > 1 && needed(&groups, page.card_width) > height {
        let smallest = (1..groups.len())
            .min_by_key(|at| groups[at - 1].len() + groups[*at].len())
            .unwrap_or(1);
        let mut joined = groups.remove(smallest);
        groups[smallest - 1].append(&mut joined);
    }
    groups
}

fn one_by_one(given: &[Given]) -> Vec<Vec<&Given>> {
    let mut groups: Vec<Vec<&Given>> = Vec::new();
    for given in given {
        match groups.last_mut() {
            // What a type is and its structure belong together.
            Some(group) if given.is_structure => group.push(given),
            _ => groups.push(vec![given]),
        }
    }
    groups
}

/// The height of the cards with the gaps after them.
fn needed(groups: &[Vec<&Given>], width: i32) -> i32 {
    groups
        .iter()
        .map(|group| {
            let words: Vec<String> = group.iter().map(|given| given.words()).collect();
            card_height(&words.join("\n"), width) + CARD_GAP
        })
        .sum()
}

fn card_lines(words: &str, width: i32) -> Vec<String> {
    const MOST: usize = 14;
    let mut lines = wrap(words, CARD_TEXT, width - CARD_PADDING * 2);
    if lines.len() > MOST {
        lines.truncate(MOST - 1);
        lines.push("…".into());
    }
    lines
}

fn card_height(words: &str, width: i32) -> i32 {
    count(card_lines(words, width).len()) * share(CARD_TEXT, TEXT_LINE) + CARD_PADDING * 2
}

struct Cards {
    page: Page,
    top: i32,
    focused: bool,
}

impl Cards {
    /// Moves the light in the code to some of its parts.
    fn focus(&mut self, picture: &mut Picture, parts: impl Iterator<Item = [i32; 4]>, top: i32) {
        let Some([x, y, w, h]) = parts.reduce(|a, b| {
            let (left, upper) = (a[0].min(b[0]), a[1].min(b[1]));
            let (right, lower) = (
                (a[0] + a[2]).max(b[0] + b[2]),
                (a[1] + a[3]).max(b[1] + b[3]),
            );
            [left, upper, right - left, lower - upper]
        }) else {
            return;
        };
        let start = picture.now;
        let places = [
            (Prop::X, MARGIN + x),
            (Prop::Y, top + y),
            (Prop::W, w),
            (Prop::H, h),
        ];
        if self.focused {
            for (prop, to) in places {
                picture.change("focus", prop, start, start + QUICK, to);
            }
        } else {
            for (prop, to) in places {
                picture.key("focus", prop, 0, to, gm_scene::Ease::Smooth);
            }
            picture.change("focus", Prop::Opacity, start, start + QUICK, GLOW);
            self.focused = true;
        }
    }

    fn ground(&mut self, picture: &mut Picture, id: &str, role: Role, height: i32) -> i32 {
        let top = self.top;
        picture.appear(
            Node {
                x: Some(self.page.card_left),
                y: Some(top),
                w: Some(self.page.card_width),
                h: Some(height),
                stroke: Some(role),
                stroke_width: Some(2_500),
                ..node(format!("{id}-card"), Kind::Rect)
            },
            picture.now + QUICK / 2,
        );
        self.top += height + CARD_GAP;
        top + CARD_PADDING
    }

    fn add(&mut self, picture: &mut Picture, id: &str, role: Role, words: &str) {
        let y = self.ground(picture, id, role, card_height(words, self.page.card_width));
        let shown = card_lines(words, self.page.card_width).join("\n");
        let node = text(
            id,
            [self.page.card_left + CARD_PADDING, y],
            CARD_TEXT,
            Role::Ink,
            &shown,
        );
        picture.appear(node, picture.now + QUICK / 2);
    }

    fn conclusion(&mut self, picture: &mut Picture, heading: &str, code: &str, subject: &Subject) {
        let width = self.page.card_width - CARD_PADDING * 2;
        let heading_height = share(SMALL_TEXT, TEXT_LINE) + 10_000;
        let room = self.page.height - MARGIN - self.top - CARD_PADDING * 2 - heading_height;
        let listing = Listing::new(code, width, room.max(60_000));
        let height = listing.height() + CARD_PADDING * 2 + heading_height;
        let y = self.ground(picture, "conclusion", Role::Accent, height);
        let left = self.page.card_left + CARD_PADDING;
        let appears = picture.now + QUICK / 2;
        picture.appear(
            text(
                "conclusion-heading",
                [left, y],
                SMALL_TEXT,
                Role::Muted,
                heading,
            ),
            appears,
        );
        let source = listing.node(
            "conclusion",
            [left, y + heading_height],
            width,
            subject.language,
        );
        picture.appear(source, appears);
    }
}
