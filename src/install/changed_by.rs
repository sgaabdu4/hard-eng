//! Who changed a file that install refuses, so that the refusal can be followed. It runs on a
//! refusal alone, and it names only what Git shows.

use super::InstallError;
use crate::git;
use crate::hook;
use crate::own_git;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// `error` with the commit that changed the file last, or with the word that the change is in none.
/// `is_refused` says if install refuses a text of the file too.
pub(super) fn told(
    root: &Path,
    name: &str,
    text: &str,
    is_refused: &dyn Fn(&str) -> bool,
    error: InstallError,
) -> InstallError {
    match story(root, name, text, is_refused) {
        Some(story) => InstallError {
            reason: format!("{} {story}", error.reason),
            ..error
        },
        None => error,
    }
}

/// `None` where there is no repository, or where Git cannot be asked.
fn story(root: &Path, name: &str, text: &str, is_refused: &dyn Fn(&str) -> bool) -> Option<String> {
    git::repository(root).ok()?;
    let held = match git::resolve(root, "HEAD") {
        Ok(_) => git::file_at(root, "HEAD", name).ok()?,
        Err(_) => None,
    };
    // A checkout can give each line another end than Git holds.
    let plain = |text: &str| text.replace("\r\n", "\n");
    let held = held.and_then(|held| String::from_utf8(held).ok());
    let held = held.filter(|held| plain(held) == plain(text) || is_refused(held));
    let Some(held) = held else {
        return Some("That change is not in a commit.".into());
    };
    let args = [
        "log",
        "-1",
        "--no-show-signature",
        "--format=%H %h %cs",
        "HEAD",
        "--",
        name,
    ];
    let said = String::from_utf8(own_git::told(root, &args).ok()?).ok()?;
    let mut words = said.split_whitespace();
    let (commit, short, day) = (words.next()?, words.next()?, words.next()?);
    // The first commit of a shallow history seems to add each file.
    if is_cut(root, commit)? {
        return Some("The history of this shallow clone does not reach the commit that changed it: `git fetch --unshallow` brings that history.".into());
    }
    let mut story = format!("The commit that changed {name} last is {short} of {day}.");
    if let Some(base) = base_with(root, commit) {
        story += &format!(" It is on the base branch `{base}` already.");
    }
    if plain(&held) != plain(text) {
        story += &format!(" {name} has changes after it that are not in a commit.");
    }
    Some(story)
}

/// Whether the history of this clone ends at the commit. `None` where that cannot be read.
fn is_cut(root: &Path, commit: &str) -> Option<bool> {
    match fs::read_to_string(git::common_dir(root).ok()?.join("shallow")) {
        Ok(cut) => Some(cut.lines().any(|line| line == commit)),
        Err(error) if error.kind() == ErrorKind::NotFound => Some(false),
        Err(_) => None,
    }
}

/// The base branch, when the remote's one is known here and holds the commit.
fn base_with(root: &Path, commit: &str) -> Option<String> {
    let base = hook::base_branch(root).ok()??;
    let there = git::resolve(root, &format!("refs/remotes/origin/{base}")).ok()?;
    (git::merge_base(root, commit, &there).ok()? == commit).then_some(base)
}
