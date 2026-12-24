use super::graph_lock::{self, Edge, Node};
use super::hash::is_sha256;
use super::tables::{Moved, fields, objects, specs};
use crate::plain::Object;
use serde_json::Value;
use std::collections::BTreeSet;

const KINDS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

type Done = Result<(), String>;

fn crates(place: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>) -> Done {
    specs(place, old, new, &["^", "~", ">=", "="], moved)
}

fn of_target(place: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>) -> Done {
    let (old, new) = objects(place, old, new)?;
    fields(&format!("{place} "), old, new, (&KINDS, crates), moved)
}

fn table(place: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>) -> Done {
    let (was, is) = objects(place, old, new)?;
    let inner = format!("{place} ");
    match place {
        "workspace" => fields(&inner, was, is, (&["dependencies"], crates), moved),
        "target" => {
            let names: Vec<&str> = was.keys().map(String::as_str).collect();
            fields(&inner, was, is, (&names, of_target), moved)
        }
        _ => crates(place, old, new, moved),
    }
}

pub(super) fn spec(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let tables = [&KINDS[..], &["workspace", "target"]].concat();
    let mut moved = Vec::new();
    fields("", old, new, (&tables, table), &mut moved)?;
    Ok(moved)
}

fn node(value: &Value) -> Option<Node> {
    let mut rest = value.as_object()?.clone();
    let mut text = |name: &str| rest.remove(name)?.as_str().map(str::to_owned);
    let (name, version) = (text("name")?, text("version")?);
    let source = text("source").unwrap_or_default();
    let is_published = ["registry+", "sparse+"]
        .iter()
        .any(|kind| source.starts_with(kind));
    let edges = match rest.remove("dependencies") {
        None => Vec::new(),
        Some(all) => all.as_array()?.iter().map(edge).collect::<Option<_>>()?,
    };
    let checksum = rest.get("checksum").and_then(Value::as_str);
    Some(Node {
        name,
        version,
        source,
        is_published,
        is_known: checksum.is_some_and(is_sha256) && rest.len() == 1,
        hashes: checksum.map(str::to_owned).into_iter().collect(),
        hosts: BTreeSet::new(),
        rest,
        edges,
    })
}

/// A name, with the version where the lock has more than one, and then the source where it has
/// that version from more than one.
fn edge(value: &Value) -> Option<Edge> {
    let mut words = value.as_str()?.split(' ');
    let (name, version) = (words.next()?, words.next());
    let has_more = words.next().is_some();
    (!has_more).then(|| Edge {
        label: String::new(),
        name: name.to_owned(),
        version: version.map(str::to_owned),
    })
}

fn packages(_: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>) -> Done {
    let nodes = |value: &Value| -> Result<Vec<Node>, String> {
        let all = value
            .as_array()
            .and_then(|all| all.iter().map(node).collect());
        all.ok_or_else(|| "has a package in an unknown form".into())
    };
    let never = |_: &str, _: &Value, _: &Value| false;
    moved.extend(graph_lock::moves(&nodes(old)?, &nodes(new)?, never)?);
    Ok(())
}

pub(super) fn lock(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let is_known =
        |file: &Object| matches!(file.get("version").and_then(Value::as_u64), Some(3 | 4));
    if !(is_known(old) && is_known(new)) {
        return Err("has a lock version that the program does not know".into());
    }
    let mut moved = Vec::new();
    fields("", old, new, (&["package"], packages), &mut moved)?;
    Ok(moved)
}
