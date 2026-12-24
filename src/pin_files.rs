//! The files that belong to `install` in a project with a lock file. A changed one can switch
//! each check off, so a change of them is compared with what `install` writes.

use crate::git::{self, Change};
use crate::install::pin::{self, FILES, LOCK, PROGRAM};
use crate::work::CheckError;
use std::path::Path;

pub(crate) const RULE: &str = "pinned-program-files";

pub(crate) fn is_one(path: &str) -> bool {
    FILES.contains(&path)
}

/// The changed files that are not as `install` of this program writes them, each with the reason.
/// A new lock file asks for all of them.
pub(crate) fn strange(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Vec<(String, String)>, CheckError> {
    let is_changed = |name: &str| changes.iter().any(|change| change.path == name);
    // A run over a whole commit judges the project, and not the version that it names.
    if base == git::EMPTY_TREE || !FILES.into_iter().any(is_changed) {
        return Ok(Vec::new());
    }
    let mut found = pin::strange(root);
    found.retain(|(name, _)| is_changed(LOCK) || is_changed(name));
    let is_told = found.iter().any(|(name, _)| name == PROGRAM);
    if !is_told
        && is_changed(PROGRAM)
        && let Some(why) = pin::without_execute_bit(root)?
    {
        found.push((PROGRAM.to_owned(), why));
    }
    Ok(found)
}
