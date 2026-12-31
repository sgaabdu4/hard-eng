//! Whether a branch stands on another one in a stack, for its push and for a request into the branch below.

use crate::git::{self, MergeBaseError, ObjectGit, TreeJoin};
use std::path::Path;

/// Whether `commit` holds `older`.
pub(crate) fn holds(root: &Path, commit: &str, older: &str) -> Result<bool, String> {
    match git::merge_base(root, older, commit) {
        Ok(one) => Ok(one == older),
        Err(MergeBaseError::Git(error)) => Err(error.0),
        Err(_) => Ok(false),
    }
}

/// Whether `commit` shares with the branch below at `below` a commit that no tip of `landed` holds.
pub(crate) fn stands_on(
    root: &Path,
    commit: &str,
    below: &str,
    landed: &[&str],
) -> Result<bool, String> {
    let shared = match git::merge_base(root, commit, below) {
        Ok(shared) => shared,
        Err(MergeBaseError::Git(error)) => return Err(error.0),
        Err(_) => return Ok(false),
    };
    for tip in landed {
        if holds(root, tip, &shared)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether the base branch at `landed` holds every change of the branch below at `below`, as after it landed by a
/// squash: a merge of the two gives the tree of the base branch. A rebase onto a newer base leaves its changes out.
pub(crate) fn has_landed(root: &Path, below: &str, landed: &str) -> Result<bool, String> {
    let error = |error: git::GitError| error.0;
    let objects = ObjectGit::open(root).map_err(error)?;
    let empty = git::empty_tree(root).map_err(error)?;
    match objects
        .join_parents(&empty, [landed, below])
        .map_err(error)?
    {
        TreeJoin::Tree(tree) => Ok(tree == git::tree_of(root, landed).map_err(error)?),
        TreeJoin::Conflict => Ok(false),
    }
}
