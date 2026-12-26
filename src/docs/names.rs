//! Names of code: where a project makes them, and whether a sentence of a document asks for one or forbids it.

use std::ops::Range;

/// A shorter name is often a plain word too.
const NAME_BYTES: usize = 8;
/// Words after which a new name stands.
const MAKERS: [&str; 28] = [
    "class",
    "const",
    "def",
    "enum",
    "extension",
    "final",
    "fn",
    "fun",
    "func",
    "function",
    "function*",
    "interface",
    "late",
    "let",
    "mixin",
    "mod",
    "module",
    "namespace",
    "protocol",
    "static",
    "struct",
    "table",
    "trait",
    "type",
    "typealias",
    "typedef",
    "val",
    "var",
];
/// Types with a small first letter, and the words before a method.
const TYPES: [&str; 11] = [
    "async", "bool", "boolean", "double", "dynamic", "float", "get", "int", "num", "set", "void",
];
/// Words with which a sentence forbids what it names, or tells that it is gone.
const FORBIDS: [&str; 17] = [
    "avoid",
    "banned",
    "cannot",
    "deprecated",
    "forbidden",
    "formerly",
    "gone",
    "instead",
    "neither",
    "never",
    "no",
    "nor",
    "not",
    "rather",
    "removed",
    "replaced",
    "without",
];

/// The words of a text that only code gives: long, and joined from parts such as `resetTimer` or `sync_date`.
pub(super) fn names_in(text: &str) -> impl Iterator<Item = &str> {
    let is_in_name = |sign: char| sign.is_alphanumeric() || matches!(sign, '_' | '-');
    text.split(move |sign| !is_in_name(sign)).filter(|word| {
        let is_joined = || word.trim_matches('_').contains('_');
        let is_humped = || {
            let signs = word.as_bytes().windows(2);
            signs.into_iter().any(|pair| {
                matches!(pair, [left, right] if !left.is_ascii_uppercase() && *left != b'_' && right.is_ascii_uppercase())
            })
        };
        word.len() >= NAME_BYTES
            && word.is_ascii()
            && !word.starts_with(|sign: char| sign.is_ascii_digit())
            && (is_humped() || is_joined())
    })
}

/// The names that the code itself makes. One that it only uses can belong to the platform or to a package.
pub(super) fn made_in(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .filter(|line| !is_left_out(line))
        .flat_map(|line| {
            let mut rest = line;
            names_in(line).filter(move |name| {
                let Some((_, after)) = rest.split_once(name) else {
                    return false;
                };
                rest = after;
                let end = line.len() - after.len();
                let before = line.get(..end - name.len()).unwrap_or_default();
                is_made(before, after)
            })
        })
}

/// A comment, or a line that takes names from another file.
fn is_left_out(line: &str) -> bool {
    let line = line.trim_start();
    ["//", "/*", "*", "#", "--", "<!--", "import ", "from "]
        .iter()
        .any(|start| line.starts_with(start))
}

fn is_made(before: &str, after: &str) -> bool {
    let is_quoted = ['"', '\'', '`']
        .iter()
        .any(|quote| before.matches(*quote).count() % 2 == 1);
    if is_quoted || before.contains("//") {
        return false;
    }
    let next = after.trim_start();
    if matches!(before.trim_start(), "" | "self." | "this.") {
        let is_set = after.starts_with(' ') && next.starts_with("= ");
        let is_typed = after.starts_with(": ") && after.contains(" = ");
        let is_method = after.starts_with('(') && after.ends_with('{') && !after.contains("=>");
        return is_set || is_typed || is_method;
    }
    let Some(last) = before.split_whitespace().next_back() else {
        return false;
    };
    if !before.ends_with(' ') {
        return false;
    }
    let is_shouted = last.len() > 1 && !last.contains(|sign: char| sign.is_ascii_lowercase());
    let is_type = TYPES.contains(&last)
        || last.ends_with(['>', '?', ']']) && !last.ends_with("=>") && last.len() > 1
        || last.starts_with(|sign: char| sign.is_ascii_uppercase()) && !is_shouted;
    MAKERS.contains(&last) || is_type && next.starts_with(['(', ';', '=', ',', ')'])
}

/// Whether the sentence around a place of a page forbids what stands there.
pub(super) fn is_forbidden(text: &str, place: &Range<usize>) -> bool {
    let before = text.get(..place.start).unwrap_or_default();
    let after = text.get(place.end..).unwrap_or_default();
    let ends = [". ", ".\n", "; ", "! ", "\n\n", "\n|"];
    let start = ends
        .iter()
        .filter_map(|end| before.rfind(end).map(|at| at + end.len()));
    let sentence = before
        .get(start.max().unwrap_or_default()..)
        .unwrap_or_default();
    let item = sentence.rmatch_indices('\n').find_map(|(at, _)| {
        let line = sentence.get(at + 1..)?;
        let is_new = ["- ", "* ", "+ ", "#", ">"]
            .iter()
            .any(|sign| line.trim_start().starts_with(sign));
        is_new.then_some(line)
    });
    let part = after
        .split([',', '.', ';', '|', '(', '`'])
        .next()
        .and_then(|part| part.split("\n\n").next());
    let words = [item.unwrap_or(sentence), part.unwrap_or_default()];
    words.iter().any(|words| {
        let is_in_word = |sign: char| sign.is_alphanumeric() || matches!(sign, '\'' | '’');
        words.split(|sign| !is_in_word(sign)).any(|word| {
            let word = word.to_lowercase().replace('’', "'");
            FORBIDS.contains(&word.as_str()) || word.ends_with("n't")
        })
    })
}
