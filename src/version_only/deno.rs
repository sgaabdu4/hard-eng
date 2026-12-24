use super::graph_lock::{self, Edge, Node};
use super::hash::{is_of_npm, is_sha256};
use super::number::{SIGNS, fits, locked, rises, same_range};
use super::tables::{Moved, fields, objects};
use crate::plain::Object;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const PROJECT: &str = "the project";

/// `jsr:<package>@<range>/<path>`, or the same with `npm:`.
#[derive(Clone, Copy)]
struct Import<'a> {
    registry: &'a str,
    has_slash: bool,
    package: &'a str,
    range: &'a str,
    path: &'a str,
}

/// The place of the sign between a package and its version. A scope starts with the same sign.
fn split(text: &str) -> Option<(&str, &str)> {
    let at = text
        .char_indices()
        .skip(1)
        .find(|(_, sign)| *sign == '@')?
        .0;
    Some((text.get(..at)?, text.get(at + 1..)?))
}

fn import(text: &str) -> Option<Import<'_>> {
    let registry = ["jsr:", "npm:"]
        .into_iter()
        .find(|kind| text.starts_with(kind))?;
    let rest = text.strip_prefix(registry)?;
    let plain = rest.strip_prefix('/');
    let (package, tail) = split(plain.unwrap_or(rest))?;
    let (range, path) = tail.split_once('/').unwrap_or((tail, ""));
    Some(Import {
        registry,
        has_slash: plain.is_some(),
        package,
        range,
        path,
    })
}

impl Import<'_> {
    fn name(&self) -> String {
        format!("{}{}", self.registry, self.package)
    }

    /// Everything but the version.
    fn rest(&self) -> (&str, bool, &str, &str) {
        (self.registry, self.has_slash, self.package, self.path)
    }

    /// Deno writes a range into its lock in a form of its own.
    fn is_same(&self, held: &str) -> bool {
        import(held)
            .is_some_and(|held| held.name() == self.name() && same_range(self.range, held.range))
    }
}

fn imports(place: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>) -> Result<(), String> {
    let (old, new) = objects(place, old, new)?;
    let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    for name in names {
        let (was, is) = match (old.get(name), new.get(name)) {
            (Some(was), Some(is)) => (was, is),
            (None, _) => return Err(format!("{name} is added to {place}")),
            (_, None) => return Err(format!("{name} is removed from {place}")),
        };
        if was == is {
            continue;
        }
        let both = was
            .as_str()
            .and_then(import)
            .zip(is.as_str().and_then(import));
        let (was, is) = both.ok_or_else(|| {
            format!("changes the import {name}, which has no version that the program understands")
        })?;
        if was.rest() != is.rest() {
            return Err(format!(
                "changes more than the version of the import {name}"
            ));
        }
        rises(was.range, is.range, &SIGNS).map_err(|why| format!("{name} in {place} {why}"))?;
        moved.push((is.name(), was.range.into(), is.range.into()));
    }
    Ok(())
}

pub(super) fn spec(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let mut moved = Vec::new();
    fields("", old, new, (&["imports"], imports), &mut moved)?;
    Ok(moved)
}

struct Lock<'a> {
    /// The version that each specifier got.
    specifiers: BTreeMap<&'a str, &'a str>,
    /// Each import of the workspace with the folder of its member.
    asked: BTreeSet<(&'a str, &'a str)>,
    packages: Vec<(&'static str, &'a str, &'a Object)>,
}

fn texts(value: Option<&Value>) -> Option<Vec<&str>> {
    let Some(value) = value else {
        return Some(Vec::new());
    };
    value.as_array()?.iter().map(Value::as_str).collect()
}

impl<'a> Lock<'a> {
    fn read(file: &'a Object) -> Result<Self, String> {
        if file.get("version").and_then(Value::as_str) != Some("5") {
            return Err("has a lock version that the program does not know".into());
        }
        Self::parts(file).ok_or_else(|| "has a part in an unknown form".into())
    }

    fn parts(file: &'a Object) -> Option<Self> {
        let table = |file: &'a Object, name: &str| match file.get(name) {
            None => Some(None),
            Some(table) => table.as_object().map(Some),
        };
        let specifiers = table(file, "specifiers")?.into_iter().flatten();
        let mut packages = Vec::new();
        for (registry, name) in [("jsr:", "jsr"), ("npm:", "npm")] {
            for (id, entry) in table(file, name)?.into_iter().flatten() {
                packages.push((registry, id.as_str(), entry.as_object()?));
            }
        }
        let mut asked = BTreeSet::new();
        if let Some(space) = table(file, "workspace")? {
            let own = texts(space.get("dependencies"))?;
            asked.extend(own.into_iter().map(|one| ("", one)));
            for (folder, member) in table(space, "members")?.into_iter().flatten() {
                let own = texts(member.get("dependencies"))?;
                asked.extend(own.into_iter().map(|one| (folder.as_str(), one)));
            }
        }
        Some(Lock {
            specifiers: specifiers
                .map(|(name, version)| Some((name.as_str(), version.as_str()?)))
                .collect::<Option<_>>()?,
            asked,
            packages,
        })
    }

    /// A need of a package of JSR leaves its range out when the lock has one specifier for it.
    fn specifier(&self, need: &str) -> Option<&'a str> {
        if let Some((name, _)) = self.specifiers.get_key_value(need) {
            return Some(*name);
        }
        let is_meant = |name: &&&str| import(name).is_some_and(|one| one.name() == need);
        let mut all = self.specifiers.keys().filter(is_meant);
        let first = all.next()?;
        all.next().is_none().then_some(*first)
    }

    fn edge(&self, label: &str, specifier: &str) -> Option<Edge> {
        let version = self.specifiers.get(specifier)?;
        Some(Edge {
            label: label.to_owned(),
            name: import(specifier)?.name(),
            version: Some(without_peers(version).to_owned()),
        })
    }

    fn node(&self, registry: &str, id: &str, entry: &Object) -> Option<Node> {
        let (name, version) = split(id)?;
        let mut rest = entry.clone();
        rest.remove("deprecated");
        let mut edges = Vec::new();
        for kind in ["dependencies", "optionalDependencies"] {
            let needs = rest.remove(kind);
            for need in texts(needs.as_ref())? {
                edges.push(if registry == "jsr:" {
                    self.edge(kind, self.specifier(need)?)?
                } else {
                    npm_edge(kind, need)
                });
            }
        }
        let hash = rest.get("integrity").and_then(Value::as_str);
        let is_hash = if registry == "jsr:" {
            is_sha256
        } else {
            is_of_npm
        };
        let known = ["integrity", "bin", "scripts", "os", "cpu", "optionalPeers"];
        Some(Node {
            name: format!("{registry}{name}"),
            version: without_peers(version).to_owned(),
            source: registry.to_owned(),
            is_published: true,
            is_known: hash.is_some_and(is_hash)
                && rest.keys().all(|name| known.contains(&name.as_str())),
            hashes: hash.map(str::to_owned).into_iter().collect(),
            hosts: BTreeSet::new(),
            rest,
            edges,
        })
    }

    /// The packages, and one more that needs what the workspace asks for and what a source file
    /// asked for before and after.
    fn nodes(&self, other: &Lock<'_>) -> Result<Vec<Node>, String> {
        let unread = |what: &str| format!("has {what} in an unknown form");
        let mut found = Vec::new();
        let mut edges = Vec::new();
        for (folder, specifier) in &self.asked {
            let edge = self.edge(folder, specifier);
            edges.push(edge.ok_or_else(|| unread(specifier))?);
        }
        let is_asked = |name: &str| self.asked.iter().any(|(_, asked)| *asked == name);
        for name in self.specifiers.keys().filter(|name| !is_asked(name)) {
            if other.specifiers.contains_key(name) {
                edges.push(self.edge("source", name).ok_or_else(|| unread(name))?);
            }
        }
        for (registry, id, entry) in &self.packages {
            let node = self.node(registry, id, entry);
            found.push(node.ok_or_else(|| unread(&format!("{registry}{id}")))?);
        }
        found.push(Node {
            name: PROJECT.into(),
            version: String::new(),
            source: String::new(),
            is_published: false,
            is_known: true,
            hashes: Vec::new(),
            hosts: BTreeSet::new(),
            rest: Object::new(),
            edges,
        });
        Ok(found)
    }

    /// Each new specifier has a package in its range and somebody who needs it.
    fn judge_specifiers(&self, old: &Lock<'_>) -> Result<(), String> {
        let needs = self
            .packages
            .iter()
            .filter(|(registry, _, _)| *registry == "jsr:");
        let needed: BTreeSet<&str> = needs
            .flat_map(|(_, _, entry)| texts(entry.get("dependencies")).unwrap_or_default())
            .filter_map(|need| self.specifier(need))
            .chain(self.asked.iter().map(|(_, asked)| *asked))
            .collect();
        for (name, held) in &self.specifiers {
            let version = without_peers(held);
            let one = import(name).ok_or_else(|| format!("has {name} in an unknown form"))?;
            let is_there = self.packages.iter().any(|(registry, id, _)| {
                *registry == one.registry && split(id) == Some((one.package, *held))
            });
            if !is_there {
                return Err(format!(
                    "has not one {}@{held} that the specifier {name} can need",
                    one.name()
                ));
            }
            let before = old.specifiers.get(name);
            if before == Some(held) {
                continue;
            }
            if before.is_none() && !needed.contains(name) {
                return Err(format!("has the specifier {name}, which no package needs"));
            }
            let fits = locked(version).and_then(|version| fits(one.range, &version));
            if fits != Some(true) {
                return Err(format!(
                    "has {version} for {name}, which is not in that range"
                ));
            }
        }
        Ok(())
    }
}

/// Behind the version stand the peers that the package got.
fn without_peers(version: &str) -> &str {
    version
        .split_once('_')
        .map_or(version, |(version, _)| version)
}

/// A name, with the version where the lock has more than one, and after `@npm:` the real name.
fn npm_edge(label: &str, need: &str) -> Edge {
    let real = need.split_once("@npm:").map_or(need, |(_, real)| real);
    let (name, version) = match split(real) {
        Some((name, version)) => (name, Some(without_peers(version).to_owned())),
        None => (real, None),
    };
    Edge {
        label: label.to_owned(),
        name: format!("npm:{name}"),
        version,
    }
}

fn without_asked(workspace: &Value) -> Value {
    let mut rest = workspace.clone();
    if let Some(space) = rest.as_object_mut() {
        space.remove("dependencies");
        for member in space
            .get_mut("members")
            .and_then(Value::as_object_mut)
            .into_iter()
            .flatten()
        {
            if let Some(member) = member.1.as_object_mut() {
                member.remove("dependencies");
            }
        }
    }
    rest
}

pub(super) fn lock(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let (was, is) = (Lock::read(old)?, Lock::read(new)?);
    let names = |lock: &Lock<'_>| -> BTreeSet<(String, Option<String>)> {
        let asked = lock.asked.iter();
        asked
            .map(|(folder, one)| ((*folder).to_owned(), import(one).map(|one| one.name())))
            .collect()
    };
    if names(&was) != names(&is) || was.asked.len() != is.asked.len() {
        return Err("adds or removes an import of the workspace".into());
    }
    let tables: &[&str] = &["specifiers", "jsr", "npm", "workspace"];
    let is_same_space = |place: &str, old: &Value, new: &Value, _: &mut Vec<Moved>| {
        if place == "workspace" && without_asked(old) != without_asked(new) {
            return Err("changes the workspace".into());
        }
        Ok(())
    };
    fields("", old, new, (tables, is_same_space), &mut Vec::new())?;
    is.judge_specifiers(&was)?;
    graph_lock::moves(&was.nodes(&is)?, &is.nodes(&was)?, |_, _, _| false)
}

/// Each import that moves in these settings stands in the lock, and the lock has no other new one.
pub(super) fn disagrees(
    (old_lock, new_lock): &(Object, Object),
    settings: &[(&str, &(Object, Object))],
) -> Option<String> {
    let (was, is) = (Lock::read(old_lock).ok()?, Lock::read(new_lock).ok()?);
    let table = |file: &Object| {
        let found = file.get("imports").and_then(Value::as_object);
        found.cloned().unwrap_or_default()
    };
    let mut moved: Vec<(&str, String)> = Vec::new();
    for (path, (old, new)) in settings {
        let old = table(old);
        let changed = table(new)
            .into_iter()
            .filter(|(name, value)| old.get(name) != Some(value));
        moved.extend(changed.filter_map(|(_, value)| Some((*path, value.as_str()?.to_owned()))));
    }
    let is_held = |(_, value): &&(&str, String)| {
        import(value).is_some_and(|one| is.asked.iter().any(|(_, held)| one.is_same(held)))
    };
    if let Some((path, value)) = moved.iter().find(|one| !is_held(one)) {
        let plain = import(value).map(|one| format!("{}@{}", one.name(), one.range));
        let value = plain.as_ref().unwrap_or(value);
        return Some(format!("does not hold the import {value} of {path}"));
    }
    let (_, other) = is.asked.difference(&was.asked).find(|(_, held)| {
        !moved
            .iter()
            .filter_map(|(_, value)| import(value))
            .any(|one| one.is_same(held))
    })?;
    Some(format!(
        "has the import {other}, and no changed file asks for it"
    ))
}
