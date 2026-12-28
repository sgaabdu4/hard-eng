//! Whether a text may stand in public. A list of names can never name each private one, so it is turned round: only the words of a public list may leave.

use crate::git::{self, GitError};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Words about programs, their checks and their speed. None is about a business, a person or a place.
const PUBLIC: &str = include_str!("../text/public_words.txt");
/// What a sentence needs. No other sign, so no address, no code and no mention of an account.
const SIGNS: &str = ".,;:!?()'\"-/%+";
/// All digits of a text. With more it can hold a telephone number or a date.
const MOST_DIGITS: usize = 6;
/// The digits of one number. A longer one is an id, a port or a date.
const LONGEST_NUMBER: usize = 4;
/// Public names with a capital inside. Any other such word can be a name out of the code.
const CAPITALS: [&str; 9] = [
    "GitHub",
    "GitLab",
    "GraphQL",
    "JavaScript",
    "MySQL",
    "PostgreSQL",
    "TypeScript",
    "iOS",
    "macOS",
];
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

fn segments(word: &str) -> impl Iterator<Item = &str> {
    word.split(|c: char| !c.is_ascii_alphanumeric())
}

/// The shape of an address, a host, a file, code or a number of one thing, which public words can have too.
fn is_shaped(word: &str) -> bool {
    let word = word
        .trim_start_matches(['(', '"', '\''])
        .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '"', '\'']);
    let slashes = word.matches('/').count();
    let letter = |c: char| c.is_alphabetic();
    let pieces: Vec<&str> = word.split('.').collect();
    let is_dotted = pieces
        .windows(2)
        .any(|two| matches!(two, [one, next] if one.ends_with(letter) && next.starts_with(letter)));
    let is_of_four = word
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .any(|run| run.split('.').filter(|one| !one.is_empty()).count() >= 4);
    let is_long = word
        .split(|c: char| !c.is_ascii_digit())
        .any(|run| run.len() > LONGEST_NUMBER);
    let is_camel = segments(word)
        .filter(|one| !CAPITALS.contains(one))
        .any(|one| {
            let mut pairs = one.chars().zip(one.chars().skip(1));
            pairs.any(|(c, next)| c.is_lowercase() && next.is_uppercase())
        });
    slashes > 1
        || slashes == 1 && word.contains('.')
        || is_dotted
        || is_of_four
        || is_long
        || is_camel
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
        let mut pieces = segments(word).flat_map(|one| {
            if CAPITALS.contains(&one) {
                vec![one.to_lowercase()]
            } else {
                parts(one)
            }
        });
        if !is_plain || is_shaped(word) || !pieces.all(is_known) {
            found.insert(word.to_owned());
        }
    }
    if text.chars().filter(char::is_ascii_digit).count() > MOST_DIGITS {
        found.insert(format!("more than {MOST_DIGITS} digits"));
    }
    Ok(found.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::is_shaped;

    #[test]
    fn a_word_with_the_shape_of_an_address_a_file_or_code_is_refused() {
        for word in [
            "https://check",
            "read/the/check",
            "read/check.lock",
            "check.lock",
            "api.check.test,",
            "loadCheck",
            "(isSlow)",
            "10.0.0.12",
            "12345",
        ] {
            assert!(is_shaped(word), "{word}");
        }
        for word in [
            "read/write.",
            "(and/or),",
            "TypeScript",
            "GitHub's",
            "JavaScript/GitLab",
            "1.2.3",
            "1234",
            "slow.",
            "don't",
        ] {
            assert!(!is_shaped(word), "{word}");
        }
    }
}
