//! Whether the resolved packages are those of `pubspec.lock`.

use super::CONFIG;
use super::packages::{List, there, yaml};
use crate::git;
use std::path::{Path, PathBuf};
use yaml_serde::Value;

const LOCK: &str = "pubspec.lock";

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}

/// A hosted package lies in a folder with its version, and one from Git in a folder with its commit.
fn is_at(place: &Path, name: &str, entry: &Value) -> Option<bool> {
    let version = text(entry, "version")?;
    let mut parts = place.iter().filter_map(|part| part.to_str());
    Some(match text(entry, "source")? {
        "hosted" => parts.next_back() == Some(&format!("{name}-{version}")),
        "git" => {
            let commit = text(entry.get("description")?, "resolved-ref")?;
            parts.any(|part| part.ends_with(commit))
        }
        _ => true,
    })
}

/// The app itself, a member of its workspace and a package that Flutter makes are in no lock.
fn is_own(place: &Path, app: &Path) -> bool {
    let is_member = || {
        let spec = yaml(&place.join("pubspec.yaml"));
        spec.is_ok_and(|spec| text(&spec, "resolution") == Some("workspace"))
    };
    place == app || place.starts_with(app.join(".dart_tool")) || is_member()
}

/// The name and the folder of each package outside the repository that is resolved in `app`.
pub(crate) fn outside_packages(app: &Path) -> Vec<(String, PathBuf)> {
    let Ok(top) = git::repository(app) else {
        return Vec::new();
    };
    let list = List::read(app, &top).ok();
    let folders = list.map(|list| list.folders).unwrap_or_default();
    let is_outside = |(_, folder): &(String, PathBuf)| {
        folder
            .canonicalize()
            .is_ok_and(|real| !real.starts_with(&top))
    };
    folders.into_iter().filter(is_outside).collect()
}

/// The first difference between the lock in the folder `app` and the packages that are resolved there.
pub(crate) fn unlike_lock(app: &Path) -> Option<String> {
    let path = app.join(LOCK);
    if !there(&path) || !there(&app.join(CONFIG)) {
        return None;
    }
    let list = match git::repository(app) {
        Ok(top) => List::read(app, &top),
        Err(why) => return Some(why.0),
    };
    let list = match list {
        Ok(list) => list,
        Err(why) => return Some(why),
    };
    let unread = || Some(format!("{LOCK} cannot be read"));
    let Ok(lock) = yaml(&path) else {
        return unread();
    };
    let locked = match lock.get("packages") {
        Some(Value::Mapping(locked)) => locked,
        _ => return unread(),
    };
    for (name, entry) in locked {
        let Some(name) = name.as_str() else {
            return unread();
        };
        let is_resolved = match list.folders.get(name) {
            Some(place) => is_at(place, name, entry),
            None => Some(false),
        };
        match is_resolved {
            Some(true) => {}
            Some(false) => {
                let version = text(entry, "version").unwrap_or_default();
                return Some(format!(
                    "{LOCK} names {name} {version}, which is not resolved"
                ));
            }
            None => return unread(),
        }
    }
    let mut extra = list.folders.iter();
    extra
        .find(|(name, place)| !locked.contains_key(name.as_str()) && !is_own(place, app))
        .map(|(name, _)| format!("{name} is resolved, but {LOCK} does not name it"))
}
