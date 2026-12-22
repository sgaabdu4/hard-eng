use super::{DEPENDENCY_SECTIONS, Dependency, collect_deps, join};
use crate::plain::Object;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

#[derive(Default)]
pub(super) struct Lock {
    pub stated: Vec<Dependency>,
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
        Some(join(first, "package.json"))
    }
}

fn filled<'a>(manifest: &'a Value, section: &str) -> Option<&'a Object> {
    let table = manifest.get(section)?.as_object()?;
    (!table.is_empty()).then_some(table)
}

pub(super) fn lock(root: &Path) -> Option<Lock> {
    let is_there = |name| fs::symlink_metadata(root.join(name)).is_ok();
    if !is_there("bun.lock") {
        let is_unknown = is_there("bun.lockb") || is_there("node_modules");
        return (!is_unknown).then(Lock::default);
    }
    let text = String::from_utf8(crate::git::read_project_file(root, "bun.lock")?).ok()?;
    let lock = crate::plain::object(&text).ok()?;
    if !matches!(lock.get("lockfileVersion")?.as_u64()?, 1..=3) {
        return None;
    }
    let workspaces = Some(lock.get("workspaces")?.as_object()?.clone());
    let mut stated = Vec::new();
    for entry in lock.get("packages")?.as_object()?.values() {
        let (id, parts) = entry.as_array()?.split_first()?;
        let (_, source) = id.as_str()?.get(1..)?.split_once('@')?;
        if source.starts_with("workspace:") {
            continue;
        }
        for part in parts {
            let is_read = part.is_string() || part.is_object() && collect_deps(part, &mut stated);
            if !is_read {
                return None;
            }
        }
    }
    Some(Lock { stated, workspaces })
}
