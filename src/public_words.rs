//! Whether a text may stand in public. A list of names can never name each private one, so it is turned round: only the words of a public list may leave.

use crate::git::{self, GitError};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Words about programs, their checks and their speed. None is about a business, a person or a place.
const PUBLIC: &str = include_str!("../text/public_words.txt");
/// A key of 40 random signs needs two reports of this length.
const MOST_WORDS: usize = 12;
/// Mail hosts of everybody. Any other one can name a company.
const MAIL_HOSTS: [&str; 6] = [
    "gmail.com",
    "hotmail.com",
    "icloud.com",
    "outlook.com",
    "proton.me",
    "users.noreply.github.com",
];
const MOST_PEOPLE: &str = "--max-count=2000";
/// A shorter part of a name is an ordinary word too often, and one that is none is not in the list.
const SHORTEST: usize = 4;

/// `StaffList2` gives `staff`, `list` and `2`.
fn parts(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut last = ' ';
    for c in text.chars() {
        let is_new = !last.is_alphanumeric()
            || last.is_numeric() != c.is_numeric()
            || last.is_lowercase() && c.is_uppercase();
        if c.is_alphanumeric() {
            if is_new {
                found.push(String::new());
            }
            if let Some(part) = found.last_mut() {
                part.extend(c.to_lowercase());
            }
        }
        last = c;
    }
    found
}

/// The name that a package gives itself.
fn package(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    text.lines().take(60).find_map(|line| {
        let (field, value) = line.split_once([':', '='])?;
        let is_name = field.trim().trim_matches('"') == "name";
        is_name.then(|| value.to_owned())
    })
}

/// What this project is called, which can be a public word: its remotes, its people, its packages and its folder.
fn names(root: &Path) -> Result<BTreeSet<String>, GitError> {
    const PACKAGES: [&str; 4] = [
        "Cargo.toml",
        "package.json",
        "pubspec.yaml",
        "pyproject.toml",
    ];
    let top = git::repository(root)?;
    // The scheme of an address and who signs in there name no project, and neither does a mail host.
    let address = |full: &String| {
        let rest = full.split_once("://").map_or(&**full, |(_, rest)| rest);
        let user = rest.split_once('@').filter(|(user, _)| !user.contains('/'));
        let rest = user.map_or(rest, |(_, on)| on);
        rest.trim_end_matches(".git").to_owned()
    };
    let mut all: Vec<String> = git::remote_addresses(&top)?.iter().map(address).collect();
    let people = git::people(&top, MOST_PEOPLE)?.into_iter();
    let own = |one: String| match one.trim_end_matches('>').rsplit_once('@') {
        Some((own, host)) if MAIL_HOSTS.contains(&host) => own.to_owned(),
        _ => one,
    };
    all.extend(people.filter(|one| !one.contains("[bot]")).map(own));
    let folder = top.file_name().and_then(|name| name.to_str());
    all.extend(folder.map(str::to_owned));
    for path in git::tracked(&top)? {
        if PACKAGES.contains(&path.rsplit('/').next().unwrap_or_default()) {
            all.extend(package(&top.join(&path)));
        }
    }
    let parts = all.iter().flat_map(|name| parts(name));
    // Each address names its host, and that is no name of the project.
    let is_name = |part: &String| part.len() >= SHORTEST && part != "github" && part != "gitlab";
    Ok(parts.filter(is_name).collect())
}

/// The sentence as it may go out, or what in it may not. Only words of the public list pass, in one form: one line, no capitals, no digits and no signs, because each choice more can carry something out.
pub(crate) fn plain(root: &Path, text: &str) -> Result<Result<String, Vec<String>>, GitError> {
    let public: BTreeSet<&str> = PUBLIC.split_whitespace().collect();
    let names = names(root)?;
    let is_known = |word: &str| {
        let is_word = word == "a" || word.len() > 1;
        is_word && public.contains(word) && !names.contains(word)
    };
    let text = text.trim();
    let words: Vec<String> = text
        .strip_suffix('.')
        .unwrap_or(text)
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    let private = |word: &&String| !word.split('-').all(is_known);
    let mut found: BTreeSet<String> = words.iter().filter(private).cloned().collect();
    if words.iter().flat_map(|word| word.split('-')).count() > MOST_WORDS {
        found.insert(format!("more than {MOST_WORDS} words"));
    }
    Ok(match found.is_empty() {
        true => Ok(words.join(" ")),
        false => Err(found.into_iter().collect()),
    })
}
