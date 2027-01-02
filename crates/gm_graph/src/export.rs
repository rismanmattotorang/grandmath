// Copyright 2026 Dirac R&D Team (https://dirac.id)
// SPDX-License-Identifier: Apache-2.0
// From Nafs-Aql, `rust/crates/nafs-kb/src/graph_export.rs` and `ontology.rs`, commit 30b3d65974439eda49e88f3911f84728dac3c8a5.
// grandmath: the schema is that of a Lean library and fixed; writes to a stream, because a library has
// hundreds of thousands of links; no Mermaid, no quotes and no evidence, which a Lean graph does not have.
//! The graph for other programs, with the schema it follows: JSON, Turtle, JSON-LD, GraphML,
//! and the two CSV files that Neo4j imports.

use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

use gm_index::Library;
use serde::Serialize;
use serde_json::json;

use crate::{Edge, Graph, ontology};

/// What a node can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Type {
    Declaration,
    Module,
    Idea,
}

impl Type {
    const ALL: [(Self, &'static str, &'static str); 3] = [
        (
            Self::Declaration,
            "declaration",
            "A theorem, definition or other declaration, as its source text has it",
        ),
        (Self::Module, "module", "A file of the library"),
        (
            Self::Idea,
            "idea",
            "Something mathematicians speak of, which names of declarations stand for",
        ),
    ];

    fn name(self) -> &'static str {
        Self::ALL[self as usize].1
    }
}

/// How two nodes can belong together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    States,
    Uses,
    InModule,
    Imports,
    About,
}

/// What a relation means, and what it may join.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Rule {
    pub relation: Relation,
    pub name: &'static str,
    pub definition: &'static str,
    pub source: Type,
    pub target: Type,
    /// A source has at most one target.
    pub one: bool,
}

/// The schema of every exported graph.
pub const RULES: [Rule; 5] = [
    Rule {
        relation: Relation::States,
        name: "states",
        definition: "The statement of the first names the second, from source text",
        source: Type::Declaration,
        target: Type::Declaration,
        one: false,
    },
    Rule {
        relation: Relation::Uses,
        name: "uses",
        definition: "The proof or value of the first names the second, from source text",
        source: Type::Declaration,
        target: Type::Declaration,
        one: false,
    },
    Rule {
        relation: Relation::InModule,
        name: "in_module",
        definition: "The first is written in the second",
        source: Type::Declaration,
        target: Type::Module,
        one: true,
    },
    Rule {
        relation: Relation::Imports,
        name: "imports",
        definition: "The first imports the second directly",
        source: Type::Module,
        target: Type::Module,
        one: false,
    },
    Rule {
        relation: Relation::About,
        name: "about",
        definition: "The name of the first speaks of the second",
        source: Type::Declaration,
        target: Type::Idea,
        one: false,
    },
];

impl Relation {
    pub fn rule(self) -> &'static Rule {
        &RULES[self as usize]
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entity {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: Type,
    /// The Lean word of a declaration, or the sort of an idea.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub word: String,
    /// The file and line of a declaration, and the file of a module.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    /// The group of declarations that belong together most.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
}

/// A graph ready to be written.
#[derive(Clone, Debug, Default)]
pub struct Dump {
    pub library: String,
    pub entities: Vec<Entity>,
    /// From, how, to, by their places in `entities`.
    pub links: Vec<(u32, Relation, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Json,
    Turtle,
    JsonLd,
    GraphMl,
    /// The nodes for `neo4j-admin database import`.
    NodesCsv,
    /// The links for it.
    LinksCsv,
}

impl Format {
    /// The ends of file names, the longer first.
    pub const ENDINGS: [(&'static str, Self); 6] = [
        (".nodes.csv", Self::NodesCsv),
        (".links.csv", Self::LinksCsv),
        (".jsonld", Self::JsonLd),
        (".graphml", Self::GraphMl),
        (".json", Self::Json),
        (".ttl", Self::Turtle),
    ];

    pub fn of_file(name: &str) -> Option<Self> {
        let found = Self::ENDINGS.iter().find(|(end, _)| name.ends_with(end));
        found.map(|(_, format)| *format)
    }
}

impl Graph {
    /// The whole graph with its modules and ideas. `library` is the one it was made of.
    pub fn dump(&self, library: &Library, name: &str) -> Dump {
        let mut dump = Dump {
            library: name.to_owned(),
            ..Dump::default()
        };
        let modules = self.nodes().len();
        for node in self.nodes() {
            let declaration = &node.declaration;
            let place = format!(
                "{}:{}",
                library.module_path(declaration.module),
                declaration.line
            );
            dump.entities.push(Entity {
                id: format!("d{}", dump.entities.len()),
                name: declaration.name.clone(),
                kind: Type::Declaration,
                word: declaration.kind.word().to_owned(),
                place,
                group: Some(node.group),
            });
        }
        for (module, name) in library.modules() {
            dump.entities.push(Entity {
                id: format!("m{}", module.0),
                name: name.to_owned(),
                kind: Type::Module,
                word: String::new(),
                place: library.module_path(module).to_owned(),
                group: None,
            });
        }
        let ideas = dump.entities.len();
        let places: HashMap<&str, usize> = (ideas..)
            .zip(ontology::ideas())
            .map(|(at, idea)| (idea.id.as_str(), at))
            .collect();
        for (number, idea) in ontology::ideas().iter().enumerate() {
            dump.entities.push(Entity {
                id: format!("i{number}"),
                name: idea.id.clone(),
                kind: Type::Idea,
                word: idea.kind.clone(),
                place: String::new(),
                group: None,
            });
        }
        for (from, to, edge) in self.edges() {
            let relation = match edge {
                Edge::States => Relation::States,
                Edge::Uses => Relation::Uses,
            };
            dump.links.push((*from, relation, *to));
        }
        let at = |place: usize| u32::try_from(place).unwrap_or(u32::MAX);
        for (from, node) in (0_u32..).zip(self.nodes()) {
            let module = modules + node.declaration.module.0 as usize;
            dump.links.push((from, Relation::InModule, at(module)));
            for idea in self.ideas_of(from) {
                if let Some(place) = places.get(idea.id.as_str()) {
                    dump.links.push((from, Relation::About, at(*place)));
                }
            }
        }
        for (module, _) in library.modules() {
            for other in library.imports(module) {
                let (from, to) = (modules + module.0 as usize, modules + other.0 as usize);
                dump.links.push((at(from), Relation::Imports, at(to)));
            }
        }
        dump
    }
}

/// A name safe as the last part of an address.
fn local(text: &str) -> String {
    text.chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter
            } else {
                '_'
            }
        })
        .collect()
}

/// A string for Turtle and JSON, whose escapes agree for everything JSON escapes.
fn quoted(text: &str) -> String {
    json!(text).to_string()
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn csv(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

impl Dump {
    /// Where the graph breaks its own schema, in words. A graph made by [`Graph::dump`] never
    /// does; the tests and the command that writes a file check that.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut single = HashSet::new();
        for (from, relation, to) in &self.links {
            let rule = relation.rule();
            let ends = (
                self.entities.get(*from as usize),
                self.entities.get(*to as usize),
            );
            let (Some(source), Some(target)) = ends else {
                problems.push(format!(
                    "\"{}\" joins something that is not there",
                    rule.name
                ));
                continue;
            };
            let (first, second) = (&source.name, &target.name);
            if from == to {
                problems.push(format!("\"{first}\" {} itself", rule.name));
            }
            for (end, entity, wanted) in [
                ("starts", source, rule.source),
                ("ends", target, rule.target),
            ] {
                if entity.kind != wanted {
                    problems.push(format!(
                        "\"{}\" {end} at \"{}\", which is no {}",
                        rule.name,
                        entity.name,
                        wanted.name()
                    ));
                }
            }
            if rule.one && !single.insert((*from, *relation)) {
                problems.push(format!("\"{first}\" {} \"{second}\" and more", rule.name));
            }
        }
        problems
    }

    fn base(&self) -> String {
        format!("urn:grandmath:library:{}/", local(&self.library))
    }

    fn ends(&self) -> impl Iterator<Item = (&Entity, &'static Rule, &Entity)> {
        self.links.iter().filter_map(|(from, relation, to)| {
            let source = self.entities.get(*from as usize)?;
            Some((source, relation.rule(), self.entities.get(*to as usize)?))
        })
    }

    pub fn write(&self, format: Format, out: &mut dyn Write) -> io::Result<()> {
        match format {
            Format::Json => self.json(out),
            Format::Turtle => self.turtle(out),
            Format::JsonLd => self.json_ld(out),
            Format::GraphMl => self.graph_ml(out),
            Format::NodesCsv => self.nodes_csv(out),
            Format::LinksCsv => self.links_csv(out),
        }
    }

    fn json(&self, out: &mut dyn Write) -> io::Result<()> {
        let types = Type::ALL
            .map(|(_, name, definition)| json!({ "name": name, "definition": definition }));
        write!(
            out,
            "{{\"format\":\"grandmath graph\",\"version\":1,\"library\":{},\"types\":{},\"relations\":{},\"entities\":[",
            json!(self.library),
            json!(types),
            json!(RULES)
        )?;
        list(out, self.entities.iter().map(|entity| json!(entity)))?;
        write!(out, "],\"links\":[")?;
        let links = self.ends();
        list(
            out,
            links.map(|(from, rule, to)| json!([from.id, rule.name, to.id])),
        )?;
        writeln!(out, "]}}")
    }

    fn turtle(&self, out: &mut dyn Write) -> io::Result<()> {
        writeln!(out, "@prefix gm: <{}> .", self.base())?;
        for (prefix, address) in VOCABULARIES {
            writeln!(out, "@prefix {prefix}: <{address}> .")?;
        }
        writeln!(out)?;
        for (kind, name, definition) in Type::ALL {
            let concept = if kind == Type::Idea {
                " ; rdfs:subClassOf skos:Concept"
            } else {
                ""
            };
            writeln!(
                out,
                "gm:{name} a owl:Class ; rdfs:comment {}{concept} .",
                quoted(definition)
            )?;
        }
        for rule in &RULES {
            let one = if rule.one {
                ", owl:FunctionalProperty"
            } else {
                ""
            };
            writeln!(
                out,
                "gm:{} a owl:ObjectProperty{one} ; rdfs:comment {} ; rdfs:domain gm:{} ; rdfs:range gm:{} .",
                rule.name,
                quoted(rule.definition),
                rule.source.name(),
                rule.target.name()
            )?;
        }
        writeln!(out)?;
        for entity in &self.entities {
            write!(
                out,
                "gm:{} a gm:{} ; rdfs:label {}",
                entity.id,
                entity.kind.name(),
                quoted(&entity.name)
            )?;
            for (name, value) in [("word", &entity.word), ("place", &entity.place)] {
                if !value.is_empty() {
                    write!(out, " ; gm:{name} {}", quoted(value))?;
                }
            }
            if let Some(group) = entity.group {
                write!(out, " ; gm:group {group}")?;
            }
            writeln!(out, " .")?;
        }
        writeln!(out)?;
        for (from, rule, to) in self.ends() {
            writeln!(out, "gm:{} gm:{} gm:{} .", from.id, rule.name, to.id)?;
        }
        Ok(())
    }

    fn json_ld(&self, out: &mut dyn Write) -> io::Result<()> {
        let mut context = serde_json::Map::from_iter([("gm".to_owned(), json!(self.base()))]);
        context.extend(
            VOCABULARIES
                .iter()
                .map(|(prefix, address)| ((*prefix).to_owned(), json!(address))),
        );
        write!(out, "{{\"@context\":{},\"@graph\":[", json!(context))?;
        let known = |name: &str| json!({ "@id": format!("gm:{name}") });
        let classes = Type::ALL.iter().map(|(kind, name, definition)| {
            let mut class = json!({ "@id": format!("gm:{name}"), "@type": "owl:Class", "rdfs:comment": definition });
            if *kind == Type::Idea {
                class["rdfs:subClassOf"] = json!({ "@id": "skos:Concept" });
            }
            class
        });
        let properties = RULES.iter().map(|rule| {
            let mut types = vec!["owl:ObjectProperty"];
            types.extend(rule.one.then_some("owl:FunctionalProperty"));
            json!({
                "@id": format!("gm:{}", rule.name), "@type": types,
                "rdfs:comment": rule.definition, "rdfs:domain": known(rule.source.name()),
                "rdfs:range": known(rule.target.name()),
            })
        });
        // The links of each node, found once.
        let mut links: HashMap<&str, Vec<(&'static str, &str)>> = HashMap::new();
        for (from, rule, to) in self.ends() {
            links
                .entry(from.id.as_str())
                .or_default()
                .push((rule.name, to.id.as_str()));
        }
        let nodes = self.entities.iter().map(|entity| {
            let mut node = json!({
                "@id": format!("gm:{}", entity.id), "@type": format!("gm:{}", entity.kind.name()),
                "rdfs:label": entity.name,
            });
            for (name, value) in [("gm:word", &entity.word), ("gm:place", &entity.place)] {
                if !value.is_empty() {
                    node[name] = json!(value);
                }
            }
            if let Some(group) = entity.group {
                node["gm:group"] = json!(group);
            }
            for rule in &RULES {
                let own = links.get(entity.id.as_str()).into_iter().flatten();
                let targets: Vec<_> = own
                    .filter(|(name, _)| *name == rule.name)
                    .map(|(_, to)| known(to))
                    .collect();
                if !targets.is_empty() {
                    node[format!("gm:{}", rule.name)] = json!(targets);
                }
            }
            node
        });
        list(out, classes.chain(properties).chain(nodes))?;
        writeln!(out, "]}}")
    }

    fn graph_ml(&self, out: &mut dyn Write) -> io::Result<()> {
        writeln!(
            out,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">"
        )?;
        for name in ["name", "type", "word", "place"] {
            writeln!(
                out,
                "<key id=\"{name}\" for=\"node\" attr.name=\"{name}\" attr.type=\"string\"/>"
            )?;
        }
        writeln!(
            out,
            "<key id=\"group\" for=\"node\" attr.name=\"group\" attr.type=\"long\"/>\n\
             <key id=\"relation\" for=\"edge\" attr.name=\"relation\" attr.type=\"string\"/>\n\
             <graph id=\"G\" edgedefault=\"directed\">"
        )?;
        for entity in &self.entities {
            write!(out, "<node id=\"{}\">", entity.id)?;
            for (key, value) in [
                ("name", entity.name.as_str()),
                ("type", entity.kind.name()),
                ("word", &entity.word),
                ("place", &entity.place),
            ] {
                if !value.is_empty() {
                    write!(out, "<data key=\"{key}\">{}</data>", xml(value))?;
                }
            }
            if let Some(group) = entity.group {
                write!(out, "<data key=\"group\">{group}</data>")?;
            }
            writeln!(out, "</node>")?;
        }
        for (from, rule, to) in self.ends() {
            writeln!(
                out,
                "<edge source=\"{}\" target=\"{}\"><data key=\"relation\">{}</data></edge>",
                from.id, to.id, rule.name
            )?;
        }
        writeln!(out, "</graph>\n</graphml>")
    }

    fn nodes_csv(&self, out: &mut dyn Write) -> io::Result<()> {
        writeln!(out, "id:ID,name,:LABEL,word,place,group:long")?;
        for entity in &self.entities {
            writeln!(
                out,
                "{},{},{},{},{},{}",
                entity.id,
                csv(&entity.name),
                entity.kind.name(),
                csv(&entity.word),
                csv(&entity.place),
                entity
                    .group
                    .map(|group| group.to_string())
                    .unwrap_or_default()
            )?;
        }
        Ok(())
    }

    fn links_csv(&self, out: &mut dyn Write) -> io::Result<()> {
        writeln!(out, ":START_ID,:END_ID,:TYPE")?;
        for (from, rule, to) in self.ends() {
            writeln!(out, "{},{},{}", from.id, to.id, rule.name.to_uppercase())?;
        }
        Ok(())
    }
}

const VOCABULARIES: [(&str, &str); 3] = [
    ("rdfs", "http://www.w3.org/2000/01/rdf-schema#"),
    ("owl", "http://www.w3.org/2002/07/owl#"),
    ("skos", "http://www.w3.org/2004/02/skos/core#"),
];

/// The values with commas between them, one on each line.
fn list(out: &mut dyn Write, values: impl Iterator<Item = serde_json::Value>) -> io::Result<()> {
    for (at, value) in values.enumerate() {
        write!(out, "{}\n{value}", if at == 0 { "" } else { "," })?;
    }
    writeln!(out)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::Value;

    use super::*;

    fn dump() -> Dump {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("A.lean"),
            "theorem Num.add_comm : a := b\n",
        )
        .unwrap();
        fs::write(
            folder.path().join("B.lean"),
            "import A\ntheorem «odd\"name,<x>» : a := b\ntheorem other : a := Num.add_comm\n",
        )
        .unwrap();
        let library = Library::scan(folder.path()).unwrap();
        let graph = Graph::of(&library).unwrap();
        graph.dump(&library, "my library")
    }

    fn written(dump: &Dump, format: Format) -> String {
        let mut out = Vec::new();
        dump.write(format, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn a_library_keeps_to_the_schema() {
        let dump = dump();
        assert!(dump.problems().is_empty(), "{:?}", dump.problems());
        let has = |from: &str, relation: &str, to: &str| {
            dump.ends().any(|(a, rule, b)| {
                (a.name.as_str(), rule.name, b.name.as_str()) == (from, relation, to)
            })
        };
        assert!(has("Num.add_comm", "about", "commutativity"));
        assert!(has("Num.add_comm", "in_module", "A"));
        assert!(has("B", "imports", "A"));
        assert!(has("other", "uses", "Num.add_comm"));
    }

    #[test]
    fn each_broken_rule_is_named() {
        let mut broken = dump();
        let module = broken
            .entities
            .iter()
            .position(|it| it.kind == Type::Module);
        let module = u32::try_from(module.unwrap()).unwrap();
        broken.links = vec![
            (0, Relation::Uses, 9_999),
            (0, Relation::Uses, 0),
            (module, Relation::Uses, 0),
            (0, Relation::InModule, module),
            (0, Relation::InModule, module + 1),
        ];
        let said = broken.problems().join("\n");
        for part in ["not there", "itself", "which is no declaration", "and more"] {
            assert!(said.contains(part), "{part}: {said}");
        }
    }

    #[test]
    fn every_format_is_well_formed_and_escapes_names() {
        let dump = dump();
        let json: Value = serde_json::from_str(&written(&dump, Format::Json)).unwrap();
        assert_eq!(
            json["entities"].as_array().unwrap().len(),
            dump.entities.len()
        );
        assert_eq!(json["links"].as_array().unwrap().len(), dump.links.len());
        let linked: Value = serde_json::from_str(&written(&dump, Format::JsonLd)).unwrap();
        let graph = linked["@graph"].as_array().unwrap();
        assert!(
            graph
                .iter()
                .any(|node| node["gm:uses"][0]["@id"] == "gm:d0")
        );
        let turtle = written(&dump, Format::Turtle);
        assert!(turtle.contains("rdfs:label \"«odd\\\"name,<x>»\""));
        assert!(turtle.contains("gm:d2 gm:uses gm:d0 ."));
        assert!(written(&dump, Format::GraphMl).contains("«odd&quot;name,&lt;x&gt;»"));
        assert!(
            written(&dump, Format::NodesCsv)
                .contains("d1,\"«odd\"\"name,<x>»\",declaration,theorem,B.lean:2,")
        );
        assert!(written(&dump, Format::LinksCsv).contains("d2,d0,USES"));
        assert_eq!(Format::of_file("a.nodes.csv"), Some(Format::NodesCsv));
        assert_eq!(Format::of_file("a.xml"), None);
    }
}
