//! A workflow or an action that did not change can start a file that the change took away. No pinned program says so.

use super::text_of;
use super::workflows::is_action;
use crate::git;
use crate::graph::join;
use crate::report::Location;
use serde_json::Value;
use std::fs;
use std::path::Path;

const HOME: &str = ".github";
/// `.github/actions/NAME/action.yml`, and one folder more for a group of actions.
const DEPTH: usize = 4;
/// The files that GitHub looks for in the folder of an action.
const ACTIONS: [&str; 3] = ["action.yml", "action.yaml", "Dockerfile"];

fn collect(root: &Path, folder: &str, depth: usize, found: &mut Vec<String>) {
    let entries = fs::read_dir(root.join(folder)).into_iter().flatten();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let path = join(folder, name);
        let kind = entry.file_type();
        if kind.as_ref().is_ok_and(fs::FileType::is_dir) && depth > 1 {
            collect(root, &path, depth - 1, found);
        } else if name.ends_with(".yml") || name.ends_with(".yaml") {
            found.push(path);
        }
    }
}

/// These commands write a word or ask for a file, and start none.
const QUIET: [&str; 6] = ["echo", "printf", "test", "[", "[[", "!"];

/// A word of a command names the file, as `./scripts/a.sh` or `scripts/a.sh`.
fn has_word(text: &str, path: &str) -> bool {
    let is_edge = |one: char| one.is_whitespace() || "\"'`;|&()<>=,".contains(one);
    let commands = text.split(['\n', ';', '|', '&']).map(str::trim_start);
    let mut loud = commands.filter(|command| {
        let first = command.split_whitespace().find(|word| *word != "if");
        !first.is_some_and(|first| QUIET.contains(&first)) || command.contains("$(")
    });
    loud.any(|command| {
        let mut words = command.split(is_edge);
        words.any(|word| word.strip_prefix("./").unwrap_or(word) == path)
    })
}

fn is_there(root: &Path, folder: &str) -> bool {
    let mut names = ACTIONS.iter();
    names.any(|name| root.join(folder).join(name).is_file())
}

/// The words of each `uses` and `run` of a file that start the lost one.
fn starts(root: &Path, value: &Value, lost: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                let Some(text) = value.as_str() else {
                    starts(root, value, lost, found);
                    continue;
                };
                let own = text.trim_end_matches('/').strip_prefix("./");
                let is_lost = |own: &str| {
                    let folder = lost.rsplit_once('/').map_or("", |(folder, _)| folder);
                    own == lost || own == folder && is_action_file(lost) && !is_there(root, own)
                };
                match key.as_str() {
                    "uses" if own.is_some_and(is_lost) => found.push(text.to_owned()),
                    "run" if has_word(text, lost) => found.push(lost.to_owned()),
                    _ => {}
                }
            }
        }
        Value::Array(list) => {
            for value in list {
                starts(root, value, lost, found);
            }
        }
        _ => {}
    }
}

fn is_action_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    ACTIONS.contains(&name)
}

/// Each place that starts the file `lost`, which the project has no more. A file that Git ignores now is one that a build writes.
pub(super) fn of(root: &Path, lost: &str) -> Vec<Location> {
    if root.join(lost).exists() || git::has_ignore_pattern(root, lost).unwrap_or(false) {
        return Vec::new();
    }
    let mut files = Vec::new();
    collect(root, HOME, DEPTH, &mut files);
    let own = ["action.yml", "action.yaml"].map(str::to_owned);
    files.extend(own.into_iter().filter(|name| root.join(name).is_file()));
    let mut found = Vec::new();
    for file in files {
        let text = text_of(root, &file).unwrap_or_default();
        let Ok(value) = yaml_serde::from_str::<Value>(&text) else {
            continue;
        };
        let mut words = Vec::new();
        starts(root, &value, lost, &mut words);
        if is_action(&file) {
            words.extend(super::actions::named(&file, &value, lost));
        }
        words.sort();
        words.dedup();
        for word in words {
            let is_at = |line: &str| !line.trim_start().starts_with('#') && line.contains(&word);
            let lines = text.lines().zip(1..).filter(|(line, _)| is_at(line));
            found.extend(lines.map(|(_, line)| Location {
                file: file.clone(),
                line: Some(line),
                rule: Some("lost-file".to_owned()),
                message: Some(format!("this starts {lost}, which the change took away")),
            }));
        }
    }
    found
}
