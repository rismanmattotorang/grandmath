//! `T-proof`: what a theorem builds on, in layers, and then the theorem.

use std::collections::BTreeMap;

use gm_layout::{Layout, Size, Spacing, layered};
use gm_scene::{Graph, Kind, Node, Role, Vertex};

use crate::listing::Listing;
use crate::measure::{count, shorten, text_width};
use crate::picture::{HEIGHT, MARGIN, Picture, QUICK, WIDTH, first_sentence, node};
use crate::statement::{last_part, title_word};
use crate::{AuthorError, Subject};

/// The declarations below a theorem, as far as they are shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dependencies {
    /// The first one is the theorem itself. The others follow in order of their distance
    /// from it, so that leaving out the last ones never leaves a gap.
    pub items: Vec<Dependency>,
    /// How many more there are that are not in `items`, as far as that is known.
    pub hidden: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    pub name: String,
    /// The word that introduces it, such as `def`.
    pub word: String,
    pub doc: Option<String>,
    /// Positions in `items` of what it uses.
    pub uses: Vec<usize>,
}

const LARGEST_TEXT: i32 = 22_000;
const SMALLEST_TEXT: i32 = 15_000;
const WIDEST_LABEL: i32 = 330_000;
const EDGE_WIDTH: i32 = 2_500;

struct Placed {
    layout: Layout,
    labels: Vec<String>,
    sizes: Vec<Size>,
    /// From what is used to what uses it.
    edges: Vec<(usize, usize)>,
    text: i32,
}

/// The picture of a proof. Each layer appears after everything it uses.
pub fn proof(subject: &Subject, dependencies: &Dependencies) -> Result<Picture, AuthorError> {
    if dependencies.items.len() < 2 {
        return Err(AuthorError::Empty("a proof that names nothing"));
    }
    let code = subject.statement.trim_end();
    let width = WIDTH - MARGIN * 2;
    let listing = Listing::new(code, width, 190_000);
    let mut picture = Picture::default();
    let mut source = listing.node("code", [MARGIN, MARGIN], width, subject.language);
    source.alt = Some(format!("The source text of {}", subject.name));
    let writing = count(code.chars().count())
        .saturating_mul(12)
        .clamp(QUICK, 1_800);
    picture.sketch(source, 0, writing);
    let about = subject
        .doc
        .as_deref()
        .map_or_else(String::new, first_sentence);
    picture.moment(
        "statement",
        &format!("{} {}", title_word(&subject.word), last_part(&subject.name)),
        &about,
    );
    picture.now = writing;
    picture.rest();

    let top = MARGIN + listing.height() + 40_000;
    let (placed, shown) = place(&dependencies.items, width, HEIGHT - MARGIN - top);
    let hidden = dependencies.hidden + dependencies.items.len() - shown;
    let items = &dependencies.items[..shown];
    let corner = [
        MARGIN + (width - placed.layout.size[0]) / 2,
        top + (HEIGHT - MARGIN - top - placed.layout.size[1]) / 2,
    ];

    let mut layers: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (item, layer) in placed.layout.layers.iter().enumerate() {
        layers.entry(*layer).or_default().push(item);
    }
    // Lines go below boxes, so they come first in the list. They get their tracks with the
    // box that they lead to.
    for (index, route) in placed.layout.routes.iter().enumerate() {
        picture.nodes.push(Node {
            x: Some(corner[0]),
            y: Some(corner[1]),
            points: Some(route.clone()),
            stroke: Some(Role::Muted),
            stroke_width: Some(EDGE_WIDTH),
            ..node(format!("use-{index}"), Kind::Path)
        });
    }
    let last = layers.len() - 1;
    for (order, members) in layers.values().enumerate() {
        let (title, mut say) = words(items, members, order, last, subject);
        if order == 0 && hidden > 0 {
            say.push_str(&format!(
                " {hidden} more {} not shown.",
                if hidden == 1 { "is" } else { "are" }
            ));
        }
        let name = if order == last {
            "conclusion".to_owned()
        } else {
            format!("layer:{order}")
        };
        picture.moment(name, title, &say);
        let start = picture.now;
        for (index, (_, to)) in placed.edges.iter().enumerate() {
            if members.contains(to) {
                let id = format!("use-{index}");
                picture.key(&id, gm_scene::Prop::Draw, start, 0, gm_scene::Ease::Smooth);
                picture.key(
                    &id,
                    gm_scene::Prop::Draw,
                    start + QUICK * 2,
                    1000,
                    gm_scene::Ease::Smooth,
                );
            }
        }
        let arrives = if order == 0 { start } else { start + QUICK };
        for (at, item) in members.iter().enumerate() {
            let box_node = vertex(&placed, *item, &items[*item], corner);
            picture.appear(box_node, arrives + count(at) * 120);
        }
        picture.now = arrives + count(members.len()) * 120 + QUICK;
        picture.rest();
    }
    Ok(picture)
}

fn vertex(placed: &Placed, item: usize, about: &Dependency, corner: [i32; 2]) -> Node {
    let (place, size) = (placed.layout.places[item], placed.sizes[item]);
    let role = match about.word.as_str() {
        _ if item == 0 => Role::Accent,
        "theorem" | "lemma" => Role::Teal,
        "axiom" => Role::Rust,
        _ => Role::Paper,
    };
    let graph = Graph {
        vertices: vec![Vertex {
            id: "box".into(),
            label: placed.labels[item].clone(),
            role: Some(role),
            x: 0,
            y: 0,
            w: size.w,
            h: size.h,
        }],
        edges: Vec::new(),
    };
    Node {
        x: Some(corner[0] + place[0]),
        y: Some(corner[1] + place[1]),
        size: Some(placed.text),
        alt: Some(format!("{} {}", about.word, about.name)),
        ..graph.into_node(format!("item-{item}"))
    }
}

/// Finds the largest text with which the boxes fit, and leaves out the farthest ones if
/// even the smallest is too large.
fn place(items: &[Dependency], width: i32, height: i32) -> (Placed, usize) {
    let mut shown = items.len();
    loop {
        let items = &items[..shown];
        let mut text = LARGEST_TEXT;
        while text >= SMALLEST_TEXT {
            let placed = arrange(items, text, height);
            let fits = placed.layout.size[0] <= width && placed.layout.size[1] <= height;
            if fits || shown <= 2 {
                return (placed, shown);
            }
            text -= 1_000;
        }
        shown -= 1;
    }
}

fn arrange(items: &[Dependency], text: i32, height: i32) -> Placed {
    let labels = labels(items, text);
    let box_height = text * 2;
    let sizes: Vec<Size> = labels
        .iter()
        .map(|label| Size {
            w: text_width(label, text) + text * 3 / 2,
            h: box_height,
        })
        .collect();
    let edges: Vec<(usize, usize)> = items
        .iter()
        .enumerate()
        .flat_map(|(user, item)| {
            let known = item.uses.iter().filter(|used| **used < items.len());
            known.map(move |used| (*used, user))
        })
        .filter(|(used, user)| used != user)
        .collect();
    let spacing = |below| Spacing {
        beside: text,
        below,
    };
    let close = text * 2;
    let mut layout = layered(&sizes, &edges, spacing(close));
    let rows = count(layout.layers.iter().max().map_or(0, |layer| layer + 1));
    if rows > 1 && layout.size[1] < height {
        let free = (height - rows * box_height) / (rows - 1);
        layout = layered(&sizes, &edges, spacing(free.clamp(close, 120_000)));
    }
    Placed {
        layout,
        labels,
        sizes,
        edges,
        text,
    }
}

/// The last part of each name, with one part more where two would look the same.
fn labels(items: &[Dependency], text: i32) -> Vec<String> {
    items
        .iter()
        .map(|item| {
            let short = last_part(&item.name);
            let same = items
                .iter()
                .filter(|other| last_part(&other.name) == short)
                .count();
            let space = item.name[..item.name.len() - short.len()].trim_end_matches('.');
            let label = if same > 1 && !space.is_empty() {
                format!("{}.{short}", last_part(space))
            } else {
                short.to_owned()
            };
            shorten(&label, text, WIDEST_LABEL)
        })
        .collect()
}

fn words(
    items: &[Dependency],
    members: &[usize],
    order: usize,
    last: usize,
    subject: &Subject,
) -> (&'static str, String) {
    if order == last {
        let say = format!(
            "With these, the source builds {}.",
            last_part(&subject.name)
        );
        return ("Put together", say);
    }
    let title = if order == 0 {
        "What it starts from"
    } else {
        "What comes next"
    };
    const TOLD: usize = 2;
    let mut told: Vec<String> = members
        .iter()
        .filter_map(|item| {
            let item = &items[*item];
            let doc = item.doc.as_deref().map(first_sentence)?;
            (!doc.is_empty()).then(|| format!("{}: {doc}", last_part(&item.name)))
        })
        .take(TOLD)
        .collect();
    if told.is_empty() {
        let names: Vec<&str> = members
            .iter()
            .take(4)
            .map(|item| last_part(&items[*item].name))
            .collect();
        let more = members.len() - names.len();
        told.push(if more > 0 {
            format!("{} and {more} more.", names.join(", "))
        } else {
            format!("{}.", names.join(", "))
        });
    }
    (title, told.join(" "))
}
