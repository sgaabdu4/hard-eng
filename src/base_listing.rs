//! The files of a commit that one start of Git has listed already. A commit never changes.

use crate::forms;
use crate::git::{self, GitError};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

static SEEN: Mutex<Vec<(PathBuf, String, Vec<String>)>> = Mutex::new(Vec::new());

/// `paths`: each file that `commit` holds under `root`.
pub(crate) fn remember(root: &Path, commit: &str, paths: &[String]) {
    let Ok(root) = root.canonicalize() else {
        return;
    };
    if forms::is_object_id(commit) {
        let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
        seen.push((root, commit.to_owned(), paths.to_vec()));
    }
}

pub(crate) fn files(root: &Path, commit: &str) -> Result<Vec<String>, GitError> {
    let canonical = root.canonicalize().ok();
    let known = {
        let seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
        seen.iter()
            .find(|(folder, id, _)| Some(folder) == canonical.as_ref() && id == commit)
            .map(|(.., paths)| paths.clone())
    };
    known.map_or_else(|| git::files_at(root, commit, "."), Ok)
}
