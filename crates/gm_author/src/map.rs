//! A library as a map: folders as boxes in layers, each below what it imports. A box opens
//! into a map of its own. Everything in it is counted from the import lines of the source.

use std::collections::BTreeMap;

use gm_index::{Declaration, Library, ModuleId};
use gm_layout::{Cluster, ClusterId, Clusters, Layout, Link, Size, Spacing, layered};
use gm_scene::{Anchor, Ease, Graph, Kind, Node, Prop, Role, Scene, Status, Vertex};

use crate::measure::{count, shorten, text_width};
use crate::picture::{HEIGHT, MARGIN, Picture, QUICK, WIDTH, identifier, node};
use crate::{AuthorError, Language, Provenance, Subject};

/// A scene, and where its boxes are, so that a click can open one.
#[derive(Clone, Debug)]
pub struct Map {
    pub scene: Scene,
    pub places: Vec<Place>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub cluster: ClusterId,
    /// Left, top, width and height on the canvas.
    pub area: [i32; 4],
}

const MOST_BOXES: usize = 44;
/// With fewer boxes than this, the largest folders are opened too.
const ENOUGH_BOXES: usize = 14;
const FEWEST_BOXES: usize = 6;
/// More lines than this for each box hide the picture.
const LINES_EACH: usize = 2;
const TEXTS: [i32; 4] = [24_000, 21_000, 18_000, 15_000];
const WIDEST_LABEL: i32 = 300_000;
const MOST_STEPS: usize = 5;
const ROOM: [i32; 2] = [WIDTH - MARGIN * 2, HEIGHT - MARGIN * 2];

/// The clusters of a library's modules, for [`library_map`].
pub fn clusters(library: &Library) -> Clusters {
    Clusters::new(library.modules().map(|(_, name)| name))
}

/// Where a map starts: most libraries keep nearly everything in one folder, and a map with
/// that folder alone would say nothing.
pub fn start(clusters: &Clusters) -> ClusterId {
    let mut root = ClusterId(0);
    loop {
        let about = clusters.get(root);
        let main = about.children.iter().find(|child| {
            let child = clusters.get(**child);
            child.leaf.is_none() && child.count * 20 >= about.count * 19
        });
        match main {
            Some(main) if clusters.get(*main).children.len() > 1 => root = *main,
            _ => return root,
        }
    }
}

/// The map of what is inside `root`. `goals` are the theorems that the repository puts
/// forward; the boxes that hold them stand out.
pub fn library_map(
    title: &str,
    library: &Library,
    clusters: &Clusters,
    root: ClusterId,
    goals: &[Declaration],
    from: &Provenance,
) -> Result<Map, AuthorError> {
    let about = clusters.get(root);
    if about.children.is_empty() {
        return Err(AuthorError::Empty("a module without folders"));
    }
    let imports: Vec<(usize, usize)> = library
        .modules()
        .flat_map(|(module, _)| {
            let used = library.imports(module);
            used.map(move |used| (used.0 as usize, module.0 as usize))
        })
        .collect();
    let drawn = draw(clusters, root, &imports);
    let goals: Vec<&Declaration> = goals
        .iter()
        .filter(|goal| is_inside(clusters, root, clusters.leaf(goal.module.0 as usize)))
        .collect();

    let mut picture = Picture::default();
    let corner = [
        MARGIN + (ROOM[0] - drawn.size[0]) / 2,
        MARGIN + (ROOM[1] - drawn.size[1]) / 2,
    ];
    for (index, route) in drawn.routes.iter().enumerate() {
        picture.nodes.push(Node {
            x: Some(corner[0]),
            y: Some(corner[1]),
            points: Some(route.1.clone()),
            stroke: Some(Role::Muted),
            stroke_width: Some(route.2),
            ..node(format!("import-{index}"), Kind::Path)
        });
    }
    let rows = drawn.rows.iter().max().map_or(0, |row| row + 1);
    let each = rows.div_ceil(MOST_STEPS).max(1);
    let mut steps: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (at, row) in drawn.rows.iter().enumerate() {
        steps.entry(row / each).or_default().push(at);
    }
    let last = steps.len() - 1;
    for (order, members) in steps.values().enumerate() {
        let goal = goals.first().filter(|_| order == last);
        let (heading, say) = words(title, library, about, &drawn, members, order, goal);
        picture.moment(format!("layer:{order}"), &heading, &say);
        let start = picture.now;
        for (index, (to, _, _)) in drawn.routes.iter().enumerate() {
            if members.contains(to) {
                let id = format!("import-{index}");
                picture.key(&id, Prop::Draw, start, 0, Ease::Smooth);
                picture.key(&id, Prop::Draw, start + QUICK * 2, 1000, Ease::Smooth);
            }
        }
        for (place, at) in members.iter().enumerate() {
            let cluster = drawn.front[*at];
            let holds = |goal: &&Declaration| {
                is_inside(clusters, cluster, clusters.leaf(goal.module.0 as usize))
            };
            let role = if goals.iter().any(holds) {
                Role::Accent
            } else if clusters.get(cluster).leaf.is_some() {
                Role::Paper
            } else {
                Role::Teal
            };
            let node = a_box(clusters, &drawn, *at, role, corner);
            picture.appear(node, start + count(place) * 60);
        }
        picture.now = start + count(members.len()) * 60 + QUICK * 2;
        picture.rest();
    }
    let places = drawn
        .front
        .iter()
        .enumerate()
        .map(|(at, cluster)| {
            let (place, size) = (drawn.places[at], drawn.sizes[at]);
            let area = [corner[0] + place[0], corner[1] + place[1], size.w, size.h];
            Place {
                cluster: *cluster,
                area,
            }
        })
        .collect();
    let scene = finish(title, library, about, &goals, from, picture)?;
    Ok(Map { scene, places })
}

fn finish(
    title: &str,
    library: &Library,
    about: &Cluster,
    goals: &[&Declaration],
    from: &Provenance,
    picture: Picture,
) -> Result<Scene, AuthorError> {
    let goal = goals.first();
    let path = |module: ModuleId| match from.folder.as_str() {
        "" => library.module_path(module).to_owned(),
        folder => format!("{folder}/{}", library.module_path(module)),
    };
    let name = if about.name.is_empty() {
        title.to_owned()
    } else {
        format!("{title}: {}", about.name)
    };
    let subject = Subject {
        name,
        word: "library".into(),
        language: Language::Lean,
        module: about.name.clone(),
        path: goal.map_or_else(String::new, |goal| path(goal.module)),
        line: goal.map_or(1, |goal| goal.line),
        doc: Some(format!("The map of {}.", modules(about.count))),
        statement: String::new(),
        source: None,
        repo: from.repo.clone(),
        rev: from.rev.clone(),
        toolchain: from.toolchain.clone(),
        status: if goal.is_some() {
            Status::Claimed
        } else {
            Status::Illustration
        },
        axioms: None,
    };
    let mut scene = picture.into_scene(&subject)?;
    scene.id = format!("map.{}", identifier(&subject.name));
    scene.source.declaration = goal.map(|goal| goal.name.clone());
    scene.source.module = (!about.name.is_empty()).then(|| about.name.clone());
    // A layer stands for many files, so only the last step points to one: the goal.
    let last = scene.steps.len() - 1;
    for (at, step) in scene.steps.iter_mut().enumerate() {
        step.anchor = goal.filter(|_| at == last).map(|goal| Anchor {
            path: path(goal.module),
            line: Some(goal.line),
            declaration: Some(goal.name.clone()),
        });
    }
    Ok(scene)
}

struct Drawn {
    front: Vec<ClusterId>,
    labels: Vec<String>,
    sizes: Vec<Size>,
    places: Vec<[i32; 2]>,
    /// The layer of each box, from the foundations on. Boxes without a line come last.
    rows: Vec<usize>,
    /// The box a line leads to, its bends, and its width.
    routes: Vec<(usize, Vec<[i32; 2]>, i32)>,
    size: [i32; 2],
    text: i32,
    /// Lines and boxes that are left out.
    hidden_links: usize,
    hidden_boxes: usize,
}

/// The largest text and the most boxes that fit.
fn draw(clusters: &Clusters, root: ClusterId, imports: &[(usize, usize)]) -> Drawn {
    let mut budget = MOST_BOXES;
    loop {
        let (front, hidden_boxes) = front(clusters, root, budget);
        let links = clusters.links(&front, imports.iter().copied());
        let kept = strongest(&front, &links);
        for size in TEXTS {
            let drawn = arrange(clusters, root, &front, &kept, size);
            let fits = drawn.size[0] <= ROOM[0] && drawn.size[1] <= ROOM[1];
            if fits || (size == TEXTS[TEXTS.len() - 1] && budget <= FEWEST_BOXES) {
                return Drawn {
                    hidden_links: links.len() - kept.len(),
                    hidden_boxes,
                    ..drawn
                };
            }
        }
        budget -= 2;
    }
}

/// What to show inside `root`, and how many boxes had no room.
fn front(clusters: &Clusters, root: ClusterId, budget: usize) -> (Vec<ClusterId>, usize) {
    let mut children = clusters.get(root).children.clone();
    if children.len() < ENOUGH_BOXES {
        return (clusters.front(root, budget.min(ENOUGH_BOXES * 2)), 0);
    }
    children.sort_by_key(|child| std::cmp::Reverse(clusters.get(*child).count));
    let hidden = children.len().saturating_sub(budget);
    children.truncate(budget);
    children.sort();
    (children, hidden)
}

/// For each box the few links with the most imports. Folders often import each other; the
/// direction with more imports stands.
fn strongest(front: &[ClusterId], links: &[Link]) -> Vec<(usize, usize, usize)> {
    let at: BTreeMap<ClusterId, usize> = front
        .iter()
        .enumerate()
        .map(|(at, cluster)| (*cluster, at))
        .collect();
    let counts: BTreeMap<(usize, usize), usize> = links
        .iter()
        .map(|link| ((at[&link.from], at[&link.to]), link.count))
        .collect();
    let mut into: Vec<Vec<(usize, usize)>> = vec![Vec::new(); front.len()];
    for ((from, to), count) in &counts {
        let back = counts.get(&(*to, *from)).copied().unwrap_or(0);
        if (*count, *to) > (back, *from) {
            into[*to].push((*count, *from));
        }
    }
    let mut kept = Vec::new();
    for (to, mut links) in into.into_iter().enumerate() {
        links.sort_by(|a, b| b.cmp(a));
        links.truncate(LINES_EACH);
        kept.extend(links.into_iter().map(|(count, from)| (from, to, count)));
    }
    kept
}

fn arrange(
    clusters: &Clusters,
    root: ClusterId,
    front: &[ClusterId],
    links: &[(usize, usize, usize)],
    text: i32,
) -> Drawn {
    let labels = labels(clusters, root, front, text);
    let height = text * 2;
    let sizes: Vec<Size> = labels
        .iter()
        .map(|label| Size {
            w: text_width(label, text) + text * 3 / 2,
            h: height,
        })
        .collect();
    let mut linked = vec![false; front.len()];
    for (from, to, _) in links {
        linked[*from] = true;
        linked[*to] = true;
    }
    let inside: Vec<usize> = (0..front.len()).filter(|at| linked[*at]).collect();
    let alone: Vec<usize> = (0..front.len()).filter(|at| !linked[*at]).collect();
    let position = |wanted: usize| inside.iter().position(|at| *at == wanted).unwrap_or(0);
    let chosen: Vec<Size> = inside.iter().map(|at| sizes[*at]).collect();
    let edges: Vec<(usize, usize)> = links
        .iter()
        .map(|(from, to, _)| (position(*from), position(*to)))
        .collect();
    let (packed, packed_size) = pack(&alone, &sizes, text);
    let gap = if alone.is_empty() || inside.is_empty() {
        0
    } else {
        text * 2
    };
    let room = ROOM[1] - packed_size[1] - gap;
    let graph = spread(&chosen, &edges, text, room);
    let depth = graph.layers.iter().max().map_or(0, |layer| layer + 1);

    let width = graph.size[0].max(packed_size[0]);
    let mut places = vec![[0, 0]; front.len()];
    let mut rows = vec![depth; front.len()];
    let shift = (width - graph.size[0]) / 2;
    for (at, item) in inside.iter().enumerate() {
        let [x, y] = graph.places[at];
        places[*item] = [x + shift, y];
        rows[*item] = graph.layers[at];
    }
    for (item, [x, y]) in packed {
        places[item] = [x + (width - packed_size[0]) / 2, graph.size[1] + gap + y];
    }
    let routes = links
        .iter()
        .zip(&graph.routes)
        .map(|((_, to, strength), route)| {
            let route = route.iter().map(|[x, y]| [x + shift, *y]).collect();
            // Each doubling of the imports makes the line a little wider.
            let width = 1_500 + count(strength.ilog2() as usize) * 500;
            (*to, route, width)
        })
        .collect();
    Drawn {
        front: front.to_vec(),
        labels,
        sizes,
        places,
        rows,
        routes,
        size: [width, graph.size[1] + gap + packed_size[1]],
        text,
        hidden_links: 0,
        hidden_boxes: 0,
    }
}

/// Uses the height that is there.
fn spread(sizes: &[Size], edges: &[(usize, usize)], text: i32, height: i32) -> Layout {
    let spacing = |below| Spacing {
        beside: text,
        below,
    };
    let close = text * 3 / 2;
    let layout = layered(sizes, edges, spacing(close));
    let rows = count(layout.layers.iter().max().map_or(0, |layer| layer + 1));
    if rows < 2 || layout.size[1] >= height {
        return layout;
    }
    let free = (height - rows * text * 2) / (rows - 1);
    layered(sizes, edges, spacing(free.clamp(close, 110_000)))
}

/// Rows of boxes that nothing connects.
fn pack(alone: &[usize], sizes: &[Size], text: i32) -> (Vec<(usize, [i32; 2])>, [i32; 2]) {
    let mut placed = Vec::new();
    let (mut x, mut y, mut widest) = (0, 0, 0);
    for item in alone {
        let size = sizes[*item];
        if x > 0 && x + size.w > ROOM[0] {
            x = 0;
            y += size.h + text;
        }
        placed.push((*item, [x, y]));
        widest = widest.max(x + size.w);
        x += size.w + text;
    }
    let height = if alone.is_empty() { 0 } else { y + text * 2 };
    (placed, [widest, height])
}

/// The name below `root`, and how many modules a folder holds.
fn labels(clusters: &Clusters, root: ClusterId, front: &[ClusterId], text: i32) -> Vec<String> {
    let last = |name: &str| name.rsplit('.').next().unwrap_or(name).to_owned();
    front
        .iter()
        .map(|cluster| {
            let about = clusters.get(*cluster);
            let short = last(&about.name);
            let same = |other: &&ClusterId| last(&clusters.get(**other).name) == short;
            let parent = about.parent.filter(|parent| {
                *parent != root && *parent != ClusterId(0) && front.iter().filter(same).count() > 1
            });
            let name = match parent {
                Some(parent) => format!("{}.{short}", last(&clusters.get(parent).name)),
                None => short,
            };
            if about.leaf.is_some() {
                return shorten(&name, text, WIDEST_LABEL);
            }
            let number = format!("  {}", grouped(about.count));
            let room = WIDEST_LABEL - text_width(&number, text);
            format!("{}{number}", shorten(&name, text, room))
        })
        .collect()
}

fn a_box(clusters: &Clusters, drawn: &Drawn, at: usize, role: Role, corner: [i32; 2]) -> Node {
    let (place, size) = (drawn.places[at], drawn.sizes[at]);
    let graph = Graph {
        vertices: vec![Vertex {
            id: "box".into(),
            label: drawn.labels[at].clone(),
            role: Some(role),
            x: 0,
            y: 0,
            w: size.w,
            h: size.h,
        }],
        edges: Vec::new(),
    };
    let about = clusters.get(drawn.front[at]);
    Node {
        x: Some(corner[0] + place[0]),
        y: Some(corner[1] + place[1]),
        size: Some(drawn.text),
        alt: Some(format!("{}, {}", about.name, modules(about.count))),
        ..graph.into_node(format!("box-{at}"))
    }
}

fn words(
    title: &str,
    library: &Library,
    about: &Cluster,
    drawn: &Drawn,
    members: &[usize],
    order: usize,
    goal: Option<&&Declaration>,
) -> (String, String) {
    const TOLD: usize = 4;
    let names: Vec<&str> = members
        .iter()
        .take(TOLD)
        .map(|at| drawn.labels[*at].split("  ").next().unwrap_or_default())
        .collect();
    let more = match members.len() - names.len() {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    let named = format!("{}{more}.", names.join(", "));
    if order == 0 {
        let name = if about.name.is_empty() {
            title
        } else {
            &about.name
        };
        let whole = if about.name.is_empty() {
            let statistics = library.statistics();
            format!(
                "{} with {} declarations.",
                modules(about.count),
                grouped(statistics.declarations)
            )
        } else {
            format!("{}.", modules(about.count))
        };
        let mut say = format!(
            "{whole} A line leads from what is imported to what imports it. It starts with {named}"
        );
        match (drawn.hidden_links, drawn.hidden_boxes) {
            (0, 0) => {}
            (links, 0) => say.push_str(&format!(" {links} weaker links are not shown.")),
            (_, boxes) => say.push_str(&format!(" {boxes} smaller parts are not shown.")),
        }
        return (format!("The map of {name}"), say);
    }
    match goal {
        Some(goal) => (
            "Where it leads".into(),
            format!(
                "{named} The repository states {} in {}.",
                goal.name,
                library.module_name(goal.module)
            ),
        ),
        None => ("What builds on it".into(), named),
    }
}

fn is_inside(clusters: &Clusters, root: ClusterId, cluster: ClusterId) -> bool {
    let mut inside = Some(cluster);
    while let Some(at) = inside {
        if at == root {
            return true;
        }
        inside = clusters.get(at).parent;
    }
    false
}

fn modules(number: usize) -> String {
    match number {
        1 => "1 module".into(),
        number => format!("{} modules", grouped(number)),
    }
}

/// `1,234,567`.
fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_numbers_are_grouped() {
        let all = [0, 999, 1000, 1_014_724].map(grouped);
        assert_eq!(all, ["0", "999", "1,000", "1,014,724"]);
    }
}
