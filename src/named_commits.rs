//! The commits that a criteria file or the text of a request names.

use crate::git;
use crate::project::{FILE, named_base};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

/// Each name as the file writes it.
#[derive(Default)]
pub(crate) struct Named {
    /// This clone knows the commit, and neither the head nor a base holds it, as after a rebase, a squash or an amend.
    pub(crate) lost: Vec<String>,
    /// Only the head holds the commit.
    pub(crate) own: Vec<String>,
}

/// `base` is the commit that the person asked for. A name that a landed copy of the file already holds is not judged:
/// the change did not write it.
pub(crate) fn read(root: &Path, base: &str, head: &str, file: &str, text: &str) -> Named {
    let mut named = Named::default();
    let known = known(root, names(text));
    if known.is_empty() {
        return named;
    }
    let bases = bases(root, base);
    let mut open = known;
    open.retain(|(commit, _)| !bases.iter().any(|tip| holds(root, tip, commit)));
    if open.is_empty() {
        return named;
    }
    let landed = landed_names(root, &bases, head, file);
    for (commit, name) in open {
        if landed.contains(&name) {
            continue;
        }
        if holds(root, head, &commit) {
            named.own.push(name);
        } else {
            named.lost.push(name);
        }
    }
    named
}

/// `base`, and the newest commits of the default branch and of the base branch that the project names there.
fn bases(root: &Path, base: &str) -> Vec<String> {
    let project = text_at(root, base, FILE).and_then(|text| named_base(&text));
    let default = git::origin_default(root).ok().flatten();
    let branches = default.into_iter().chain(project);
    let tips = branches.map(|branch| format!("refs/remotes/origin/{branch}"));
    std::iter::once(base.to_owned())
        .chain(tips)
        .filter_map(|tip| git::resolve(root, &tip).ok())
        .collect()
}

/// The names in the copies of the file that the head took over from a base.
fn landed_names(root: &Path, bases: &[String], head: &str, file: &str) -> BTreeSet<String> {
    let name = git::name_of(file).unwrap_or_default();
    bases
        .iter()
        .filter_map(|tip| git::merge_base(root, tip, head).ok())
        .filter_map(|shared| text_at(root, &shared, &name))
        .flat_map(|text| names(&text))
        .collect()
}

fn text_at(root: &Path, commit: &str, name: &str) -> Option<String> {
    let bytes = git::file_at(root, commit, name).ok()??;
    String::from_utf8(bytes).ok()
}

fn holds(root: &Path, tip: &str, commit: &str) -> bool {
    git::merge_base(root, commit, tip).is_ok_and(|shared| shared == commit)
}

/// The names that a commit of this clone starts with, each behind that commit. A branch or a tag of this name is none.
fn known(root: &Path, names: BTreeSet<String>) -> Vec<(String, String)> {
    let asked: Vec<&str> = names.iter().map(String::as_str).collect();
    let commits = git::commits_named(root, &asked).unwrap_or_default();
    let found = commits.into_iter().zip(names);
    found
        .filter_map(|(commit, name)| Some((commit?, name)))
        .filter(|(commit, name)| commit.starts_with(&name.to_ascii_lowercase()))
        .collect()
}

/// The names in a text whose commit this clone knows, and no branch, no tag and no HEAD reaches it.
pub(crate) fn unheld(root: &Path, text: &str) -> BTreeSet<String> {
    let known = known(root, ids(text).collect());
    let commits: Vec<&str> = known.iter().map(|(commit, _)| commit.as_str()).collect();
    let lost = git::unreached(root, &commits, &["--all"]).unwrap_or_default();
    let is_lost = |(commit, _): &&(String, String)| lost.contains(&commit.as_str());
    let named = known.iter().filter(is_lost);
    named.map(|(_, name)| name.clone()).collect()
}

fn names(text: &str) -> BTreeSet<String> {
    let mut values = vec![serde_json::from_str(text).unwrap_or_default()];
    let mut found = BTreeSet::new();
    while let Some(value) = values.pop() {
        match value {
            Value::String(text) => found.extend(ids(&text)),
            Value::Array(more) => values.extend(more),
            Value::Object(more) => values.extend(more.into_iter().map(|(_, one)| one)),
            _ => {}
        }
    }
    found
}

fn ids(text: &str) -> impl Iterator<Item = String> {
    let words = text.split(|c: char| !c.is_ascii_alphanumeric());
    words.filter(|word| is_name(word)).map(str::to_owned)
}

/// At least the seven digits that Git shows, with a letter: a plain number is a count or a date.
fn is_name(word: &str) -> bool {
    (7..=64).contains(&word.len())
        && word.bytes().all(|byte| byte.is_ascii_hexdigit())
        && word.bytes().any(|byte| byte.is_ascii_alphabetic())
}
