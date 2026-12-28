//! Whether a text may stand in public. A list of names can never name each private one, so it is turned round: only the words of a public list may leave.

use crate::git::{self, GitError};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Words about programs, their checks and their speed. None is about a business, a person or a place.
const PUBLIC: &str = include_str!("../text/public_words.txt");
/// What a sentence needs. No other sign, so no address, no code and no mention of an account.
const SIGNS: &str = ".,;:!?()'\"-/%+=";
/// All digits of a text. With more it can hold a telephone number or a date.
const MOST_DIGITS: usize = 8;
const MOST_PEOPLE: &str = "--max-count=2000";
/// A shorter part of a name is an ordinary word too often.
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
    let mut all: Vec<String> = git::remote_addresses(&top)?;
    all.extend(git::people(&top, MOST_PEOPLE)?);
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

/// The words of `text` that may not stand in public, or nothing where all may.
pub(crate) fn private(root: &Path, text: &str) -> Result<Vec<String>, GitError> {
    let public: BTreeSet<&str> = PUBLIC.split_whitespace().collect();
    let names = names(root)?;
    let mut found = BTreeSet::new();
    for word in text.split_whitespace() {
        let is_plain = word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || SIGNS.contains(c));
        let is_known = |part: String| {
            part.starts_with(|c: char| c.is_ascii_digit())
                || public.contains(&*part) && !names.contains(&part)
        };
        if !is_plain || !parts(word).into_iter().all(is_known) {
            found.insert(word.to_owned());
        }
    }
    if text.chars().filter(char::is_ascii_digit).count() > MOST_DIGITS {
        found.insert(format!("more than {MOST_DIGITS} digits"));
    }
    Ok(found.into_iter().collect())
}
