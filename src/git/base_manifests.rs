//! The manifests of a base, and other files of it, read from one start of Git.

use super::{GITLINK, GitError, fed, next_object, succeeded, tree_records};
use std::fs;
use std::path::Path;

pub fn write_base_manifests(root: &Path, base: &str, into: &Path) -> Result<Vec<String>, GitError> {
    let no_file = (|_: &str| false, |_: &str, _: &[u8]| {});
    write_base_manifests_reading(root, base, into, no_file).map(|(paths, _)| paths)
}

/// Also hands each file of the base that `is_wanted` to `take`, from the same start of Git. `false` when one of them cannot be given, which fails nothing.
pub(crate) fn write_base_manifests_reading(
    root: &Path,
    base: &str,
    into: &Path,
    (is_wanted, mut take): (impl Fn(&str) -> bool, impl FnMut(&str, &[u8])),
) -> Result<(Vec<String>, bool), GitError> {
    let mut paths = Vec::new();
    let mut manifests = Vec::new();
    let mut wanted = Vec::new();
    for (mode, id, path) in tree_records(root, &[base, "--"])? {
        if path.rsplit('/').next() == Some("package.json") || path == crate::project::FILE {
            manifests.push((id.clone(), path.clone()));
        }
        if mode != GITLINK && is_wanted(&path) {
            wanted.push((id, path.clone()));
        }
        paths.push(path);
    }
    let all = manifests.iter().chain(&wanted);
    let ids: Vec<&str> = all.map(|(id, _)| id.as_str()).collect();
    if ids.is_empty() {
        return Ok((paths, true));
    }
    let args = ["cat-file", "--batch"];
    let told = succeeded(&args, fed(root, &args, ids.join("\n") + "\n")?)?;
    let mut rest = told.as_slice();
    for (id, path) in &manifests {
        let blob = next_object(&mut rest, id, "blob")
            .ok_or_else(|| GitError(format!("git cat-file gave no blob for {id}")))?;
        let target = into.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| GitError(error.to_string()))?;
        }
        fs::write(&target, blob).map_err(|error| GitError(error.to_string()))?;
    }
    for (id, path) in wanted {
        let Some(blob) = next_object(&mut rest, &id, "blob") else {
            return Ok((paths, false));
        };
        take(&path, blob);
    }
    Ok((paths, true))
}
