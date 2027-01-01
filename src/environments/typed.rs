//! Rule `live-value`: an added line of code holds an address or a host that a live settings file holds.

use super::text::{self, Address};
use super::{LOCAL, PRODUCTION, STAGING, parsed, path_of, values};
use crate::recordings::Finding;
use crate::{added_places, git};
use ast_grep_core::tree_sitter::LanguageExt as _;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const RULE: &str = "live-value";
/// A shorter value stands in code for other reasons.
const SHORTEST: usize = 8;

fn is_place(value: &str) -> bool {
    value.len() >= SHORTEST
        && (matches!(text::address(value), Address::Good(_))
            || text::bare_host(value).is_some_and(|(host, _)| text::domain(host).is_some()))
}

/// Each such value with the setting and the file, where production goes first. One that local holds too is not live.
fn live(root: &Path) -> BTreeMap<String, (String, String)> {
    let mut all = BTreeMap::new();
    // A file with a fault has a finding of its own.
    let top = |file: &str| parsed(&git::read_project_file(root, file)?).ok();
    for name in [PRODUCTION, STAGING] {
        let file = path_of(name);
        let Some(top) = top(&file) else {
            continue;
        };
        values::leaves(&top, &Vec::new(), &mut |key, value| {
            if let Some(value) = value.as_str().filter(|value| is_place(value)) {
                all.entry(value.to_owned())
                    .or_insert_with(|| (text::shown(key), file.clone()));
            }
        });
    }
    if let Some(top) = top(&path_of(LOCAL)) {
        values::leaves(&top, &Vec::new(), &mut |_, value| {
            value.as_str().map(|value| all.remove(value));
        });
    }
    all
}

/// The text of a string literal with no prefix and no quotes.
fn inside(literal: &str) -> Option<&str> {
    let literal = literal.trim_start_matches(['r', 'R', 'b', 'B', 'u', 'U', 'f', 'F']);
    let quote = literal
        .chars()
        .next()
        .filter(|sign| "\"'`".contains(*sign))?;
    literal.strip_prefix(quote)?.strip_suffix(quote)
}

pub(crate) fn typed(
    root: &Path,
    texts: &BTreeMap<String, String>,
    is_fresh: impl Fn(&str, u32) -> bool,
) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut values = None;
    for (path, text) in texts {
        let Some(language) = added_places::language(path) else {
            continue;
        };
        let values = values.get_or_insert_with(|| live(root));
        if values.is_empty() {
            break;
        }
        // Only a file with such a value on an added line is parsed.
        let lines: BTreeSet<u32> = (1..)
            .zip(text.lines())
            .filter(|(number, line)| {
                is_fresh(path, *number) && values.keys().any(|value| line.contains(value))
            })
            .map(|(number, _)| number)
            .collect();
        if lines.is_empty() {
            continue;
        }
        let tree = language.ast_grep(text);
        for node in tree.root().dfs() {
            if !node.kind().contains("string") {
                continue;
            }
            let number = u32::try_from(node.start_pos().line() + 1).unwrap_or(u32::MAX);
            if !lines.contains(&number) {
                continue;
            }
            let literal = node.text();
            if let Some((key, file)) = inside(&literal).and_then(|value| values.get(value)) {
                found.push(Finding {
                    file: path.clone(),
                    line: number,
                    rule: RULE,
                    message: format!(
                        "types the live value {key} of {file}; read it from the settings instead."
                    ),
                });
            }
        }
    }
    found
}
