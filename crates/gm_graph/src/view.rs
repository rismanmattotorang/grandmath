// Copyright 2026 Dirac R&D Team (https://dirac.id)
// SPDX-License-Identifier: Apache-2.0
// From Nafs-Aql, `Base::graph_view` in `rust/crates/nafs-kb/src/index.rs` and `drawGraph` in
// `rust/crates/nafs-web/assets/app.js`, commit 30b3d65974439eda49e88f3911f84728dac3c8a5.
// grandmath: declarations or modules instead of terms; chosen by importance; chains; labels for any zoom.
//! A part of a library as a picture of circles and links that a person can read: what the
//! whole rests on, what belongs to one declaration, or how one rests on another.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use gm_index::{Library, ModuleId};
use serde::Serialize;

use crate::louvain::louvain;
use crate::place::{Body, Spring, place};
use crate::web::Web;
use crate::{Edge, Graph};

/// What a picture is about. The numbers are nodes of the graph, or modules of the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    /// What most of the library rests on.
    Whole,
    /// One, and what is related to it most.
    One(u32),
    /// The shortest way from the first to the second that it rests on.
    Between(u32, u32),
}

/// A circle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Thing {
    /// The node of the graph, or the module.
    pub node: u32,
    pub name: String,
    /// Its command in Lean, such as `theorem`, or `module`.
    pub kind: &'static str,
    /// Which of [`View::groups`].
    pub group: usize,
    /// How many in the whole library name it, and how many it names.
    pub named_by: usize,
    pub names: usize,
    /// The middle and the radius, in thousandths.
    pub at: [i32; 2],
    pub radius: i32,
}

/// An arrow: the first names the second. Both are places in [`View::things`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Tie {
    pub from: usize,
    pub to: usize,
    /// In its statement, and not only in its proof or value.
    pub in_statement: bool,
}

/// Things that name each other more than they name others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Group {
    /// The most important of them.
    pub name: String,
    pub size: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct View {
    /// The most important first. In a view of one, that one is first; a chain keeps its order.
    pub things: Vec<Thing>,
    pub links: Vec<Tie>,
    /// The largest first.
    pub groups: Vec<Group>,
    /// How many things there are in all.
    pub of: usize,
    /// Links between the things of the picture that it leaves out, because they would hide it.
    pub hidden_links: usize,
    pub size: [i32; 2],
}

/// Links that each thing may begin.
const LINKS_EACH: usize = 3;
/// No group takes more than this part of the picture of a whole library.
const MOST_OF_ONE: usize = 5;
/// The smallest circle, and what the most used is larger.
const RADIUS: [f32; 2] = [6_000.0, 15_000.0];
/// Room for each thing. What is drawn for more things is larger.
const ROOM: [i32; 2] = [1_600_000, 1_000_000];
const FITS: f64 = 80.0;

/// What a view needs to know about a graph, whatever its nodes are.
struct Source<'a> {
    web: &'a Web,
    importance: &'a [f32],
    describe: &'a dyn Fn(u32) -> (String, &'static str),
    in_statement: &'a dyn Fn(u32, u32) -> bool,
}

impl Graph {
    /// A picture of the library. `seen` are places that a reader has before the eyes already.
    pub fn view(&self, about: About, most: usize, seen: &HashMap<u32, [i32; 2]>) -> View {
        let describe = |at: u32| {
            self.node(at).map_or_else(
                || (String::new(), ""),
                |node| (node.declaration.name.clone(), node.declaration.kind.word()),
            )
        };
        let edges = self.edges();
        let in_statement = |from: u32, to: u32| {
            // They are in the order of `from`.
            let first = edges.partition_point(|(other, ..)| *other < from);
            edges[first..]
                .iter()
                .take_while(|(other, ..)| *other == from)
                .any(|(_, other, edge)| *other == to && *edge == Edge::States)
        };
        let source = Source {
            web: self.web(),
            importance: self.importance(),
            describe: &describe,
            in_statement: &in_statement,
        };
        draw(&source, about, most, seen)
    }
}

/// The modules of a library as a graph: who imports whom. It needs no file, so it is ready at
/// once for a library of any size.
#[derive(Debug)]
pub struct Modules {
    library: Arc<Library>,
    web: Web,
    importance: Vec<f32>,
}

impl Modules {
    pub fn of(library: Arc<Library>) -> Self {
        let imports = library.modules().flat_map(|(module, _)| {
            let imports = library.imports(module);
            imports.map(move |import| (module.0, import.0))
        });
        let web = Web::new(library.modules().len(), imports);
        let importance = web.importance();
        Self {
            library,
            web,
            importance,
        }
    }

    pub(crate) fn library(&self) -> &Library {
        &self.library
    }

    pub fn web(&self) -> &Web {
        &self.web
    }

    pub fn view(&self, about: About, most: usize, seen: &HashMap<u32, [i32; 2]>) -> View {
        let describe = |at: u32| {
            let name = self.library.module_name(ModuleId(at));
            (name.to_owned(), "module")
        };
        let source = Source {
            web: &self.web,
            importance: &self.importance,
            describe: &describe,
            in_statement: &|_, _| true,
        };
        draw(&source, about, most, seen)
    }
}

fn draw(source: &Source, about: About, most: usize, seen: &HashMap<u32, [i32; 2]>) -> View {
    let web = source.web;
    let chosen = match about {
        About::Whole => foundations(source, most),
        About::One(center) if (center as usize) < web.len() => {
            let related = web.related(center, most.saturating_sub(1));
            let related = related.into_iter().map(|(at, _)| at);
            joined(web, std::iter::once(center).chain(related).collect())
        }
        About::One(_) => Vec::new(),
        About::Between(from, to) => web.chain(from, to).unwrap_or_default(),
    };
    let place_of: HashMap<u32, usize> = chosen.iter().copied().zip(0..).collect();
    let mut links = Vec::new();
    let mut hidden_links = 0;
    for (from, node) in chosen.iter().enumerate() {
        let mut to: Vec<u32> = web.names(*node).to_vec();
        to.retain(|to| place_of.contains_key(to));
        to.sort_by_key(|to| (web.named_by(*to).len(), *to));
        // Everybody names `Nat`; the rarest say most. Of the one in the middle all are shown.
        let all = to.len();
        let mut kept = 0;
        to.retain(|to| {
            kept += 1;
            kept <= LINKS_EACH || about == About::One(*node) || about == About::One(*to)
        });
        hidden_links += all - to.len();
        links.extend(to.into_iter().map(|to| Tie {
            from,
            to: place_of[&to],
            in_statement: (source.in_statement)(*node, to),
        }));
    }
    let weighted: Vec<(usize, usize, f64)> =
        links.iter().map(|link| (link.from, link.to, 1.0)).collect();
    let groups = louvain(chosen.len(), &weighted);
    let largest = chosen.iter().map(|node| web.named_by(*node).len()).max();
    let largest = real(largest.unwrap_or(0).max(1));
    let mut things: Vec<Thing> = chosen
        .iter()
        .zip(&groups)
        .map(|(node, group)| {
            let (name, kind) = (source.describe)(*node);
            let named_by = web.named_by(*node).len();
            Thing {
                node: *node,
                name,
                kind,
                group: *group,
                named_by,
                names: web.names(*node).len(),
                at: [0, 0],
                radius: radius(real(named_by) / largest),
            }
        })
        .collect();
    let size = room(things.len());
    let bodies: Vec<Body> = things
        .iter()
        .map(|thing| Body {
            radius: thing.radius,
            group: u32::try_from(thing.group).unwrap_or(u32::MAX),
            start: seen.get(&thing.node).copied(),
        })
        .collect();
    let springs: Vec<Spring> = links
        .iter()
        .map(|link| Spring {
            from: link.from,
            to: link.to,
            weight: if link.in_statement { 2.0 } else { 1.0 },
        })
        .collect();
    for (thing, at) in things.iter_mut().zip(place(&bodies, &springs, size)) {
        thing.at = at;
    }
    let mut named: BTreeMap<usize, Group> = BTreeMap::new();
    let mut weights: BTreeMap<usize, f32> = BTreeMap::new();
    for thing in &things {
        let weight = source.importance.get(thing.node as usize);
        let weight = weight.copied().unwrap_or(0.0);
        let group = named.entry(thing.group).or_insert_with(|| Group {
            name: String::new(),
            size: 0,
        });
        group.size += 1;
        let heaviest = weights.entry(thing.group).or_insert(-1.0);
        if weight > *heaviest {
            *heaviest = weight;
            group.name.clone_from(&thing.name);
        }
    }
    View {
        things,
        links,
        // Numbered from zero without a gap.
        groups: named.into_values().collect(),
        of: web.len(),
        hidden_links,
        size,
    }
}

/// What most rests on, without letting one part of the library fill the picture, and only
/// what has a link to another of them.
fn foundations(source: &Source, most: usize) -> Vec<u32> {
    let mut all: Vec<u32> = (0_u32..).take(source.web.len()).collect();
    let weight = |at: &u32| source.importance.get(*at as usize).copied().unwrap_or(0.0);
    all.sort_by(|a, b| weight(b).total_cmp(&weight(a)).then(a.cmp(b)));
    let mut of_space: HashMap<String, usize> = HashMap::new();
    let limit = (most / MOST_OF_ONE).max(8);
    let mut chosen = Vec::new();
    // Names far down the list say little, and a library may have millions.
    for at in all.into_iter().take(most.saturating_mul(50)) {
        if chosen.len() >= most {
            break;
        }
        let (name, _) = (source.describe)(at);
        let space = space(&name).to_owned();
        let taken = of_space.entry(space).or_default();
        if *taken < limit {
            *taken += 1;
            chosen.push(at);
        }
    }
    let inside: HashSet<u32> = chosen.iter().copied().collect();
    // Two that only name each other say nothing about the library.
    let mut known: HashSet<u32> = HashSet::new();
    let mut large: HashSet<u32> = HashSet::new();
    for at in &chosen {
        if !known.contains(at) {
            let part = reached(source.web, *at, &inside);
            known.extend(&part);
            if part.len() > 2 {
                large.extend(part);
            }
        }
    }
    // In a library without links the names are still better than nothing.
    if !large.is_empty() {
        chosen.retain(|at| large.contains(at));
    }
    chosen
}

/// The part of a name that says where it belongs.
fn space(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(space, _)| space)
}

/// Only what hangs together with the first. A walk also finds things whose link to it
/// goes through something that had no room.
fn joined(web: &Web, mut chosen: Vec<u32>) -> Vec<u32> {
    if let Some(first) = chosen.first() {
        let inside = chosen.iter().copied().collect();
        let reached = reached(web, *first, &inside);
        chosen.retain(|at| reached.contains(at));
    }
    chosen
}

/// Everything inside that links lead to, in either direction.
fn reached(web: &Web, from: u32, inside: &HashSet<u32>) -> HashSet<u32> {
    let mut reached = HashSet::from([from]);
    let mut open = vec![from];
    while let Some(at) = open.pop() {
        let beside = web.names(at).iter().chain(web.named_by(at));
        open.extend(beside.filter(|to| inside.contains(to) && reached.insert(**to)));
    }
    reached
}

/// A name in a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    /// Which of [`View::things`].
    pub thing: usize,
    /// Its left upper corner, seen from the middle of the circle.
    pub from_middle: [f32; 2],
}

/// For [`View::labels`] on a page that is as large as it has to be.
pub const ANYWHERE: [f32; 4] = [f32::MIN, f32::MIN, f32::MAX, f32::MAX];

/// A letter of a label is about this wide at a size of 1.
const LETTER: f32 = 0.56;
/// Longer names are cut in the middle.
const LONGEST: usize = 30;

impl View {
    /// The place of a node in the picture.
    pub fn find(&self, node: u32) -> Option<usize> {
        self.things.iter().position(|thing| thing.node == node)
    }

    /// Left, top, width and height of what is drawn, without the names.
    pub fn area(&self) -> [i32; 4] {
        let sides = |axis: usize| {
            let low = self
                .things
                .iter()
                .map(|thing| thing.at[axis] - thing.radius);
            let high = self
                .things
                .iter()
                .map(|thing| thing.at[axis] + thing.radius);
            (
                low.min().unwrap_or(0),
                high.max().unwrap_or(self.size[axis]),
            )
        };
        let ((left, right), (top, bottom)) = (sides(0), sides(1));
        [left, top, right - left, bottom - top]
    }

    /// The names that have room beside their circles, when letters are `size` high and
    /// everything else is `scale` times its size. The first things are asked first. Only those
    /// that `may` have a name count at all, and those in `must` get theirs in any case. Names
    /// stay `within` left, top, right and bottom.
    pub fn labels(
        &self,
        size: f32,
        scale: f32,
        within: [f32; 4],
        must: &[usize],
        may: impl Fn(usize) -> bool,
    ) -> Vec<Label> {
        let circle = |thing: &Thing| {
            let [x, y] = thing.at.map(|value| units(value) * scale);
            (x, y, units(thing.radius) * scale)
        };
        // Looking at all others for each name would be slow when zoomed out.
        let cell = (size * 8.0).max(1.0);
        let mut taken: HashMap<(i32, i32), Vec<[f32; 4]>> = HashMap::new();
        let cells = move |area: [f32; 4]| {
            let [left, top, right, bottom] = area.map(|value| floor(value / cell));
            (left..=right).flat_map(move |x| (top..=bottom).map(move |y| (x, y)))
        };
        let mut asked: Vec<usize> = Vec::new();
        for at in must
            .iter()
            .copied()
            .chain((0..self.things.len()).filter(|at| may(*at)))
        {
            if at < self.things.len() && !(must.contains(&at) && asked.contains(&at)) {
                asked.push(at);
            }
        }
        for at in &asked {
            let (x, y, r) = circle(&self.things[*at]);
            let area = [x - r, y - r, x + r, y + r];
            for place in cells(area) {
                taken.entry(place).or_default().push(area);
            }
        }
        let mut shown = Vec::new();
        for at in asked {
            let thing = &self.things[at];
            let (x, y, r) = circle(thing);
            let letters = thing.name.chars().count().min(LONGEST);
            let (width, gap) = (real(letters) * size * LETTER, size * 0.35);
            // On the right if it can be, as people read, and else left, below or above.
            let sides = [
                [x + r + gap, y - size * 0.6],
                [x - r - gap - width, y - size * 0.6],
                [x - width / 2.0, y + r + size * 0.1],
                [x - width / 2.0, y - r - size * 1.3],
            ];
            let area = |[left, top]: [f32; 2]| [left, top, left + width, top + size * 1.2];
            let free = |side: &[f32; 2]| {
                let area = area(*side);
                let seen = area[0] >= within[0]
                    && area[1] >= within[1]
                    && area[2] <= within[2]
                    && area[3] <= within[3];
                seen && !cells(area).any(|place| {
                    let inside = taken.get(&place).into_iter().flatten();
                    inside.into_iter().any(|other| {
                        area[0] < other[2]
                            && other[0] < area[2]
                            && area[1] < other[3]
                            && other[1] < area[3]
                    })
                })
            };
            let place = sides.iter().copied().find(free);
            if let Some(corner) = place.or(must.contains(&at).then_some(sides[0])) {
                for cell in cells(area(corner)) {
                    taken.entry(cell).or_default().push(area(corner));
                }
                shown.push(Label {
                    thing: at,
                    from_middle: [corner[0] - x, corner[1] - y],
                });
            }
        }
        shown
    }
}

impl Thing {
    /// The name, cut in the middle if it is long: both ends say what it is.
    pub fn short(&self) -> String {
        let count = self.name.chars().count();
        if count <= LONGEST {
            return self.name.clone();
        }
        let first: String = self.name.chars().take(LONGEST / 3).collect();
        let last = self.name.chars().skip(count - (LONGEST - LONGEST / 3 - 1));
        format!("{first}…{}", last.collect::<String>())
    }
}

/// A picture keeps its shape and has as much room for each thing, however many there are.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "a picture has thousands of things"
)]
fn room(count: usize) -> [i32; 2] {
    let larger = (count as f64 / FITS).max(0.25).sqrt().min(40.0);
    ROOM.map(|side| (f64::from(side) * larger) as i32)
}

#[expect(clippy::cast_possible_truncation, reason = "a share between 0 and 1")]
fn radius(share: f32) -> i32 {
    (RADIUS[0] + RADIUS[1] * share.sqrt()) as i32
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the size of a library is enough"
)]
fn real(count: usize) -> f32 {
    count as f32
}

#[expect(clippy::cast_precision_loss, reason = "a place on a screen")]
fn units(thousandths: i32) -> f32 {
    thousandths as f32 / 1000.0
}

#[expect(clippy::cast_possible_truncation, reason = "a cell of a screen")]
fn floor(value: f32) -> i32 {
    value.floor() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::graph_of;

    const TEXT: &str = "\
def Num.twice (n : Nat) : Nat := n + n
theorem Num.twice_eq (n : Nat) : Num.twice n = 2 * n := by omega
theorem Num.twice_twice (n : Nat) : Num.twice (Num.twice n) = 4 * n := by rw [Num.twice_eq]
theorem Num.last (n : Nat) : 1 = 1 := Num.twice_twice n
def Sets.pair (n : Nat) : Nat := n
theorem Sets.pair_eq (n : Nat) : Sets.pair n = n := rfl
def Lone.one : Nat := 1
";

    fn names(view: &View) -> Vec<&str> {
        view.things
            .iter()
            .map(|thing| thing.name.as_str())
            .collect()
    }

    fn view(about: impl Fn(&Graph) -> About, most: usize) -> View {
        let thread = std::thread::current();
        let graph = graph_of(thread.name().unwrap_or("view"), TEXT).unwrap();
        graph.view(about(&graph), most, &HashMap::new())
    }

    #[test]
    fn a_whole_library_begins_with_what_most_rests_on() {
        let view = view(|_| About::Whole, 50);
        assert_eq!(view.of, 7);
        assert_eq!(names(&view)[0], "Num.twice");
        assert_eq!(
            view.things.len(),
            4,
            "the others hang together with no more than one"
        );
        assert_eq!(view.groups[0].name, "Num.twice");
        let sizes: usize = view.groups.iter().map(|group| group.size).sum();
        assert_eq!(sizes, 4);
        assert!(view.things[0].radius > view.things[3].radius);
    }

    #[test]
    fn one_declaration_is_shown_with_what_belongs_to_it_alone() {
        let view = view(|graph| About::One(graph.at("Num.twice_eq").unwrap()), 50);
        assert_eq!(names(&view)[0], "Num.twice_eq");
        assert_eq!(view.things.len(), 4, "{:?}", names(&view));
        let at = |name: &str| {
            names(&view)
                .iter()
                .position(|other| *other == name)
                .unwrap()
        };
        let link = |from: &str, to: &str| {
            let (from, to) = (at(from), at(to));
            view.links
                .iter()
                .find(|link| link.from == from && link.to == to)
        };
        assert!(link("Num.twice_eq", "Num.twice").unwrap().in_statement);
        assert!(
            !link("Num.twice_twice", "Num.twice_eq")
                .unwrap()
                .in_statement
        );
        assert!(link("Num.twice", "Num.twice_eq").is_none());
    }

    #[test]
    fn a_chain_says_how_one_rests_on_another() {
        let between = |from: &'static str, to: &'static str| {
            view(
                |graph| About::Between(graph.at(from).unwrap(), graph.at(to).unwrap()),
                50,
            )
        };
        let chain = between("Num.last", "Num.twice");
        assert_eq!(names(&chain), ["Num.last", "Num.twice_twice", "Num.twice"]);
        assert!(between("Num.last", "Sets.pair").things.is_empty());
    }

    #[test]
    fn names_never_run_into_each_other_and_more_fit_when_closer() {
        let view = view(|_| About::Whole, 50);
        let all = view.things.len();
        let labels =
            |scale: f32, must: &[usize]| view.labels(12.0, scale, ANYWHERE, must, |_| true);
        assert_eq!(labels(4.0, &[]).len(), all);
        assert!(labels(0.05, &[]).len() < all);
        let twice = labels(0.05, &[3, 3]);
        assert_eq!(twice.iter().filter(|label| label.thing == 3).count(), 1);
        assert!(labels(1.0, &[99]).len() <= all);
        assert_eq!(view.labels(12.0, 4.0, ANYWHERE, &[], |at| at == 1).len(), 1);
        assert!(view.labels(12.0, 4.0, [0.0; 4], &[], |_| true).is_empty());
        for scale in [0.2, 0.5, 1.0] {
            let areas: Vec<[f32; 4]> = labels(scale, &[])
                .iter()
                .map(|label| {
                    let thing = &view.things[label.thing];
                    let corner =
                        |axis: usize| units(thing.at[axis]) * scale + label.from_middle[axis];
                    let width = real(thing.name.len()) * 12.0 * LETTER;
                    [corner(0), corner(1), corner(0) + width, corner(1) + 14.0]
                })
                .collect();
            for (at, a) in areas.iter().enumerate() {
                for b in &areas[at + 1..] {
                    let apart = a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1];
                    assert!(apart, "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn modules_are_a_graph_of_their_own() {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("A", ""),
            ("B", "import A\n"),
            ("C", "import A\nimport B\n"),
        ] {
            std::fs::write(folder.path().join(format!("{name}.lean")), text).unwrap();
        }
        let library = Library::scan(folder.path()).unwrap();
        let modules = Modules::of(Arc::new(library));
        let view = modules.view(About::Whole, 10, &HashMap::new());
        assert_eq!(names(&view)[0], "A");
        assert_eq!((view.links.len(), view.things[0].kind), (3, "module"));
    }

    #[test]
    fn long_names_keep_both_ends() {
        let thing = Thing {
            node: 0,
            name: "Std.DTreeMap.Internal.Impl.balance_eq_balance!".into(),
            kind: "theorem",
            group: 0,
            named_by: 0,
            names: 0,
            at: [0, 0],
            radius: 1,
        };
        assert_eq!(thing.short(), "Std.DTreeM…balance_eq_balance!".to_owned());
        assert_eq!(thing.short().chars().count(), LONGEST);
    }
}
