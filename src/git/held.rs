//! What this worktree held at a time, and what is not committed yet.

use super::{GitError, git, utf8};
use std::path::Path;

/// The last commit that was made in this worktree from this second on. One that a pull or a switch brought is none.
pub(crate) fn commit_since(root: &Path, second: u64) -> Result<Option<String>, GitError> {
    let since = format!("--since=@{second}");
    let args = [
        "log",
        "--walk-reflogs",
        "--grep-reflog=^commit",
        "--max-count=1",
        "--format=%H",
        &since,
        "HEAD",
    ];
    let out = git(root, &args, None)?;
    let commit = utf8(&out)?.trim();
    Ok((!commit.is_empty()).then(|| commit.to_owned()))
}

/// The id that Git gives the file as it is now.
pub(crate) fn file_id(root: &Path, path: &str) -> Result<String, GitError> {
    let id = git(root, &["hash-object", "--", path], None)?;
    Ok(utf8(&id)?.trim().to_owned())
}

pub(crate) enum HeldFile {
    /// The file as it was, or a later form of it.
    Same,
    Other,
    Nothing,
}

/// What the commit that was checked out here at `second` held at `path`, from the top of the repository, beside the state `blob`. None when Git keeps no record of that second.
pub(crate) fn held_at(
    root: &Path,
    path: &str,
    blob: &str,
    second: u64,
) -> Result<Option<HeldFile>, GitError> {
    let until = format!("--until=@{second}");
    let args = [
        "log",
        "--walk-reflogs",
        "--max-count=1",
        "--format=%H",
        &until,
        "HEAD",
    ];
    let commit = git(root, &args, None)?;
    let commit = utf8(&commit)?.trim();
    if commit.is_empty() {
        return Ok(None);
    }
    let listed = git(root, &["ls-tree", "--full-tree", commit, "--", path], None)?;
    let Some(entry) = utf8(&listed)?.split_whitespace().nth(2) else {
        return Ok(Some(HeldFile::Nothing));
    };
    if entry == blob {
        return Ok(Some(HeldFile::Same));
    }
    let find = format!("--find-object={blob}");
    let path = format!(":(top,literal){path}");
    let args = [
        "log",
        "--max-count=1",
        "--format=%H",
        &find,
        commit,
        "--",
        &path,
    ];
    // A state that was never committed is no object of Git.
    let is_older = git(root, &args, None).is_ok_and(|found| !found.is_empty());
    Ok(Some(if is_older {
        HeldFile::Same
    } else {
        HeldFile::Other
    }))
}

/// If no file that Git knows differs from the last commit.
pub(crate) fn has_no_edit(root: &Path) -> Result<bool, GitError> {
    let args = ["status", "--porcelain", "--untracked-files=no"];
    Ok(git(root, &args, None)?.is_empty())
}

/// If the branch on `origin` has all that `head` brings, also as other commits, as after a squash: a join of both gives it nothing new.
pub(crate) fn has_landed(root: &Path, branch: &str, head: &str) -> Result<bool, GitError> {
    let onto = super::resolve(root, &format!("refs/remotes/origin/{branch}"))?;
    let joined = git(root, &["merge-tree", "--write-tree", &onto, head], None)?;
    Ok(utf8(&joined)?.trim() == super::tree_of(root, &onto)?)
}
