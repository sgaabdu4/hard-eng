//! Whether a branch stands on another one in a stack, for its push and for a request into the branch below.

use crate::git::{self, MergeBaseError};
use crate::own_git;
use std::path::Path;

/// Whether `commit` holds `older`.
pub(crate) fn holds(root: &Path, commit: &str, older: &str) -> Result<bool, String> {
    match git::merge_base(root, older, commit) {
        Ok(one) => Ok(one == older),
        Err(MergeBaseError::Git(error)) => Err(error.0),
        Err(_) => Ok(false),
    }
}

/// Whether `commit` stands on work of the branch below at `below` that no tip of `landed` holds: a shared commit of its
/// own, or a commit that is the same change as one of that branch, as after the branch below was rebased.
pub(crate) fn stands_on(
    root: &Path,
    commit: &str,
    below: &str,
    landed: &[&str],
) -> Result<bool, String> {
    let shared = match git::merge_base(root, commit, below) {
        Ok(shared) => Some(shared),
        Err(MergeBaseError::Git(error)) => return Err(error.0),
        Err(_) => None,
    };
    if let Some(shared) = &shared {
        let mut is_landed = false;
        for tip in landed {
            is_landed |= holds(root, tip, shared)?;
        }
        if !is_landed {
            return Ok(true);
        }
    }
    let both = format!("{below}...{commit}");
    let not: Vec<String> = landed.iter().map(|tip| format!("^{tip}")).collect();
    let mut args = vec![
        "rev-list",
        "--cherry-mark",
        "--no-merges",
        "--end-of-options",
        &both,
    ];
    args.extend(not.iter().map(String::as_str));
    args.push("--");
    let listed = own_git::told(root, &args)?;
    Ok(listed
        .split(|byte| *byte == b'\n')
        .any(|line| line.first() == Some(&b'=')))
}
