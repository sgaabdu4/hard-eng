use super::{Dependency, collect_deps};
use std::fs;
use std::path::Path;

pub(super) fn dependencies(root: &Path) -> Option<Vec<Dependency>> {
    let is_there = |name| fs::symlink_metadata(root.join(name)).is_ok();
    if !is_there("bun.lock") {
        let is_unknown = is_there("bun.lockb") || is_there("node_modules");
        return (!is_unknown).then(Vec::new);
    }
    let text = String::from_utf8(crate::git::read_project_file(root, "bun.lock")?).ok()?;
    let lock = crate::plain::object(&text).ok()?;
    if !matches!(lock.get("lockfileVersion")?.as_u64()?, 1..=3) {
        return None;
    }
    let mut found = Vec::new();
    for entry in lock.get("packages")?.as_object()?.values() {
        let (id, parts) = entry.as_array()?.split_first()?;
        let (_, source) = id.as_str()?.get(1..)?.split_once('@')?;
        if source.starts_with("workspace:") {
            continue;
        }
        for part in parts {
            let is_read = part.is_string() || part.is_object() && collect_deps(part, &mut found);
            if !is_read {
                return None;
            }
        }
    }
    Some(found)
}
