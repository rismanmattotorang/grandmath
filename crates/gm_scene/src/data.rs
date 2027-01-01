//! What a node's `data` holds, by the node's kind. `SPECS.md`, section 5.3.

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::check::Violation;
use crate::model::{Kind, Node, Role};

/// The `data` of a node, read and checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Data {
    Code(Code),
    Graph(Graph),
    Matrix(Matrix),
    Chart(Chart),
    Surface(Surface),
    /// The kind has no `data`.
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Code {
    /// First and last line of each marked part, counted from 1.
    #[serde(default)]
    pub highlight: Vec<[u32; 2]>,
}

/// A graph with every place written down, so that all renderers show the same drawing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graph {
    pub vertices: Vec<Vertex>,
    pub edges: Vec<Edge>,
}

/// A box with a label in its middle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vertex {
    pub id: String,
    pub label: String,
    /// The colour of the box. Paper if missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub points: Vec<[i32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
}

/// Rows of formulas between brackets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Matrix {
    pub rows: Vec<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chart {
    #[serde(rename = "type")]
    pub form: Form,
    pub x: Axis,
    pub y: Axis,
    pub series: Vec<Series>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    Line,
    Bar,
    Scatter,
    /// Only the React stage draws it.
    Heatmap,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Axis {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub min: i32,
    pub max: i32,
    #[serde(default)]
    pub ticks: Vec<Tick>,
}

/// A mark on an axis. Its text is given, because values are integers in a unit that only
/// the author knows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tick {
    pub at: i32,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Series {
    pub name: String,
    pub role: Role,
    /// `[x, y]`, or `[x, y, value]` in a heatmap. Each `x` is larger than the one before,
    /// except in a scatter chart and a heatmap.
    pub points: Vec<Vec<i32>>,
}

/// A surface in space, in milli-units around the middle of its floor, with `z` up. Exactly
/// one of the two forms is there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Surface {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh: Option<Mesh>,
    /// Heights in rows from the back to the front, over a square floor as wide as the node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<Vec<Vec<i32>>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mesh {
    pub vertices: Vec<[i32; 3]>,
    /// Places in `vertices`, counted from 0.
    pub triangles: Vec<[u32; 3]>,
}

impl Node {
    /// Reads `data` by the kind of the node. Paths of faults start with `data`.
    pub fn typed_data(&self) -> Result<Data, Vec<Violation>> {
        let data = self.data.as_ref();
        let missing = || {
            vec![fault(
                "data".into(),
                "this kind of node needs data".to_owned(),
            )]
        };
        match self.kind {
            Kind::Code => {
                let code: Code = data.map_or_else(|| Ok(Code::default()), read)?;
                finish(code.faults(), Data::Code(code))
            }
            Kind::Graph => {
                let graph: Graph = read(data.ok_or_else(missing)?)?;
                finish(graph.faults(), Data::Graph(graph))
            }
            Kind::Matrix => {
                let matrix: Matrix = read(data.ok_or_else(missing)?)?;
                finish(matrix.faults(), Data::Matrix(matrix))
            }
            Kind::Chart => {
                let chart: Chart = read(data.ok_or_else(missing)?)?;
                finish(chart.faults(), Data::Chart(chart))
            }
            Kind::Surface3d => {
                let surface: Surface = read(data.ok_or_else(missing)?)?;
                finish(surface.faults(), Data::Surface(surface))
            }
            Kind::Group
            | Kind::Rect
            | Kind::Circle
            | Kind::Path
            | Kind::Text
            | Kind::Math
            | Kind::Arrow => Ok(Data::Other),
        }
    }
}

fn finish(faults: Vec<Violation>, data: Data) -> Result<Data, Vec<Violation>> {
    if faults.is_empty() {
        Ok(data)
    } else {
        Err(faults)
    }
}

fn fault(path: String, message: String) -> Violation {
    Violation { path, message }
}

fn read<T: DeserializeOwned>(value: &Value) -> Result<T, Vec<Violation>> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        let path = match error.path().to_string().as_str() {
            "." => "data".to_owned(),
            inner => format!("data.{inner}"),
        };
        vec![fault(path, error.inner().to_string())]
    })
}

impl Code {
    fn faults(&self) -> Vec<Violation> {
        self.highlight
            .iter()
            .enumerate()
            .filter(|(_, [first, last])| *first == 0 || first > last)
            .map(|(index, _)| {
                fault(
                    format!("data.highlight[{index}]"),
                    "needs a first line of at least 1 and a last line that is not before it".into(),
                )
            })
            .collect()
    }
}

impl Graph {
    fn faults(&self) -> Vec<Violation> {
        let mut faults = Vec::new();
        let mut places = HashMap::with_capacity(self.vertices.len());
        for (index, vertex) in self.vertices.iter().enumerate() {
            if places.insert(vertex.id.as_str(), index).is_some() {
                faults.push(fault(
                    format!("data.vertices[{index}].id"),
                    format!("{:?} is used twice", vertex.id),
                ));
            }
            for (field, value) in [("w", vertex.w), ("h", vertex.h)] {
                if value < 0 {
                    faults.push(fault(
                        format!("data.vertices[{index}].{field}"),
                        "must not be negative".into(),
                    ));
                }
            }
        }
        for (index, edge) in self.edges.iter().enumerate() {
            for (field, end) in [("from", &edge.from), ("to", &edge.to)] {
                if !places.contains_key(end.as_str()) {
                    faults.push(fault(
                        format!("data.edges[{index}].{field}"),
                        format!("there is no vertex {end:?}"),
                    ));
                }
            }
            if edge.points.len() < 2 {
                faults.push(fault(
                    format!("data.edges[{index}].points"),
                    "needs two points".into(),
                ));
            }
        }
        faults
    }
}

impl Graph {
    /// A node that shows this graph, with everything else missing.
    pub fn into_node(self, id: impl Into<String>) -> Node {
        Node {
            data: serde_json::to_value(self).ok(),
            ..Node::new(id, Kind::Graph)
        }
    }
}

impl Matrix {
    /// The matrix as one formula. Both renderers use this, so that brackets and spacing
    /// agree.
    pub fn tex(&self) -> String {
        let rows: Vec<String> = self
            .rows
            .iter()
            .map(|row| {
                let entries: Vec<String> = row.iter().map(|entry| format!("{{{entry}}}")).collect();
                entries.join("&")
            })
            .collect();
        format!("\\begin{{bmatrix}}{}\\end{{bmatrix}}", rows.join("\\\\"))
    }

    fn faults(&self) -> Vec<Violation> {
        let width = self.rows.first().map_or(0, Vec::len);
        if width == 0 {
            return vec![fault("data.rows".into(), "needs an entry".into())];
        }
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.len() != width)
            .map(|(index, row)| {
                fault(
                    format!("data.rows[{index}]"),
                    format!("has {} entries; the first row has {width}", row.len()),
                )
            })
            .collect()
    }
}

impl Chart {
    fn faults(&self) -> Vec<Violation> {
        let mut faults = Vec::new();
        for (name, axis) in [("x", &self.x), ("y", &self.y)] {
            if axis.min >= axis.max {
                faults.push(fault(
                    format!("data.{name}.max"),
                    "must be larger than min".into(),
                ));
            }
            for (index, tick) in axis.ticks.iter().enumerate() {
                if !(axis.min..=axis.max).contains(&tick.at) {
                    faults.push(fault(
                        format!("data.{name}.ticks[{index}].at"),
                        "is outside the axis".into(),
                    ));
                }
            }
        }
        let length = if self.form == Form::Heatmap { 3 } else { 2 };
        let ordered = matches!(self.form, Form::Line | Form::Bar);
        for (series_index, series) in self.series.iter().enumerate() {
            let mut previous = None;
            for (index, point) in series.points.iter().enumerate() {
                let path = || format!("data.series[{series_index}].points[{index}]");
                let inside = point.len() == length
                    && (self.x.min..=self.x.max).contains(&point[0])
                    && (self.y.min..=self.y.max).contains(&point[1]);
                if !inside {
                    faults.push(fault(
                        path(),
                        format!("needs {length} numbers, inside both axes"),
                    ));
                    continue;
                }
                if ordered && previous.is_some_and(|previous| previous >= point[0]) {
                    faults.push(fault(
                        path(),
                        "must be to the right of the one before".into(),
                    ));
                }
                previous = Some(point[0]);
            }
        }
        faults
    }
}

impl Surface {
    fn faults(&self) -> Vec<Violation> {
        match (&self.mesh, &self.grid) {
            (Some(mesh), None) => mesh
                .triangles
                .iter()
                .enumerate()
                .filter(|(_, corners)| {
                    corners.iter().any(|corner| {
                        usize::try_from(*corner).map_or(true, |at| at >= mesh.vertices.len())
                    })
                })
                .map(|(index, _)| {
                    fault(
                        format!("data.mesh.triangles[{index}]"),
                        "names a vertex that is not there".into(),
                    )
                })
                .collect(),
            (None, Some(rows)) => {
                let width = rows.first().map_or(0, Vec::len);
                if rows.len() < 2 || width < 2 {
                    return vec![fault(
                        "data.grid".into(),
                        "needs 2 rows of 2 heights".into(),
                    )];
                }
                rows.iter()
                    .enumerate()
                    .filter(|(_, row)| row.len() != width)
                    .map(|(index, row)| {
                        fault(
                            format!("data.grid[{index}]"),
                            format!("has {} heights; the first row has {width}", row.len()),
                        )
                    })
                    .collect()
            }
            _ => vec![fault(
                "data".into(),
                "needs a mesh or a grid, and not both".into(),
            )],
        }
    }
}
