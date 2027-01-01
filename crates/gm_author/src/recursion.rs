//! `T-recursion`: the calls of a recursive function with sample arguments, first down and
//! then back up with their values.

use gm_layout::{Layout, Size, Spacing, layered};
use gm_scene::{Graph, Kind, Node, Prop, Role, Vertex};

use crate::listing::Listing;
use crate::measure::{TEXT_LINE, count, share, shorten, text_width};
use crate::picture::{HEIGHT, MARGIN, Picture, QUICK, WIDTH, first_sentence, node, text};
use crate::statement::last_part;
use crate::{AuthorError, Subject};

/// What happened when the function ran. The values come from running it, never from a
/// model (`GM-AGT-19`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trace {
    /// In the order in which the calls started. The first has no parent.
    pub calls: Vec<Call>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    /// The call that made this one, by its position.
    pub parent: Option<usize>,
    pub arguments: Vec<String>,
    pub value: String,
}

const CODE_WIDTH: i32 = 690_000;
const LEFT: i32 = MARGIN + CODE_WIDTH + 70_000;
const MOST_CALLS: usize = 24;
const TEXTS: [i32; 7] = [30_000, 27_000, 24_000, 21_000, 18_000, 16_000, 14_000];

/// The picture of a recursion. `code` is the whole definition.
pub fn recursion(subject: &Subject, code: &str, trace: &Trace) -> Result<Picture, AuthorError> {
    if trace.calls.is_empty() {
        return Err(AuthorError::Empty("a function that was not called"));
    }
    let name = last_part(&subject.name);
    let room = [WIDTH - MARGIN - LEFT, HEIGHT - MARGIN * 2];
    let Arranged {
        text_size,
        labels,
        sizes,
        edges,
        layout,
    } = arrange(name, &trace.calls, room);
    let calls = &trace.calls[..labels.len()];
    let hidden = trace.calls.len() - calls.len();
    let code = code.trim_end();
    let mut picture = Picture::default();
    let listing = Listing::new(code, CODE_WIDTH, HEIGHT - MARGIN * 2);
    let source = listing.node("code", [MARGIN, MARGIN], CODE_WIDTH, subject.language);
    let writing = count(code.chars().count())
        .saturating_mul(10)
        .clamp(QUICK, 1_800);
    picture.sketch(source, 0, writing);
    let about = subject
        .doc
        .as_deref()
        .map_or_else(String::new, first_sentence);
    picture.moment("definition", &format!("The function {name}"), &about);
    picture.now = writing;
    picture.rest();

    let corner = [
        LEFT + (room[0] - layout.size[0]) / 2,
        MARGIN + ((room[1] - layout.size[1]) / 2).max(0),
    ];
    let box_height = text_size * 2;
    for (index, (from, _)) in edges.iter().enumerate() {
        let mut route = layout.routes[index].clone();
        // The line starts below the value's row, where the value will stand.
        if let Some(first) = route.first_mut() {
            first[1] = layout.places[*from][1] + box_height;
        }
        picture.nodes.push(Node {
            x: Some(corner[0]),
            y: Some(corner[1]),
            points: Some(route),
            stroke: Some(Role::Muted),
            stroke_width: Some(2_500),
            ..node(format!("step-{index}"), Kind::Path)
        });
    }
    for (at, call) in calls.iter().enumerate() {
        let title = if at == 0 {
            format!("Start with {}", said(name, call))
        } else {
            format!("Call {}", said(name, call))
        };
        let ends = !trace.calls.iter().any(|other| other.parent == Some(at));
        let say = match call.parent {
            Some(up) if ends => format!(
                "{} needs this value. It is known at once.",
                said(name, &calls[up])
            ),
            Some(up) => format!("{} needs this value first.", said(name, &calls[up])),
            None if ends => "The value is known at once.".to_owned(),
            None => "To find its value, the function calls itself.".to_owned(),
        };
        picture.moment(format!("call:{at}"), &title, &say);
        let start = picture.now;
        if let Some(edge) = edges.iter().position(|(_, to)| *to == at) {
            let id = format!("step-{edge}");
            picture.key(&id, Prop::Draw, start, 0, gm_scene::Ease::Smooth);
            picture.key(&id, Prop::Draw, start + QUICK, 1000, gm_scene::Ease::Smooth);
        }
        let graph = Graph {
            vertices: vec![Vertex {
                id: "call".into(),
                label: labels[at].clone(),
                role: Some(if ends { Role::Teal } else { Role::Paper }),
                x: 0,
                y: 0,
                w: sizes[at].w,
                h: box_height,
            }],
            edges: Vec::new(),
        };
        picture.appear(
            Node {
                x: Some(corner[0] + layout.places[at][0]),
                y: Some(corner[1] + layout.places[at][1]),
                size: Some(text_size),
                ..graph.into_node(format!("call-{at}"))
            },
            start + if at == 0 { 0 } else { QUICK / 2 },
        );
        picture.rest();
    }

    let answer = &calls[0].value;
    let more = if hidden > 0 {
        format!(" {hidden} more calls are not shown.")
    } else {
        String::new()
    };
    picture.moment(
        "values",
        &format!("The value is {answer}"),
        &format!(
            "Each value goes back to the call that needed it, up to {} = {answer}.{more}",
            said(name, &calls[0])
        ),
    );
    for (order, at) in (0..calls.len()).rev().enumerate() {
        let appears = picture.now + count(order) * 250;
        let value = format!("= {}", calls[at].value);
        let width = text_width(&value, text_size);
        let place = [
            corner[0] + layout.places[at][0] + (sizes[at].w - width) / 2 + text_size * 2,
            corner[1] + layout.places[at][1] + box_height,
        ];
        let role = if at == 0 { Role::Accent } else { Role::Teal };
        picture.appear(
            text(format!("value-{at}"), place, text_size, role, &value),
            appears,
        );
    }
    picture.now += count(calls.len()) * 250 + QUICK;
    picture.rest();
    Ok(picture)
}

struct Arranged {
    text_size: i32,
    /// One for each call that is shown.
    labels: Vec<String>,
    sizes: Vec<Size>,
    edges: Vec<(usize, usize)>,
    layout: Layout,
}

/// Finds the largest text with which the calls fit. If even the smallest is too large, the
/// last calls are left out.
fn arrange(name: &str, calls: &[Call], room: [i32; 2]) -> Arranged {
    let mut shown = calls.len().min(MOST_CALLS);
    loop {
        for text_size in TEXTS {
            let arranged = arrange_with(name, &calls[..shown], room, text_size);
            let [width, height] = arranged.layout.size;
            let smallest = shown == 1 && text_size == TEXTS[TEXTS.len() - 1];
            if (width <= room[0] && height <= room[1]) || smallest {
                return arranged;
            }
        }
        shown -= 1;
    }
}

fn arrange_with(name: &str, calls: &[Call], room: [i32; 2], text_size: i32) -> Arranged {
    let labels: Vec<String> = calls
        .iter()
        .map(|call| shorten(&said(name, call), text_size, room[0] / 2))
        .collect();
    // Below each call there is a line for its value.
    let sizes: Vec<Size> = labels
        .iter()
        .zip(calls)
        .map(|(label, call)| {
            let value = text_width(&call.value, text_size) + text_size;
            Size {
                w: text_width(label, text_size).max(value) + text_size * 3 / 2,
                h: text_size * 2 + share(text_size, TEXT_LINE),
            }
        })
        .collect();
    let edges: Vec<(usize, usize)> = calls
        .iter()
        .enumerate()
        .filter_map(|(at, call)| call.parent.filter(|up| *up < at).map(|up| (up, at)))
        .collect();
    let spacing = Spacing {
        beside: text_size / 2,
        below: text_size * 3 / 4,
    };
    Arranged {
        text_size,
        layout: layered(&sizes, &edges, spacing),
        labels,
        sizes,
        edges,
    }
}

fn said(name: &str, call: &Call) -> String {
    format!("{name} {}", call.arguments.join(" "))
}
