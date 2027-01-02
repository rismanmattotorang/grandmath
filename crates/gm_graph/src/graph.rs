//! The graph, and the search that walks on it.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::OnceLock;

use gm_index::{Declaration, IndexError, Kind, Library, ModuleId};
use rayon::prelude::*;

use crate::web::Web;
use crate::{louvain, ontology, rank, words};

/// How two nodes belong together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Edge {
    /// The statement of the first names the second.
    States,
    /// The proof or value of the first names the second, its statement does not.
    Uses,
}

impl Edge {
    /// How much of a visit goes along such an edge, and back. What the proof of a similar
    /// theorem uses is the best sign of what a proof needs.
    fn weights(self) -> (f32, f32) {
        match self {
            Self::States => (1.0, 0.5),
            Self::Uses => (2.0, 0.1),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub declaration: Declaration,
    /// The group of declarations that belong together most.
    pub group: u32,
}

/// A result, with its score among the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub node: u32,
    pub score: f32,
}

/// How often a word stands in each node.
#[derive(Debug, Default)]
struct Words {
    numbers: HashMap<String, u32>,
    /// For each word the nodes that have it, and how much.
    places: Vec<Vec<(u32, f32)>>,
    lengths: Vec<f32>,
    usual_length: f32,
}

#[derive(Debug)]
pub struct Graph {
    nodes: Vec<Node>,
    by_name: HashMap<String, u32>,
    words: Words,
    /// For each node its neighbours with the part of a visit that goes there.
    links: Vec<Vec<(u32, f32)>>,
    edges: Vec<(u32, u32, Edge)>,
    /// How well known each node is, between 1 and about 2: what many use is asked for more.
    known: Vec<f32>,
    /// The different words of each name.
    names: Vec<Vec<String>>,
    /// Who names whom, and how much rests on each, made when a picture needs it.
    web: OnceLock<(Web, Vec<f32>)>,
}

/// Importance of a word by where it stands.
const IN_NAME: f32 = 3.0;
const IN_DOCUMENTATION: f32 = 1.5;
const IN_STATEMENT: f32 = 1.0;
/// Of a word that only an idea of the question suggests.
const SUGGESTED: f32 = 1.0;
/// The usual constants of BM25.
const SATURATION: f32 = 1.2;
const LENGTH: f32 = 0.6;
/// What it adds that a whole name was asked for, and that many use it.
const WHOLE: f32 = 1.5;
const KNOWN: f32 = 0.1;
/// What it adds that everything in the question is named.
const COVER: f32 = 1.5;
/// Of a word of prose for which Lean has another.
const PROSE: f32 = 0.3;
/// How much of each step goes back to where the search began, and how often it steps.
const RETURN: f32 = 0.4;
const STEPS: usize = 6;
/// How many of the theorems that say something alike a walk begins at.
const SEEDS: usize = 8;
/// A definition that thousands use says nothing about any of them.
const HUB: usize = 400;

impl Graph {
    /// Only the names of a library, without opening a file: no statements and no links. For a
    /// library that is too large to read while somebody waits.
    pub fn of_names(library: &Library) -> Self {
        let all = declarations(library);
        let texts: Vec<HashMap<String, f32>> = all
            .par_iter()
            .map(|declaration| weigh(&declaration.name, "", ""))
            .collect();
        let by_name = places(&all);
        Self::from_parts(all, by_name, &texts, Vec::new())
    }

    /// Reads every declaration of a library.
    pub fn of(library: &Library) -> Result<Self, IndexError> {
        Self::read(library, declarations(library))
    }

    /// Reads the modules nearest to one, by who imports whom: at most so many. For a library
    /// that is too large to read while somebody waits.
    pub fn near(library: &Library, module: ModuleId, most: usize) -> Result<Self, IndexError> {
        let importers = library.importers();
        let mut seen = HashSet::from([module]);
        let mut open = VecDeque::from([module]);
        let mut near = Vec::new();
        while let Some(module) = open.pop_front() {
            near.push(module);
            if near.len() >= most {
                break;
            }
            let users = importers.get(module.0 as usize).into_iter().flatten();
            let beside = library.imports(module).chain(users.copied());
            open.extend(beside.filter(|module| seen.insert(*module)));
        }
        near.sort_unstable_by_key(|module| module.0);
        let all = near.into_iter();
        let all = all.flat_map(|module| library.declarations(module));
        Self::read(library, all.collect())
    }

    fn read(library: &Library, all: Vec<Declaration>) -> Result<Self, IndexError> {
        let used = library.uses(&all)?;
        let by_name = places(&all);
        let mut edges = Vec::new();
        for (from, uses) in (0_u32..).zip(&used) {
            let Some(uses) = uses else { continue };
            let ways = [
                (&uses.in_statement, Edge::States),
                (&uses.in_value, Edge::Uses),
            ];
            for (named, edge) in ways {
                edges.extend(named.iter().filter_map(|other| {
                    let to = *by_name.get(&other.name)?;
                    (to != from).then_some((from, to, edge))
                }));
            }
        }
        let texts: Vec<HashMap<String, f32>> = all
            .par_iter()
            .zip(&used)
            .map(|(declaration, uses)| {
                let excerpt = uses.as_ref().map(|uses| &uses.excerpt);
                let doc = excerpt.and_then(|excerpt| excerpt.doc.as_deref());
                let statement = excerpt.map_or("", |excerpt| excerpt.statement.as_str());
                weigh(&declaration.name, doc.unwrap_or_default(), statement)
            })
            .collect();
        Ok(Self::from_parts(all, by_name, &texts, edges))
    }

    fn from_parts(
        all: Vec<Declaration>,
        by_name: HashMap<String, u32>,
        texts: &[HashMap<String, f32>],
        edges: Vec<(u32, u32, Edge)>,
    ) -> Self {
        let words = Words::of(texts);
        let links = links(all.len(), &edges);
        let weighted: Vec<(usize, usize, f64)> = links
            .iter()
            .enumerate()
            .flat_map(|(from, to)| {
                to.iter()
                    .filter(move |(to, _)| from < *to as usize)
                    .map(move |(to, weight)| (from, *to as usize, f64::from(*weight)))
            })
            .collect();
        let groups = louvain::louvain(all.len(), &weighted);
        let mut users = vec![0.0_f32; all.len()];
        for (_, to, _) in &edges {
            users[*to as usize] += 1.0;
        }
        let known = users
            .iter()
            .map(|users| 1.0 + KNOWN * users.ln_1p())
            .collect();
        let names = all
            .iter()
            .map(|declaration| {
                let mut words = words::of_name(&declaration.name);
                words.sort_unstable();
                words.dedup();
                words
            })
            .collect();
        let nodes = all
            .into_iter()
            .zip(groups)
            .map(|(declaration, group)| Node {
                declaration,
                group: u32::try_from(group).unwrap_or(u32::MAX),
            })
            .collect();
        Self {
            nodes,
            by_name,
            words,
            links,
            edges,
            known,
            names,
            web: OnceLock::new(),
        }
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn node(&self, at: u32) -> Option<&Node> {
        self.nodes.get(at as usize)
    }

    pub fn at(&self, name: &str) -> Option<u32> {
        self.by_name.get(name).copied()
    }

    /// The different words of a name, cut to their stems.
    pub(crate) fn words_of(&self, at: u32) -> &[String] {
        self.names.get(at as usize).map_or(&[], Vec::as_slice)
    }

    /// Who names whom, for analysis.
    pub fn web(&self) -> &Web {
        &self.analysed().0
    }

    /// How much of the library rests on each node. See [`Web::importance`].
    pub fn importance(&self) -> &[f32] {
        &self.analysed().1
    }

    fn analysed(&self) -> &(Web, Vec<f32>) {
        self.web.get_or_init(|| {
            let edges = self.edges.iter().map(|(from, to, _)| (*from, *to));
            let web = Web::new(self.nodes.len(), edges);
            let importance = web.importance();
            (web, importance)
        })
    }

    /// From, to, and how they belong together, in the order of the first.
    pub fn edges(&self) -> &[(u32, u32, Edge)] {
        &self.edges
    }

    /// The best answers to a question in words or in Lean. Without `ideas` only the words of
    /// the question count.
    ///
    /// Links are not followed here: on questions they moved good answers down.
    pub fn search(&self, question: &str, ideas: bool, count: usize) -> Vec<Found> {
        found(self.by_words(question, ideas, (count * 5).max(50)), count)
    }

    /// Theorems that could help to prove a goal: those that say something alike, those that
    /// the proofs of such theorems use, and those about the declarations that the goal names.
    /// `except` is left out, with all its links; it is the theorem itself if it exists.
    pub fn for_goal(
        &self,
        goal: &str,
        names: &[&str],
        except: Option<u32>,
        links: bool,
        count: usize,
    ) -> Vec<Found> {
        let wide = (count * 4).max(50);
        let mut alike = self.by_words(goal, false, wide);
        alike.retain(|(node, _)| Some(*node) != except);
        let mut all = alike.clone();
        if links {
            let most = alike.first().map_or(1.0, |(_, score)| *score);
            let mut seeds = alike;
            seeds.truncate(SEEDS);
            seeds.extend(names.iter().filter_map(|name| Some((self.at(name)?, most))));
            let walked = self.walk(&seeds, wide, except);
            let words: Vec<u32> = all.iter().map(|(node, _)| *node).collect();
            let walked: Vec<u32> = walked.iter().map(|(node, _)| *node).collect();
            all = rank::fuse(&[(1.0, &words), (0.8, &walked)]);
        }
        all.retain(|(node, _)| self.is_theorem(*node));
        found(all, count)
    }

    /// Leaves out what only says the same for a number type of machines, such as
    /// `UInt8.add_comm` beside `Nat.add_comm`, unless the question names the type. There are a
    /// dozen of those, and a reader of ten results learns more from ten different ones.
    pub fn without_copies(&self, question: &str, found: Vec<Found>) -> Vec<Found> {
        const MACHINE: [&str; 14] = [
            "UInt8", "UInt16", "UInt32", "UInt64", "USize", "Int8", "Int16", "Int32", "Int64",
            "ISize", "Float", "Float32", "Char", "Dyadic",
        ];
        let parts = |found: &Found| -> Option<(&str, &str)> {
            self.node(found.node)?.declaration.name.split_once('.')
        };
        let asked = question.to_lowercase();
        let others: HashSet<&str> = found
            .iter()
            .filter_map(&parts)
            .filter(|(space, _)| !MACHINE.contains(space))
            .map(|(_, rest)| rest)
            .collect();
        let keep = |found: &Found| {
            parts(found).is_none_or(|(space, rest)| {
                !MACHINE.contains(&space)
                    || !others.contains(rest)
                    || asked.contains(&space.to_lowercase())
            })
        };
        found.iter().copied().filter(keep).collect()
    }

    fn is_theorem(&self, at: u32) -> bool {
        self.node(at)
            .is_some_and(|node| matches!(node.declaration.kind, Kind::Theorem | Kind::Lemma))
    }

    fn by_words(&self, question: &str, ideas: bool, count: usize) -> Vec<(u32, f32)> {
        let mut asked: HashMap<String, f32> = HashMap::new();
        // Each thing that the question speaks of, with the word that shows it best.
        let mut things: Vec<String> = Vec::new();
        for word in words::of_text(question) {
            asked.insert(word, 1.0);
        }
        if ideas {
            for (idea, spoken) in ontology::spoken_in(question) {
                // "Remainder" is `mod`, and hardly ever "remainder".
                for word in spoken {
                    if !idea.lean.contains(word)
                        && let Some(weight) = asked.get_mut(word)
                    {
                        *weight = PROSE;
                    }
                }
                let mut weight = SUGGESTED;
                for part in &idea.lean {
                    let now = asked.entry(part.clone()).or_insert(weight);
                    *now = now.max(weight);
                    // Later parts are weaker signs of it.
                    weight *= 0.5;
                }
                things.extend(idea.lean.first().cloned());
            }
            things.sort_unstable();
            things.dedup();
        }
        let mut scores = self.words.score(&asked);
        let all_things: f32 = things.iter().map(|_| 1.0).sum();
        for (node, score) in &mut scores {
            let at = *node as usize;
            let name = &self.names[at];
            let (mut all, mut hit) = (0.0_f32, 0.0_f32);
            for word in name {
                all += 1.0;
                hit += asked.get(word).copied().unwrap_or(0.0);
            }
            // `Nat.add_comm` says what was asked, and `Nat.add_comm_of_foo_bar` something else.
            *score *= self.known[at] * (1.0 + WHOLE * hit / all.max(1.0));
            if !things.is_empty() {
                let named: f32 = things
                    .iter()
                    .filter(|thing| name.contains(thing))
                    .map(|_| 1.0)
                    .sum();
                *score *= 1.0 + COVER * named / all_things;
            }
        }
        rank::best(scores, count)
    }

    /// Where someone ends up who starts at the seeds, follows links, and goes back to the
    /// start now and then (personalised PageRank).
    fn walk(&self, seeds: &[(u32, f32)], count: usize, except: Option<u32>) -> Vec<(u32, f32)> {
        let sum: f32 = seeds.iter().map(|(_, score)| score).sum();
        if sum <= 0.0 {
            return Vec::new();
        }
        let start: HashMap<u32, f32> = seeds.iter().map(|(at, score)| (*at, score / sum)).collect();
        let mut here = start.clone();
        for _ in 0..STEPS {
            let mut next: HashMap<u32, f32> = HashMap::with_capacity(here.len() * 2);
            for (node, visits) in &here {
                for (to, part) in self.links.get(*node as usize).into_iter().flatten() {
                    if Some(*to) == except {
                        continue;
                    }
                    *next.entry(*to).or_default() += visits * part * (1.0 - RETURN);
                }
            }
            for (node, part) in &start {
                *next.entry(*node).or_default() += RETURN * part;
            }
            // Traces too small to matter would spread over the whole library.
            next.retain(|_, visits| *visits > 1e-6);
            here = next;
        }
        rank::best(here, count)
    }
}

fn declarations(library: &Library) -> Vec<Declaration> {
    let modules: Vec<ModuleId> = library.modules().map(|(module, _)| module).collect();
    let all = modules.into_iter();
    all.flat_map(|module| library.declarations(module))
        .collect()
}

fn places(all: &[Declaration]) -> HashMap<String, u32> {
    let mut by_name = HashMap::with_capacity(all.len());
    for (at, declaration) in (0_u32..).zip(all) {
        by_name.entry(declaration.name.clone()).or_insert(at);
    }
    by_name
}

fn found(scored: Vec<(u32, f32)>, count: usize) -> Vec<Found> {
    let all = scored.into_iter().take(count);
    all.map(|(node, score)| Found { node, score }).collect()
}

fn weigh(name: &str, doc: &str, statement: &str) -> HashMap<String, f32> {
    let mut weights: HashMap<String, f32> = HashMap::new();
    let mut add = |words: Vec<String>, weight: f32| {
        for word in words {
            *weights.entry(word).or_default() += weight;
        }
    };
    add(words::of_name(name), IN_NAME);
    add(words::of_text(doc), IN_DOCUMENTATION);
    add(words::of_text(statement), IN_STATEMENT);
    weights
}

/// Both directions of every edge, so that the parts at each node add up to one.
fn links(count: usize, edges: &[(u32, u32, Edge)]) -> Vec<Vec<(u32, f32)>> {
    let mut users = vec![0_usize; count];
    for (_, to, _) in edges {
        users[*to as usize] += 1;
    }
    let mut links: Vec<Vec<(u32, f32)>> = vec![Vec::new(); count];
    for (from, to, edge) in edges {
        if users[*to as usize] > HUB {
            continue;
        }
        let (along, back) = edge.weights();
        links[*from as usize].push((*to, along));
        links[*to as usize].push((*from, back));
    }
    links.par_iter_mut().for_each(|links| {
        let sum: f32 = links.iter().map(|(_, weight)| weight).sum();
        for (_, weight) in links {
            *weight /= sum;
        }
    });
    links
}

impl Words {
    fn of(texts: &[HashMap<String, f32>]) -> Self {
        let mut all = Self::default();
        for (at, text) in (0_u32..).zip(texts) {
            let mut length = 0.0;
            for (word, weight) in text {
                let new = u32::try_from(all.numbers.len()).unwrap_or(u32::MAX);
                let number = *all.numbers.entry(word.clone()).or_insert(new) as usize;
                if number == all.places.len() {
                    all.places.push(Vec::new());
                }
                all.places[number].push((at, *weight));
                length += weight;
            }
            all.lengths.push(length);
        }
        let count: f32 = all.lengths.iter().map(|_| 1.0).sum();
        all.usual_length = all.lengths.iter().sum::<f32>() / count.max(1.0);
        all
    }

    /// BM25: a rare word counts more, a repeated one a little, a long text less.
    fn score(&self, asked: &HashMap<String, f32>) -> HashMap<u32, f32> {
        let mut scores = HashMap::new();
        #[expect(
            clippy::cast_precision_loss,
            reason = "the size of a library is enough"
        )]
        let all = self.lengths.len() as f32;
        for (word, weight) in asked {
            let Some(places) = self.numbers.get(word).map(|at| &self.places[*at as usize]) else {
                continue;
            };
            #[expect(
                clippy::cast_precision_loss,
                reason = "the size of a library is enough"
            )]
            let having = places.len() as f32;
            let rare = ((all - having + 0.5) / (having + 0.5) + 1.0).ln();
            for (node, often) in places {
                let length = self.lengths[*node as usize] / self.usual_length;
                let damped = often + SATURATION * (1.0 - LENGTH + LENGTH * length);
                *scores.entry(*node).or_default() +=
                    weight * rare * often * (SATURATION + 1.0) / damped;
            }
        }
        scores
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;

    use super::*;

    const TEXT: &str = "\
/-- The product of two numbers in the other order. -/
theorem Num.mul_comm (a b : Nat) : a * b = b * a := Num.swap a b
theorem Num.swap (a b : Nat) : a * b = b * a := sorry
theorem Num.step (a b c : Nat) : foo a b c := sorry
theorem Num.mul_assoc (a b c : Nat) : a * b * c = a * (b * c) := Num.step a b c
def Num.double (a : Nat) : Nat := a + a
theorem Num.double_comm (a b : Nat) : Num.double (a * b) = Num.double (b * a) := by rw [Num.mul_comm]
";

    fn graph() -> Result<Graph, Box<dyn std::error::Error>> {
        graph_of("num", TEXT)
    }

    /// The graph of one file. `name` keeps tests apart that run at the same time.
    pub(crate) fn graph_of(name: &str, text: &str) -> Result<Graph, Box<dyn std::error::Error>> {
        let thread = std::thread::current().id();
        let folder = std::env::temp_dir().join(format!("gm-graph-{name}-{thread:?}"));
        fs::create_dir_all(&folder)?;
        fs::write(folder.join("Num.lean"), text)?;
        let graph = Graph::of(&Library::scan(&folder)?)?;
        fs::remove_dir_all(folder)?;
        Ok(graph)
    }

    fn names(graph: &Graph, found: &[Found]) -> Vec<String> {
        let nodes = found.iter().filter_map(|found| graph.node(found.node));
        nodes.map(|node| node.declaration.name.clone()).collect()
    }

    #[test]
    fn edges_say_whether_the_statement_or_the_proof_names_it() {
        let graph = graph().unwrap();
        let at = |name| graph.at(name).unwrap();
        let edges = graph.edges();
        assert!(edges.contains(&(at("Num.double_comm"), at("Num.double"), Edge::States)));
        assert!(edges.contains(&(at("Num.double_comm"), at("Num.mul_comm"), Edge::Uses)));
    }

    #[test]
    fn a_question_in_words_finds_a_name_by_its_idea() {
        let graph = graph().unwrap();
        let found = graph.search("regrouping a product", true, 3);
        assert_eq!(names(&graph, &found)[0], "Num.mul_assoc");
        assert!(graph.search("regrouping", false, 3).is_empty());
    }

    #[test]
    fn the_modules_near_one_are_read_and_no_others() {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("A", "theorem a : x := y\n"),
            ("B", "import A\ntheorem bb : x := a_z\n"),
            ("C", "import B\ntheorem cc : x := bb\n"),
            ("D", "import C\ntheorem dd : x := cc\n"),
        ] {
            fs::write(folder.path().join(format!("{name}.lean")), text).unwrap();
        }
        let library = Library::scan(folder.path()).unwrap();
        let graph = Graph::near(&library, library.module("C").unwrap(), 3).unwrap();
        let at = |name| graph.at(name);
        assert!(at("a").is_none() && at("bb").is_some() && at("dd").is_some());
        assert_eq!(
            graph
                .web()
                .chain(at("dd").unwrap(), at("bb").unwrap())
                .unwrap()
                .len(),
            3
        );
    }

    #[test]
    fn copies_for_machine_types_are_left_out() {
        let folder = std::env::temp_dir().join("gm-graph-copies");
        fs::create_dir_all(&folder).unwrap();
        let text = "theorem Int8.add_comm : a := b\ntheorem Nat.add_comm : a := b\ntheorem use : c := Nat.add_comm\n";
        fs::write(folder.join("A.lean"), text).unwrap();
        let graph = Graph::of(&Library::scan(&folder).unwrap()).unwrap();
        fs::remove_dir_all(folder).unwrap();
        let all = ["Int8.add_comm", "Nat.add_comm"];
        let found = || {
            all.iter().map(|name| Found {
                node: graph.at(name).unwrap(),
                score: 1.0,
            })
        };
        let kept =
            |question: &str| names(&graph, &graph.without_copies(question, found().collect()));
        assert_eq!(kept("adding in the other order"), ["Nat.add_comm"]);
        assert_eq!(kept("adding int8 in the other order"), all);
    }

    #[test]
    fn links_lead_to_what_proofs_of_similar_theorems_use() {
        let graph = graph().unwrap();
        let goal = "a * b * c = a * (b * c) assoc";
        let without = graph.for_goal(goal, &[], None, false, 10);
        let with = graph.for_goal(goal, &[], None, true, 10);
        let step = "Num.step".to_owned();
        assert!(!names(&graph, &without).contains(&step));
        assert!(names(&graph, &with).contains(&step));
        // A definition is no help in a proof, and neither is the theorem itself.
        assert!(!names(&graph, &with).contains(&"Num.double".to_owned()));
        let itself = graph.at("Num.mul_assoc");
        let found = graph.for_goal(goal, &[], itself, true, 10);
        assert!(!names(&graph, &found).contains(&"Num.mul_assoc".to_owned()));
    }
}
