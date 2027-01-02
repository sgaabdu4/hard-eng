//! Searches of the files under a root with `git grep`.

use std::path::Path;

use super::{GitError, git_output, present, split_nul, succeeded};

/// As `paths_with`, for extended expressions without regard to case.
pub(crate) fn paths_matching(root: &Path, expressions: &[&str]) -> Result<Vec<String>, GitError> {
    let found = grep_files(root, &["-E", "-i"], expressions, &["."])?;
    Ok(present(root, found.into_iter()))
}

/// The files of the working tree under `root` that hold one of the words, also new ones that Git does not ignore.
pub(crate) fn files_now_holding(
    root: &Path,
    words: &[&str],
    places: &[&str],
) -> Result<Vec<String>, GitError> {
    grep_files(root, &["-F"], words, places)
}

fn grep_files(
    root: &Path,
    how: &[&str],
    words: &[&str],
    places: &[&str],
) -> Result<Vec<String>, GitError> {
    // The options stand where `files_now_holding` always had -F, so each search starts the same command as before.
    let mut args = vec!["grep", "-l", "-z", "-a"];
    args.extend(how);
    args.extend(["--untracked", "--no-full-name", "--no-color"]);
    args.extend(words.iter().flat_map(|word| ["-e", word]));
    args.push("--");
    args.extend(places);
    let output = git_output(root, &args, None)?;
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(Vec::new());
    }
    split_nul(&succeeded(&args, output)?)
}
