//! What one start of Git of this run has read already, so that no other start asks for it again.

use crate::forms;
use crate::git::{self, GitError};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// The values of one kind that were read in one folder.
struct Seen<T>(Mutex<Vec<(PathBuf, String, T)>>);

impl<T: Clone> Seen<T> {
    const fn new() -> Seen<T> {
        Seen(Mutex::new(Vec::new()))
    }

    fn keep(&self, root: &Path, of: &str, value: T) {
        if let Ok(root) = root.canonicalize() {
            let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            seen.push((root, of.to_owned(), value));
        }
    }

    fn find(&self, root: &Path, of: &str) -> Option<T> {
        let root = root.canonicalize().ok()?;
        let seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        seen.iter()
            .rfind(|(folder, kept, _)| *folder == root && kept == of)
            .map(|(.., value)| value.clone())
    }
}

/// A commit never changes, so its files are kept under its id.
static FILES: Seen<Vec<String>> = Seen::new();

/// `paths`: each file that `commit` holds under `root`.
pub(crate) fn keep_files(root: &Path, commit: &str, paths: &[String]) {
    if forms::is_object_id(commit) {
        FILES.keep(root, commit, paths.to_vec());
    }
}

pub(crate) fn files(root: &Path, commit: &str) -> Result<Vec<String>, GitError> {
    let kept = FILES.find(root, commit);
    kept.map_or_else(|| git::files_at(root, commit, "."), Ok)
}

/// The refs of the remotes, each with its commit and, for a name of another ref, that ref.
pub(crate) type Refs = BTreeMap<String, (String, String)>;

static REFS: Seen<Refs> = Seen::new();

pub(crate) fn keep_refs(root: &Path, refs: Refs) {
    REFS.keep(root, "", refs);
}

pub(crate) fn refs(root: &Path) -> Option<Refs> {
    REFS.find(root, "")
}

/// The folder of `root` in its repository, as `git rev-parse --show-prefix` prints it. The top of the repository is known already.
pub(crate) fn folder(root: &Path) -> Result<String, GitError> {
    let top = git::repository(root)?;
    let here = root.canonicalize().ok();
    let inner = here
        .as_ref()
        .and_then(|here| here.strip_prefix(&top).ok())
        .and_then(Path::to_str);
    match inner {
        Some("") => Ok(String::new()),
        Some(inner) => Ok(format!("{inner}/")),
        None => git::prefix(root),
    }
}
