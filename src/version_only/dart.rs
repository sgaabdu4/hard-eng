use super::hash::is_sha256;
use super::number::{SIGNS, Version, climbs, split as split_sign};
use super::tables::{Moved, fields, objects, specs};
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

/// A package that only another one needs, the one kind that can come or go with a move.
fn indirect<'a>(entry: &'a Value, name: &str) -> Option<Hosted<'a>> {
    hosted(entry).filter(|it| it.rest.0 == "transitive" && it.rest.1 == name)
}

/// pub itself refuses a lock that has a package too many or too few, in the check of each Dart job.
fn entries(
    is_of_sdk: bool,
    old: &Value,
    new: &Value,
    moved: &mut Vec<Moved>,
) -> Result<(), String> {
    let (Some(old), Some(new)) = (old.as_object(), new.as_object()) else {
        return Err("has an unknown form of packages".into());
    };
    let before = || old.values().filter_map(hosted);
    let hashes: BTreeSet<&str> = before().map(|one| one.hash).collect();
    let addresses: Vec<&Value> = before().map(|one| one.rest.2).collect();
    let (mut does_move, mut came_or_went) = (false, None);
    let names: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    for name in names {
        let (was, is) = match (old.get(name), new.get(name)) {
            (Some(was), Some(is)) => (was, is),
            (None, is) => {
                let Some(is) = is.and_then(|is| indirect(is, name)) else {
                    return Err(format!(
                        "adds {name}, and only a hosted package that another one needs can come with a move"
                    ));
                };
                if !addresses.contains(&is.rest.2) {
                    return Err(format!("takes {name} from another address than before"));
                }
                if hashes.contains(is.hash) {
                    return Err(format!("gives {name} the hash of another package"));
                }
                came_or_went.get_or_insert(("adds", name));
                moved.push((name.clone(), String::new(), is.version.into()));
                continue;
            }
            (Some(was), None) => {
                let was = hosted(was).filter(|was| was.rest.0 == "transitive");
                let Some(was) = was else {
                    return Err(format!(
                        "removes {name}, and only a hosted package that another one needed can go with a move"
                    ));
                };
                came_or_went.get_or_insert(("removes", name));
                moved.push((name.clone(), was.version.into(), String::new()));
                continue;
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
        does_move = true;
        moved.push((name.clone(), was.version.into(), is.version.into()));
    }
    match came_or_went {
        Some((what, name)) if !does_move && !is_of_sdk => {
            Err(format!("{what} {name}, and no package moves"))
        }
        _ => Ok(()),
    }
}

pub(super) fn lock(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let read =
        |_: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>| entries(false, old, new, moved);
    let mut moved = Vec::new();
    fields("", old, new, (&["packages"], read), &mut moved)?;
    Ok(moved)
}

/// The ranges of the SDKs that the packages of the lock need, such as `>=3.10.0 <4.0.0`.
fn sdks(place: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>) -> Result<(), String> {
    let (old, new) = objects(place, old, new)?;
    if !old.keys().eq(new.keys()) {
        return Err(format!("{place} names another SDK"));
    }
    for ((name, was), is) in old.iter().zip(new.values()) {
        if was == is {
            continue;
        }
        let (Some(was), Some(is)) = (was.as_str(), is.as_str()) else {
            return Err(format!("{name} in {place} changes its form"));
        };
        // Dart writes `>=3.10.0-0 <4.0.0`, and only the lower bound moves.
        let parts = |range: &str| {
            let (low, rest) = range.split_once(' ').unwrap_or((range, ""));
            let (sign, low) = split_sign(low, &[">="]);
            (sign == ">=").then_some((Version::read(low)?, rest.to_owned()))
        };
        let rises = parts(was)
            .zip(parts(is))
            .is_some_and(|((low, rest), (new, more))| new > low && rest == more);
        if !rises {
            return Err(format!(
                "{name} in {place} changes from {was} to {is}, which is more than a higher lowest version"
            ));
        }
        moved.push((format!("{name} ({place})"), was.into(), is.into()));
    }
    Ok(())
}

/// As `lock`, beside a move of the SDK, which can raise the lowest SDK that the packages need.
pub(super) fn lock_of_sdk(old: &Object, new: &Object) -> Result<Vec<Moved>, String> {
    let read = |place: &str, old: &Value, new: &Value, moved: &mut Vec<Moved>| {
        if place == "sdks" {
            sdks(place, old, new, moved)
        } else {
            entries(true, old, new, moved)
        }
    };
    let mut moved = Vec::new();
    fields("", old, new, (&["packages", "sdks"], read), &mut moved)?;
    Ok(moved)
}
