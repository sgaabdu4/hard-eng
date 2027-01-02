use super::{DEPENDENCY_SECTIONS, Dependency, collect_deps, optional_peers};
use crate::plain::Object;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

#[derive(Default)]
pub(super) struct Lock {
    pub stated: Vec<Dependency>,
    pub placed: Vec<Dependency>,
    workspaces: Option<Object>,
}

impl Lock {
    pub fn differs<'a>(&'a self, manifests: &[(&'a str, &Value)]) -> Option<String> {
        let held = self.workspaces.as_ref()?;
        let there: BTreeSet<&str> = manifests.iter().map(|(dir, _)| *dir).collect();
        let gone = held.keys().map(String::as_str);
        let gone = gone.filter(|dir| !there.contains(dir));
        let changed = manifests.iter().filter(|(dir, manifest)| {
            held.get(*dir).is_none_or(|lock| {
                !dir.is_empty() && lock.get("name") != manifest.get("name")
                    || DEPENDENCY_SECTIONS
                        .into_iter()
                        .any(|section| filled(lock, section) != filled(manifest, section))
            })
        });
        let first = changed.map(|(dir, _)| *dir).chain(gone).next()?;
        Some(first.to_owned())
    }
}

fn filled(manifest: &Value, section: &str) -> Object {
    let table = manifest.get(section).and_then(Value::as_object);
    let mut found = table.cloned().unwrap_or_default();
    if section == "peerDependencies" {
        found.extend(optional_peers(manifest).map(|name| (name.clone(), json!("*"))));
    }
    found
}

pub(super) fn lock(root: &Path) -> Option<Lock> {
    let is_there = |name| fs::symlink_metadata(root.join(name)).is_ok();
    if !is_there("bun.lock") {
        let is_unknown = is_there("bun.lockb") || is_there("node_modules");
        return (!is_unknown).then(Lock::default);
    }
    of_text(&crate::git::project_text(root, "bun.lock")?)
}

pub(super) fn of_text(text: &str) -> Option<Lock> {
    let lock = crate::plain::object(text).ok()?;
    if !matches!(lock.get("lockfileVersion")?.as_u64()?, 1..=3) {
        return None;
    }
    let workspaces = Some(lock.get("workspaces")?.as_object()?.clone());
    let (mut stated, mut placed) = (Vec::new(), Vec::new());
    for entry in lock.get("packages")?.as_object()?.values() {
        let (id, parts) = entry.as_array()?.split_first()?;
        let id = id.as_str()?;
        let (_, source) = id.get(1..)?.split_once('@')?;
        if source.starts_with("workspace:") {
            continue;
        }
        placed.push(Dependency {
            name: id.to_owned(),
            spec: source.replacen("root:", "file:.", 1),
        });
        for part in parts {
            let is_read = part.is_string() || part.is_object() && collect_deps(part, &mut stated);
            if !is_read {
                return None;
            }
        }
    }
    Some(Lock {
        stated,
        placed,
        workspaces,
    })
}
