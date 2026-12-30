use super::{GitError, UNNAMED, git, git_command, utf8, written_id};
use std::collections::BTreeMap;
use std::path::Path;

/// A commit of a tree that no name points to. The same words give the same commit every time.
pub(crate) fn unnamed_commit(
    root: &Path,
    tree: &str,
    parent: Option<&str>,
) -> Result<String, GitError> {
    unnamed_commit_with(root, tree, parent, "hard-eng batch")
}

pub(crate) fn unnamed_commit_with(
    root: &Path,
    tree: &str,
    parent: Option<&str>,
    words: &str,
) -> Result<String, GitError> {
    let mut command = git_command(root)?;
    for side in ["AUTHOR", "COMMITTER"] {
        command
            .env(format!("GIT_{side}_NAME"), "hard-eng")
            .env(format!("GIT_{side}_EMAIL"), UNNAMED)
            .env(format!("GIT_{side}_DATE"), "@0 +0000");
    }
    let mut args = vec!["commit-tree", tree, "-m", words];
    args.extend(parent.iter().flat_map(|parent| ["-p", *parent]));
    written_id(command, &args)
}

/// The words of those commits that `unnamed_commit_with` made.
pub(crate) fn unnamed_words(
    root: &Path,
    commits: &[&str],
) -> Result<BTreeMap<String, String>, GitError> {
    if commits.is_empty() {
        return Ok(BTreeMap::new());
    }
    let args = ["log", "-z", "--no-walk=unsorted", "--format=%H%n%ae%n%B"];
    let out = git(root, &[&args, commits, &["--"]].concat(), None)?;
    // The message of any other commit can hold any byte.
    let rows = out
        .split(|byte| *byte == 0)
        .filter_map(|row| std::str::from_utf8(row).ok());
    let words = rows.filter_map(|row| {
        let (commit, rest) = row.split_once('\n')?;
        let (email, words) = rest.split_once('\n')?;
        (email == UNNAMED).then(|| (commit.to_owned(), words.trim_end().to_owned()))
    });
    Ok(words.collect())
}

/// The branches here, and those known of a remote, that hold the commit.
pub(crate) fn branches_with(root: &Path, commit: &str) -> Result<Vec<String>, GitError> {
    let holds = format!("--contains={commit}");
    let args = [
        "for-each-ref",
        "--format=%(refname)",
        &holds,
        "refs/heads/",
        "refs/remotes/",
    ];
    let names = git(root, &args, None)?;
    Ok(utf8(&names)?.lines().map(str::to_owned).collect())
}
