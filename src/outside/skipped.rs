//! The changed files that are no script. One that can hold a call is named, so that none passes in silence.

use super::address::Address;
use super::text::{is_end, of_host, split_port};
use crate::git;
use crate::rules;
use crate::unjudged;
use std::path::Path;

/// Endings of prose, data, settings and styles, which make no call.
const NO_CODE: [&str; 17] = [
    "adoc", "css", "csv", "json", "json5", "jsonc", "less", "lock", "markdown", "md", "mdx",
    "plist", "rst", "scss", "svg", "toml", "txt",
];
const NO_CODE_MORE: [&str; 5] = ["map", "snap", "tsv", "xml", "xsd"];
const NOTES: [&str; 5] = ["CHANGELOG", "COPYING", "LICENCE", "LICENSE", "NOTICE"];
const SCHEMES: [&str; 4] = ["http://", "https://", "ws://", "wss://"];

pub(super) enum Skipped {
    Language(&'static str),
    Address,
}

/// Whether the text names an address that is not this machine.
fn holds_address(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    let ends = |one: char| one.is_whitespace() || is_end(one) || "\"'`<>(),;".contains(one);
    SCHEMES.iter().any(|scheme| {
        text.match_indices(scheme).any(|(at, _)| {
            // Only up to the end of the host, so that a long line costs no more than its length.
            let rest = text.get(at + scheme.len()..).unwrap_or_default();
            let authority = rest.split(ends).next().unwrap_or_default();
            let host = authority.rsplit('@').next().unwrap_or_default();
            let (name, _) = split_port(host);
            of_host(name) != Some(Address::Own)
        })
    })
}

pub(super) fn of(root: &Path, path: &str) -> Option<Skipped> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    let ending = ending.to_ascii_lowercase();
    if let Some(language) = unjudged::language(&ending) {
        return Some(Skipped::Language(language));
    }
    let no_code = NO_CODE.contains(&ending.as_str()) || NO_CODE_MORE.contains(&ending.as_str());
    if no_code || name.starts_with(".env") || NOTES.contains(&name) {
        return None;
    }
    // A lock file is generated and holds the addresses of a registry.
    if rules::is_generated(path, "") {
        return None;
    }
    let bytes = git::read_project_file(root, &git::name_of(path)?)?;
    if bytes.contains(&0) {
        return None;
    }
    if ending.is_empty() && bytes.starts_with(b"#!") {
        return Some(Skipped::Language("script"));
    }
    let mut pieces = bytes.utf8_chunks();
    pieces
        .any(|piece| holds_address(piece.valid()))
        .then_some(Skipped::Address)
}
