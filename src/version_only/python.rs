use super::graph_lock::{self, Edge, Node};
use super::hash::is_of_python;
use super::number::rises_in_python;
use super::requirements::is_package;
use super::tables::{Moved, fields, objects};
use crate::plain::Object;
use serde_json::Value;
use std::collections::BTreeSet;

const SIGNS: [&str; 3] = ["==", ">=", "~="];

type Done = Result<(), String>;

/// The package, the versions and the marker of one requirement, without the space between them.
fn requirement(value: &Value) -> Option<(String, String, String)> {
    let text = value.as_str()?;
    let (text, marker) = text.split_once(';').unwrap_or((text, ""));
    let at = text.find(['=', '<', '>', '!', '~'])?;
    let package = text.get(..at)?.trim();
    let versions = text.get(at..)?.split_whitespace().collect();
    is_package(package).then(|| (package.to_owned(), versions, marker.trim().to_owned()))
}

fn list(place: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>) -> Done {
    let unread = || format!("{place} has a form that the program does not understand");
    let (old, new) = old.as_array().zip(new.as_array()).ok_or_else(unread)?;
    if old.len() != new.len() {
        return Err(format!("a package is added to {place} or removed from it"));
    }
    for (was, is) in old.iter().zip(new).filter(|(was, is)| was != is) {
        let (was, is) = requirement(was).zip(requirement(is)).ok_or_else(unread)?;
        let ((name, from, marker), (other, to, now)) = (was, is);
        if name != other || marker != now {
            return Err(format!("{place} changes more than the version of {name}"));
        }
        if from == to {
            continue;
        }
        rises_in_python(&from, &to, &SIGNS).map_err(|why| format!("{name} in {place} {why}"))?;
        moved.push((name, from, to));
    }
    Ok(())
}

fn lists(place: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>) -> Done {
    let (was, is) = objects(place, old, new)?;
    let names: Vec<&str> = was.keys().map(String::as_str).collect();
    fields(&format!("{place} "), was, is, (&names, list), moved)
}

fn table(place: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>) -> Done {
    if place != "project" {
        return lists(place, old, new, moved);
    }
    let (was, is) = objects(place, old, new)?;
    let read = |place: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>| {
        if old.is_array() {
            list(place, old, new, moved)
        } else {
            lists(place, old, new, moved)
        }
    };
    let tables: &[&str] = &["dependencies", "optional-dependencies"];
    fields("project ", was, is, (tables, read), moved)
}

pub(super) fn spec(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let mut moved = Vec::new();
    let tables: &[&str] = &["project", "dependency-groups"];
    fields("", old, new, (tables, table), &mut moved)?;
    Ok(moved)
}

fn edges(label: &str, list: &Value, found: &mut Vec<Edge>) -> Option<()> {
    for need in list.as_array()? {
        let need = need.as_object()?;
        let text = |name: &str| need.get(name).and_then(Value::as_str).map(str::to_owned);
        let details = ["extra", "marker"].map(|name| need.get(name).map(Value::to_string));
        found.push(Edge {
            label: format!("{label} {details:?}"),
            name: text("name")?,
            version: text("version"),
        });
    }
    Some(())
}

/// The start of an address up to its folder: the scheme and the host.
fn host(file: &Value) -> Option<String> {
    let address = file.get("url")?.as_str()?;
    let (host, _) = address.strip_prefix("https://")?.split_once('/')?;
    Some(host.to_owned())
}

/// A name as Python compares it: case and the kind of a separator do not count.
fn plain_name(text: &str) -> String {
    let parts = text.split(['-', '_', '.']).filter(|part| !part.is_empty());
    parts.collect::<Vec<_>>().join("-").to_ascii_lowercase()
}

/// A version as Python compares it: no zeros in front of a number, and none as the last parts.
fn plain_version(text: &str) -> (Vec<String>, String) {
    let (version, local) = text.split_once('+').unwrap_or((text, ""));
    let mut parts: Vec<String> = version
        .split('.')
        .map(|part| match part.trim_start_matches('0') {
            "" => "0".to_owned(),
            rest => rest.to_owned(),
        })
        .collect();
    while parts.last().is_some_and(|part| part == "0") {
        parts.pop();
    }
    (parts, plain_name(local))
}

/// If the file name of the address is that of this package and version.
fn is_named(file: &Value, name: &str, version: &str) -> bool {
    let read = || {
        let address = file.get("url")?.as_str()?;
        let (address, _) = address.split_once(['?', '#']).unwrap_or((address, ""));
        let held = address.rsplit('/').next()?.replace("%2B", "+");
        let (own, held) = if let Some(wheel) = held.strip_suffix(".whl") {
            let parts: Vec<&str> = wheel.split('-').collect();
            let (5 | 6, [own, held, ..]) = (parts.len(), parts.as_slice()) else {
                return None;
            };
            ((*own).to_owned(), (*held).to_owned())
        } else {
            let mut ends = [".tar.gz", ".zip", ".tar.bz2", ".tar.xz", ".tgz"].iter();
            let source = ends.find_map(|end| held.strip_suffix(end))?;
            let (own, held) = source.rsplit_once('-')?;
            (own.to_owned(), held.to_owned())
        };
        let is_package = plain_name(&own) == plain_name(name);
        Some(is_package && plain_version(&held) == plain_version(version))
    };
    read() == Some(true)
}

fn node(value: &Value) -> Option<Node> {
    let mut rest = value.as_object()?.clone();
    let mut text = |name: &str| rest.remove(name)?.as_str().map(str::to_owned);
    let (name, version) = (text("name")?, text("version")?);
    let source = rest.remove("source")?;
    let of_source = source.as_object()?;
    let is_published = of_source.len() == 1 && of_source.contains_key("registry");
    let mut needs = Vec::new();
    if let Some(list) = rest.remove("dependencies") {
        edges("", &list, &mut needs)?;
    }
    for kind in ["optional-dependencies", "dev-dependencies"] {
        for (group, list) in rest
            .remove(kind)
            .iter()
            .flat_map(Value::as_object)
            .flatten()
        {
            edges(&format!("{kind} {group}"), list, &mut needs)?;
        }
    }
    // A newer uv adds the time of the upload to the files of packages that stay.
    let given = rest.values_mut().flat_map(|value| match value {
        Value::Array(files) => files.iter_mut().collect(),
        one => vec![one],
    });
    for file in given.filter_map(Value::as_object_mut) {
        file.remove("upload-time");
    }
    let wheels = rest.get("wheels").and_then(Value::as_array);
    let files: Vec<&Value> = rest
        .get("sdist")
        .into_iter()
        .chain(wheels.into_iter().flatten())
        .collect();
    let hashes = files
        .iter()
        .map(|file| file.get("hash")?.as_str().map(str::to_owned));
    let hashes: Option<Vec<String>> = hashes.collect();
    let hosts: Option<BTreeSet<String>> = files.iter().map(|file| host(file)).collect();
    let are_named = files.iter().all(|file| is_named(file, &name, &version));
    let are_hashed = hashes.iter().flatten().all(|hash| is_of_python(hash));
    let has_known = rest.keys().all(|name| name == "sdist" || name == "wheels");
    Some(Node {
        name,
        version,
        source: source.to_string(),
        is_published,
        is_known: has_known
            && !files.is_empty()
            && are_named
            && hashes.is_some()
            && are_hashed
            && hosts.is_some(),
        hashes: hashes.unwrap_or_default(),
        hosts: hosts.unwrap_or_default(),
        rest,
        edges: needs,
    })
}

/// What the project says about its needs: only a version behind `specifier` is another one.
fn is_moved(field: &str, old: &Value, new: &Value) -> bool {
    fn same(name: &str, old: &Value, new: &Value) -> bool {
        match (old, new) {
            _ if old == new => true,
            (Value::Object(old), Value::Object(new)) => {
                old.len() == new.len()
                    && old
                        .iter()
                        .all(|(name, was)| new.get(name).is_some_and(|is| same(name, was, is)))
            }
            (Value::Array(old), Value::Array(new)) => {
                old.len() == new.len() && old.iter().zip(new).all(|(was, is)| same("", was, is))
            }
            (Value::String(old), Value::String(new)) => {
                name == "specifier" && rises_in_python(old, new, &SIGNS).is_ok()
            }
            _ => false,
        }
    }
    field == "metadata" && same("", old, new)
}

fn packages(_: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>) -> Done {
    let nodes = |value: &Value| -> Result<Vec<Node>, String> {
        let all = value
            .as_array()
            .and_then(|all| all.iter().map(node).collect());
        all.ok_or_else(|| "has a package in an unknown form".into())
    };
    moved.extend(graph_lock::moves(&nodes(old)?, &nodes(new)?, is_moved)?);
    Ok(())
}

pub(super) fn lock(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let is_known = |file: &Object| file.get("version") == Some(&Value::from(1));
    if !(is_known(old) && is_known(new)) {
        return Err("has a lock version that the program does not know".into());
    }
    // A newer uv writes a higher revision of the same version, which each older one reads.
    let revision = |file: &Object| file.get("revision").map_or(Some(0), Value::as_u64);
    let mut old = old.clone();
    if let (Some(was), Some(is)) = (revision(&old), revision(new))
        && was < is
    {
        old.insert("revision".into(), is.into());
    }
    let mut moved = Vec::new();
    fields("", &old, new, (&["package"], packages), &mut moved)?;
    Ok(moved)
}
