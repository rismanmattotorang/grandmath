//! Kinds that are made of several shapes: code, graphs and charts. Everything here is
//! around the node's own origin; the frame puts it in its place.

use gm_scene::{Axis, Chart, Code, Form, Graph, Role, Series};

use crate::code::{Piece, pieces};
use crate::frame::{Align, DEFAULT_STROKE_WIDTH, Face, Mark};
use crate::geometry::{Outline, Vector};

/// The height of a line of code, in text sizes.
const CODE_LINE: f32 = 1.5;
/// The height that the painter gives a line of text, in text sizes.
pub(crate) const TEXT_LINE: f32 = 1.25;
const TINT: f32 = 0.18;
const CORNER: f32 = 6_000.;

/// Source code, split into coloured lines once.
pub(crate) struct Listing {
    lines: Vec<(String, Vec<Piece>)>,
    characters: usize,
    highlight: Vec<[u32; 2]>,
}

impl Listing {
    pub fn new(text: &str, language: &str, code: Code) -> Self {
        let lines: Vec<(String, Vec<Piece>)> = text
            .lines()
            .map(str::to_owned)
            .zip(pieces(text, language))
            .collect();
        Self {
            characters: lines.iter().map(|(line, _)| line.chars().count()).sum(),
            lines,
            highlight: code.highlight,
        }
    }

    /// `draw` is the share of the characters that are written so far.
    pub fn marks(&self, width: f32, size: f32, draw: f32) -> Vec<Mark> {
        let height = size * CODE_LINE;
        let mut left = (self.characters as f32 * draw).round() as usize;
        let mut marks: Vec<Mark> = Vec::new();
        for [first, last] in &self.highlight {
            let (first, last) = (*first as usize, (*last as usize).min(self.lines.len()));
            if first <= last && width > 0. {
                marks.push(Mark::Box {
                    at: Vector::new(-size / 2., (first - 1) as f32 * height),
                    size: Vector::new(width + size, (last + 1 - first) as f32 * height),
                    corner: size / 4.,
                    fill: Some((Role::Accent, TINT * draw)),
                    stroke: None,
                });
            }
        }
        for (row, (line, pieces)) in self.lines.iter().enumerate() {
            let length = line.chars().count();
            let shown = if left >= length {
                line.len()
            } else {
                line.char_indices()
                    .nth(left)
                    .map_or(line.len(), |(at, _)| at)
            };
            left = left.saturating_sub(length);
            if shown > 0 {
                let mut room = shown;
                marks.push(Mark::Text {
                    text: line[..shown].to_owned(),
                    at: Vector::new(
                        0.,
                        row as f32 * height + (CODE_LINE - TEXT_LINE) / 2. * size,
                    ),
                    size,
                    align: Align::Left,
                    face: Face::Code,
                    colours: pieces
                        .iter()
                        .map_while(|piece| {
                            let length = piece.length.min(room);
                            room -= length;
                            (length > 0).then_some(Piece {
                                length,
                                role: piece.role,
                            })
                        })
                        .collect(),
                });
            }
            if left == 0 {
                break;
            }
        }
        marks
    }
}

fn label(text: &str, middle: Vector, size: f32, align: Align, role: Role) -> Mark {
    Mark::Text {
        text: text.to_owned(),
        at: Vector::new(middle.x, middle.y - size * TEXT_LINE / 2.),
        size,
        align,
        face: Face::Interface,
        colours: vec![Piece {
            length: text.len(),
            role,
        }],
    }
}

fn point([x, y]: [i32; 2]) -> Vector {
    Vector::new(x as f32, y as f32)
}

/// Boxes with a tinted ground, a border in their colour and a label in ink, which stays
/// readable on every colour. `draw` is the share of each edge that is drawn.
pub(crate) fn graph(graph: &Graph, size: f32, stroke_width: f32, draw: f32) -> Vec<Mark> {
    let mut marks: Vec<Mark> = graph
        .edges
        .iter()
        .map(|edge| {
            let points: Vec<Vector> = edge.points.iter().copied().map(point).collect();
            Mark::Line {
                outline: Outline::polyline(&points, false).first(draw),
                role: edge.role.unwrap_or(Role::Muted),
                width: stroke_width,
                opacity: 1.,
            }
        })
        .collect();
    for vertex in &graph.vertices {
        let role = vertex.role.unwrap_or(Role::Paper);
        let extent = point([vertex.w, vertex.h]);
        let at = point([vertex.x, vertex.y]);
        let plain = matches!(role, Role::Paper | Role::None);
        let mut ground = |fill, stroke| {
            marks.push(Mark::Box {
                at,
                size: extent,
                corner: CORNER.min(extent.y / 2.),
                fill,
                stroke,
            });
        };
        let border = (if plain { Role::Muted } else { role }, stroke_width);
        // The paper below the tint hides edges that pass behind the box.
        ground(Some((Role::Paper, 1.)), Some(border));
        if !plain {
            ground(Some((role, TINT)), None);
        }
        let middle = Vector::new(at.x + extent.x / 2., at.y + extent.y / 2.);
        marks.push(label(&vertex.label, middle, size, Align::Centre, Role::Ink));
    }
    marks
}

/// A chart. The node's box is the area between the axes; texts stand around it.
pub(crate) fn chart(
    chart: &Chart,
    extent: Vector,
    size: f32,
    stroke_width: f32,
    draw: f32,
) -> Vec<Mark> {
    let share = |axis: &Axis, value: i32| {
        (value as f32 - axis.min as f32) / (axis.max as f32 - axis.min as f32)
    };
    let x = |value: i32| share(&chart.x, value) * extent.x;
    let y = |value: i32| (1. - share(&chart.y, value)) * extent.y;
    let line = |from: Vector, to: Vector, opacity: f32| Mark::Line {
        outline: Outline::polyline(&[from, to], false),
        role: Role::Muted,
        width: stroke_width.min(DEFAULT_STROKE_WIDTH as f32),
        opacity,
    };
    let mut marks = Vec::new();
    for tick in &chart.y.ticks {
        let at = y(tick.at);
        let (from, to) = (Vector::new(0., at), Vector::new(extent.x, at));
        marks.push(line(from, to, 0.3));
        let place = Vector::new(-size / 2., at);
        marks.push(label(&tick.text, place, size, Align::Right, Role::Muted));
    }
    for tick in &chart.x.ticks {
        let place = Vector::new(x(tick.at), extent.y + size);
        marks.push(label(&tick.text, place, size, Align::Centre, Role::Muted));
    }
    for (index, series) in chart.series.iter().enumerate() {
        match chart.form {
            Form::Line => {
                let points: Vec<Vector> = series
                    .points
                    .iter()
                    .map(|point| Vector::new(x(point[0]), y(point[1])))
                    .collect();
                marks.push(Mark::Line {
                    outline: Outline::polyline(&points, false).first(draw),
                    role: series.role,
                    width: stroke_width,
                    opacity: 1.,
                });
            }
            Form::Scatter => marks.extend(series.points.iter().map(|point| {
                let radius = stroke_width * 2. * draw;
                Mark::Box {
                    at: Vector::new(x(point[0]) - radius, y(point[1]) - radius),
                    size: Vector::new(radius * 2., radius * 2.),
                    corner: radius,
                    fill: Some((series.role, 0.8)),
                    stroke: None,
                }
            })),
            Form::Bar => {
                let width = bar_width(chart, extent.x);
                let middle = (chart.series.len() as f32 - 1.) / 2.;
                let ground = y(0.clamp(chart.y.min, chart.y.max));
                marks.extend(series.points.iter().map(|point| {
                    let top = ground + (y(point[1]) - ground) * draw;
                    Mark::Box {
                        at: Vector::new(
                            x(point[0]) + (index as f32 - middle - 0.5) * width,
                            top.min(ground),
                        ),
                        size: Vector::new(width, (top - ground).abs()),
                        corner: 0.,
                        fill: Some((series.role, 1.)),
                        stroke: None,
                    }
                }));
            }
            Form::Heatmap => {}
        }
    }
    marks.push(line(Vector::new(0., extent.y), extent, 1.));
    let mut texts = Vec::new();
    if let Some(name) = &chart.x.label {
        let place = Vector::new(extent.x / 2., extent.y + size * 2.4);
        texts.push(label(name, place, size, Align::Centre, Role::Ink));
    }
    if let Some(name) = &chart.y.label {
        // Upright above its axis, where it reads without turning the head.
        let place = Vector::new(0., -size * 1.2);
        texts.push(label(name, place, size, Align::Left, Role::Ink));
    }
    marks.append(&mut texts);
    if chart.series.len() > 1 {
        marks.extend(names(chart, extent, size, &y));
    }
    marks
}

/// Each series is named beside its last point, or in rows at the right for bars and dots.
fn names(chart: &Chart, extent: Vector, size: f32, y: &impl Fn(i32) -> f32) -> Vec<Mark> {
    let last = |series: &Series| series.points.last().map_or(0., |point| y(point[1]));
    let mut places: Vec<(f32, &Series)> = chart
        .series
        .iter()
        .enumerate()
        .map(|(index, series)| {
            let row = index as f32 * size * TEXT_LINE + size / 2.;
            (
                if chart.form == Form::Line {
                    last(series)
                } else {
                    row
                },
                series,
            )
        })
        .collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut free = f32::MIN;
    let mut marks = Vec::new();
    for (wish, series) in places {
        let at = wish.max(free);
        free = at + size * TEXT_LINE;
        let radius = size / 4.;
        marks.push(Mark::Box {
            at: Vector::new(extent.x + size / 2., at - radius),
            size: Vector::new(radius * 2., radius * 2.),
            corner: radius,
            fill: Some((series.role, 1.)),
            stroke: None,
        });
        let place = Vector::new(extent.x + size * 1.3, at);
        marks.push(label(&series.name, place, size, Align::Left, Role::Ink));
    }
    marks
}

/// Bars of one place share four fifths of the smallest distance between places.
fn bar_width(chart: &Chart, width: f32) -> f32 {
    let mut places: Vec<i32> = chart
        .series
        .iter()
        .flat_map(|series| series.points.iter().map(|point| point[0]))
        .collect();
    places.sort_unstable();
    places.dedup();
    let all = chart.x.max as f32 - chart.x.min as f32;
    let smallest = places
        .windows(2)
        .map(|pair| pair[1] as f32 - pair[0] as f32)
        .fold(all, f32::min);
    smallest / all * width * 0.8 / chart.series.len().max(1) as f32
}
