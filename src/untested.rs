//! New files that no test can load, told from the imports alone, before a test runs.

use crate::booking::Booking;
use crate::covered;
use crate::git;
use crate::graph;
use crate::verify::is_test_file;
use crate::work::CheckError;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const RULE: &str = "hard-eng/no-test";
const WORDS: &str = "no test uses this new file, so the push will refuse it. Write a test that calls what it exports";

pub(crate) struct Asked {
    /// The files that the base does not have and that owe a test.
    pub(crate) files: BTreeSet<String>,
    /// The settings files of the test runner. They can load a file before each test.
    pub(crate) settings: Vec<String>,
    pub(crate) bun: PathBuf,
}

/// A file counts only when the imports of the project prove it: an import that cannot be read may load each file.
pub(crate) fn findings(
    (root, base): (&Path, &str),
    changes: &[git::Change],
    listed: &BTreeSet<String>,
    asked: &Asked,
    lease: &Booking<'_>,
) -> Result<Vec<Value>, CheckError> {
    let edges = graph::script_edges(root, listed);
    let text = |file: &String| {
        git::read_project_file(root, file).and_then(|text| String::from_utf8(text).ok())
    };
    let settings: Vec<String> = asked.settings.iter().filter_map(text).collect();
    let is_set_up = |file: &str| {
        let name = file.rsplit('/').next().unwrap_or(file);
        let stem = name.split('.').next().unwrap_or(name);
        settings.iter().any(|text| text.contains(stem))
    };
    let is_loaded = |file: &str| {
        let mut targets = users(&edges, file, &text);
        targets.extend(edges.unknown.iter().cloned());
        let consumers = edges.consumers(targets);
        consumers
            .iter()
            .any(|one| is_test_file(one) || is_set_up(one))
    };
    let left: BTreeSet<&str> = asked
        .files
        .iter()
        .map(String::as_str)
        .filter(|file| !is_loaded(file))
        .collect();
    if left.is_empty() {
        return Ok(Vec::new());
    }
    let moved = git::moved_texts(root, base, changes, &left)?;
    let mut found = Vec::new();
    for file in left {
        if !moved.contains_key(file) && !covered::has_no_code(lease, &asked.bun, root, file)? {
            found.push(json!({ "file": file, "line": 1, "rule": RULE, "message": WORDS }));
        }
    }
    Ok(found)
}

/// The file and what can use it. A file that only passes names on uses none, and neither does one that names no function of a
/// file of functions, so a test that loads such a file runs nothing of the new one.
fn users(
    edges: &graph::Edges,
    file: &str,
    text: &impl Fn(&String) -> Option<String>,
) -> BTreeSet<String> {
    let new = file.to_owned();
    let Some(names) = text(&new).and_then(|text| graph::only_functions(file, &text)) else {
        return BTreeSet::from([new]);
    };
    let is_word = |one: char| one.is_alphanumeric() || matches!(one, '_' | '$');
    let (mut found, mut seen) = (BTreeSet::new(), BTreeSet::from([new.clone()]));
    let mut next = vec![new];
    while let Some(target) = next.pop() {
        let consumers = edges.imports.iter().filter(|(_, to)| *to == target);
        for (consumer, _) in consumers {
            if !seen.insert(consumer.clone()) {
                continue;
            }
            let Some(text) = text(consumer) else {
                found.insert(consumer.clone());
                continue;
            };
            let has_other_names = text.split_whitespace().any(|word| word == "as");
            if !has_other_names && graph::passes_names_on(consumer, &text) {
                next.push(consumer.clone());
            } else if has_other_names
                || text
                    .split(|one| !is_word(one))
                    .any(|word| names.contains(word))
            {
                found.insert(consumer.clone());
            }
        }
    }
    found
}
