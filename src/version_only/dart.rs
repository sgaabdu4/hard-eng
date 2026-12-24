use super::hash::is_sha256;
use super::number::{SIGNS, climbs};
use super::tables::{Moved, fields, specs};
use crate::plain::Object;
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) fn spec(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let tables: &[&str] = &["dependencies", "dev_dependencies", "dependency_overrides"];
    let mut moved = Vec::new();
    let read = |place: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>| {
        specs(place, old, new, &SIGNS, moved)
    };
    fields("", old, new, (tables, read), &mut moved)?;
    Ok(moved)
}

struct Hosted<'a> {
    version: &'a str,
    hash: &'a str,
    /// Everything else.
    rest: (&'a Value, &'a Value, &'a Value),
}

fn hosted(entry: &Value) -> Option<Hosted<'_>> {
    let entry = entry.as_object()?;
    let described = entry.get("description")?.as_object()?;
    let has_only = |table: &Object, names: &[&str]| {
        table.len() == names.len() && names.iter().all(|name| table.contains_key(*name))
    };
    let is_known = has_only(entry, &["dependency", "description", "source", "version"])
        && has_only(described, &["name", "sha256", "url"])
        && entry.get("source")? == "hosted";
    let hash = described.get("sha256")?.as_str()?;
    (is_known && is_sha256(hash)).then_some(Hosted {
        version: entry.get("version")?.as_str()?,
        hash,
        rest: (
            entry.get("dependency")?,
            described.get("name")?,
            described.get("url")?,
        ),
    })
}

fn entries(_: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>) -> Result<(), String> {
    let (Some(old), Some(new)) = (old.as_object(), new.as_object()) else {
        return Err("has an unknown form of packages".into());
    };
    let hashes: BTreeSet<&str> = old
        .values()
        .filter_map(|entry| Some(hosted(entry)?.hash))
        .collect();
    let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    for name in names {
        let (was, is) = match (old.get(name), new.get(name)) {
            (Some(was), Some(is)) => (was, is),
            (None, _) => {
                return Err(format!(
                    "adds {name}, and this lock does not say which package needs it"
                ));
            }
            (_, None) => {
                return Err(format!(
                    "removes {name}, and this lock does not say which package needed it"
                ));
            }
        };
        if was == is {
            continue;
        }
        let (Some(was), Some(is)) = (hosted(was), hosted(is)) else {
            return Err(format!(
                "changes {name}, which is no hosted package in the known form"
            ));
        };
        if was.rest != is.rest {
            return Err(format!(
                "changes more than the version and the hash of {name}"
            ));
        }
        if was.version == is.version {
            return Err(format!("changes the hash of {name}, and its version stays"));
        }
        climbs(was.version, is.version).map_err(|why| format!("{name} {why}"))?;
        if was.hash == is.hash {
            return Err(format!("moves the version of {name}, and its hash stays"));
        }
        if hashes.contains(is.hash) {
            return Err(format!("gives {name} the hash of another package"));
        }
        moved.push((name.clone(), was.version.into(), is.version.into()));
    }
    Ok(())
}

pub(super) fn lock(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let mut moved = Vec::new();
    fields("", old, new, (&["packages"], entries), &mut moved)?;
    Ok(moved)
}
