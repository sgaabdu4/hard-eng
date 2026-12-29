//! The rule for a lock that lists its packages with the names that each of them needs.

use super::number::locked;
use super::sets::{self, Set};
use super::tables::Moved;
use crate::plain::Object;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Edge {
    /// The kind of the need, such as an extra.
    pub label: String,
    pub name: String,
    pub version: Option<String>,
}

pub(super) struct Node {
    pub name: String,
    pub version: String,
    pub source: String,
    /// It comes from a registry, and not from the project, a folder or Git.
    pub is_published: bool,
    /// A published package has all that the program knows, and nothing else.
    pub is_known: bool,
    pub hashes: Vec<String>,
    /// The hosts of its files.
    pub hosts: BTreeSet<String>,
    /// Each field but the name, the version, the source and the edges.
    pub rest: Object,
    pub edges: Vec<Edge>,
}

impl Node {
    fn id(&self) -> String {
        if self.is_published {
            format!("{}@{}", self.name, self.version)
        } else {
            self.name.clone()
        }
    }

    fn needs(&self) -> Vec<(&str, &str)> {
        let mut all: Vec<(&str, &str)> = self
            .edges
            .iter()
            .map(|edge| (edge.label.as_str(), edge.name.as_str()))
            .collect();
        all.sort_unstable();
        all
    }
}

type Nodes<'a> = BTreeMap<String, &'a Node>;

fn by_id(nodes: &[Node]) -> Result<Nodes<'_>, String> {
    let mut found = Nodes::new();
    for node in nodes {
        if found.insert(node.id(), node).is_some() {
            return Err(format!("has two packages {}", node.id()));
        }
    }
    Ok(found)
}

fn target<'a>(nodes: &'a [Node], edge: &Edge) -> Option<&'a Node> {
    let is_meant = |node: &&Node| {
        let version = edge.version.as_ref();
        node.name == edge.name && version.is_none_or(|version| *version == node.version)
    };
    let mut all = nodes.iter().filter(is_meant);
    let first = all.next()?;
    all.next().is_none().then_some(first)
}

/// What the project itself needs stays, but the versions.
fn judge_own(
    old: &Nodes<'_>,
    new: &Nodes<'_>,
    may_change: fn(&str, &Value, &Value) -> bool,
) -> Result<(), String> {
    let own = |nodes: &Nodes<'_>| -> BTreeSet<String> {
        let own = nodes.iter().filter(|(_, node)| !node.is_published);
        own.map(|(id, _)| id.clone()).collect()
    };
    if let Some(name) = own(old).symmetric_difference(&own(new)).next() {
        return Err(format!("adds or removes {name}, which is from no registry"));
    }
    for name in own(new) {
        let (Some(was), Some(is)) = (old.get(&name), new.get(&name)) else {
            continue;
        };
        if (&was.version, &was.source) != (&is.version, &is.source) {
            return Err(format!("changes {name}, which is from no registry"));
        }
        if was.needs() != is.needs() {
            return Err(format!("changes what {name} needs"));
        }
        let fields: BTreeSet<&String> = was.rest.keys().chain(is.rest.keys()).collect();
        for field in fields {
            let is_same = match (was.rest.get(field), is.rest.get(field)) {
                (Some(was), Some(is)) => was == is || may_change(field, was, is),
                _ => false,
            };
            if !is_same {
                return Err(format!("changes {field} of {name}"));
            }
        }
    }
    Ok(())
}

fn judge_published(old: &Nodes<'_>, new: &Nodes<'_>) -> Result<(), String> {
    let published: Vec<&&Node> = old.values().filter(|node| node.is_published).collect();
    let held: BTreeSet<&String> = published.iter().flat_map(|node| &node.hashes).collect();
    for (id, node) in new.iter().filter(|(_, node)| node.is_published) {
        if let Some(was) = old.get(id).filter(|was| was.is_published) {
            let is_same = was.source == node.source && was.rest == node.rest;
            if !is_same || was.needs() != node.needs() {
                return Err(format!("changes {id}, and its version stays"));
            }
            continue;
        }
        let named: Vec<&&&Node> = published
            .iter()
            .filter(|was| was.name == node.name)
            .collect();
        let is_from = |was: &Node| was.source == node.source;
        let is_same = if named.is_empty() {
            published.iter().any(|was| is_from(was))
        } else {
            named.iter().any(|was| is_from(was))
        };
        if !is_same {
            return Err(format!("takes {id} from another source than before"));
        }
        if !node.is_known {
            return Err(format!("has no known form of {id}"));
        }
        let of_source = published.iter().filter(|was| is_from(was));
        let hosts: BTreeSet<&String> = of_source.flat_map(|was| &was.hosts).collect();
        if node.hosts.iter().any(|host| !hosts.contains(host)) {
            return Err(format!("takes {id} from another address than before"));
        }
        if node.hashes.iter().any(|hash| held.contains(hash)) {
            return Err(format!("has the hash of another version for {id}"));
        }
    }
    Ok(())
}

fn judge_reach(nodes: &[Node]) -> Result<(), String> {
    let mut waiting: Vec<&Node> = nodes.iter().filter(|node| !node.is_published).collect();
    let mut seen = BTreeSet::new();
    while let Some(node) = waiting.pop() {
        if !seen.insert(node.id()) {
            continue;
        }
        for edge in &node.edges {
            let found = target(nodes, edge);
            waiting.push(
                found.ok_or_else(|| {
                    format!("has not one {} that {} can need", edge.name, node.id())
                })?,
            );
        }
    }
    match nodes.iter().find(|node| !seen.contains(&node.id())) {
        Some(node) => Err(format!("has {}, which no package needs", node.id())),
        None => Ok(()),
    }
}

/// By the need, the versions that a package of the project gets.
fn direct<'a>(nodes: &'a [Node], own: &'a Node) -> BTreeMap<(&'a str, &'a str), Vec<&'a str>> {
    let mut found = BTreeMap::new();
    for edge in &own.edges {
        let versions: &mut Vec<&str> = found.entry((&*edge.label, &*edge.name)).or_default();
        versions.extend(target(nodes, edge).map(|node| node.version.as_str()));
    }
    found
}

pub(super) fn moves(
    old: &[Node],
    new: &[Node],
    may_change: fn(&str, &Value, &Value) -> bool,
) -> Result<Vec<Moved>, String> {
    let (was, is) = (by_id(old)?, by_id(new)?);
    judge_own(&was, &is, may_change)?;
    judge_published(&was, &is)?;
    judge_reach(new)?;
    let set = |nodes: &[Node]| -> Set {
        let published = nodes.iter().filter(|node| node.is_published);
        published
            .map(|node| (node.name.clone(), node.version.clone()))
            .collect()
    };
    let moved = sets::moves(&set(old), &set(new), |_, has_fallen| has_fallen)?;
    for (id, own) in is.iter().filter(|(_, node)| !node.is_published) {
        let Some(before) = was.get(id) else { continue };
        let before = direct(old, before);
        for (need, versions) in direct(new, own) {
            let sorted = |versions: &[&str]| {
                let mut all: Vec<_> = versions.iter().map(|version| locked(version)).collect();
                all.sort();
                all
            };
            let held = before.get(&need).map(Vec::as_slice).unwrap_or_default();
            let is_lower = sorted(held)
                .iter()
                .zip(sorted(&versions))
                .any(|(was, is)| is < *was);
            if held != versions && is_lower {
                return Err(format!("moves {} of {id} to a lower version", need.1));
            }
        }
    }
    Ok(moved)
}
