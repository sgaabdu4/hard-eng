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

/// These read the words behind them as one more command.
const BEFORE: [&str; 15] = [
    "!", "command", "do", "elif", "else", "env", "exec", "if", "nohup", "sudo", "then", "time",
    "until", "while", "{",
];
/// These name a file and start none.
const QUIET: [&str; 16] = [
    "[", "[[", "cp", "echo", "gh", "git", "grep", "ln", "ls", "mkdir", "mv", "printf", "rm",
    "rsync", "test", "touch",
];
/// Each starts the first file behind it, and so does a Python with its version in the name.
const RUNNERS: [&str; 26] = [
    ".", "bash", "bun", "bunx", "dart", "dash", "deno", "ksh", "node", "nodejs", "npx", "perl",
    "php", "pwsh", "pytest", "python", "ruby", "run", "sh", "source", "swift", "ts-node", "tsx",
    "uv", "uvx", "zsh",
];
/// The word behind each is no file to start.
const WITH_VALUE: [&str; 8] = [
    "--import",
    "--loader",
    "--require",
    "--with",
    "-W",
    "-X",
    "-m",
    "-r",
];
/// Each command with its words that name a file to read.
const READERS: [(&str, &[&str]); 3] = [
    ("docker", &["--file", "-f"]),
    ("make", &["--file", "-f"]),
    ("pip", &["--constraint", "--requirement", "-c", "-r"]),
];
/// The words behind which a command writes a file.
const WRITERS: [&str; 6] = [">", ">>", "tee", "-o", "--output", "--out"];
/// What a build writes into these folders lies in the project only by mistake.
const BUILT: [&str; 6] = [".next", "build", "coverage", "dist", "out", "target"];
/// Each stands for the folder of the action or for the root of the project, here as one sign.
const PLACES: [(&str, char); 6] = [
    ("${{ github.action_path }}", ACTION),
    ("${GITHUB_ACTION_PATH}", ACTION),
    ("$GITHUB_ACTION_PATH", ACTION),
    ("${{ github.workspace }}", ROOT),
    ("${GITHUB_WORKSPACE}", ROOT),
    ("$GITHUB_WORKSPACE", ROOT),
];
const ACTION: char = '\u{1}';
const ROOT: char = '\u{2}';

fn words(command: &str) -> Vec<&str> {
    let is_mark = |one: char| "\"'`,()".contains(one);
    let words = command.split_whitespace();
    words.map(|word| word.trim_matches(is_mark)).collect()
}

fn commands(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\n', ';', '|', '&', '`'])
        .flat_map(|one| one.split("$("))
        .flat_map(|one| one.split("<("))
        .map(str::trim)
        .filter(|one| !one.starts_with('#'))
}

fn is_runner(word: &str) -> bool {
    let name = word.trim_end_matches(|sign: char| sign.is_ascii_digit() || sign == '.');
    RUNNERS.contains(&word) || name == "python"
}

/// The first file behind the first program that starts files. `poetry run python a.py` has more than one before it.
fn behind_runner<'c>(command: &[&'c str]) -> Option<&'c str> {
    let mut runner = "";
    let mut before = "";
    for word in command.iter().skip_while(|word| !is_runner(word)) {
        let is_shell = runner.ends_with("sh") || ["source", "."].contains(&runner);
        // `bash -euo pipefail a.sh`
        let is_set = is_shell && before.starts_with('-') && before.ends_with('o');
        let is_value = is_set || WITH_VALUE.contains(&before);
        before = word;
        if is_value || word.starts_with('-') {
            continue;
        }
        if !is_runner(word) {
            return Some(*word).filter(|word| is_shell || word.contains(['.', '/']));
        }
        runner = word;
    }
    None
}

/// The words of a command that name a file which has to be there.
fn started_by<'c>(command: &[&'c str]) -> Vec<&'c str> {
    let is_before = |word: &&&str| {
        BEFORE.contains(*word) || word.contains('=') && !word.starts_with(['-', '/', '.'])
    };
    let before = command.iter().take_while(is_before).count();
    let command = command.get(before..).unwrap_or_default();
    let options = command
        .iter()
        .take_while(|word| before > 0 && word.starts_with('-'));
    let command = command.get(options.count()..).unwrap_or_default();
    let Some((first, rest)) = command.split_first() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (name, options) in READERS {
        let pairs = command.iter().zip(command.iter().skip(1));
        if command.contains(&name) {
            found.extend(
                pairs
                    .filter(|(option, _)| options.contains(*option))
                    .map(|(_, file)| *file),
            );
        }
    }
    if QUIET.contains(first) {
        return found;
    }
    if *first == "chmod" {
        found.extend(rest);
    } else if first.contains('/') {
        found.push(first);
    }
    // `retry 3 ./a.sh` starts it too, and `deploy --log ./a.log` does not.
    let pairs = command.iter().zip(rest);
    let own = pairs.filter(|(before, word)| {
        !before.starts_with('-') && (word.starts_with("./") || word.starts_with([ACTION, ROOT]))
    });
    found.extend(own.map(|(_, word)| *word));
    found.extend(behind_runner(command));
    found
}

/// Where the commands of a step run, and the folder of its action.
#[derive(Clone, Copy)]
struct Place<'p> {
    here: &'p str,
    action: &'p str,
    /// The lost file can be one that a step before builds.
    is_built: bool,
}

/// The words of `text` that start the file `lost`, as they stand there.
fn starting(text: &str, place: Place<'_>, lost: &str) -> Vec<String> {
    let mut text = text.to_owned();
    for (word, sign) in PLACES {
        text = text.replace(word, &sign.to_string());
    }
    let mut here = place.here.to_owned();
    let mut found = Vec::new();
    for command in commands(&text) {
        let words = words(command);
        if let ["cd", folder] = words.as_slice() {
            here = path_of(&here, place.action, folder);
            continue;
        }
        let started = started_by(&words).into_iter();
        let named = started.filter(|word| path_of(&here, place.action, word) == lost);
        found.extend(named.map(|word| word.trim_start_matches([ACTION, ROOT]).to_owned()));
    }
    found
}

/// The path of a word in the project. One that leads out of it fits no file.
fn path_of(here: &str, action: &str, word: &str) -> String {
    let base = match word.chars().next() {
        Some(ACTION) => action,
        Some(ROOT) => "",
        Some('/') => return word.to_owned(),
        _ => here,
    };
    let rest = word.trim_start_matches([ACTION, ROOT]);
    let mut parts: Vec<&str> = Vec::new();
    for part in base.split('/').chain(rest.split('/')) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// A step has the word `build`, as in `npm run build`.
fn has_build(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields.iter().any(|(key, value)| match value.as_str() {
            Some(text) => {
                let is_build = |word: &str| word == "build" || word.starts_with("build:");
                key == "run" && commands(text).any(|one| words(one).into_iter().any(is_build))
            }
            None => has_build(value),
        }),
        Value::Array(list) => list.iter().any(has_build),
        _ => false,
    }
}

/// A step writes the file itself.
fn is_written(value: &Value, lost: &str) -> bool {
    match value {
        Value::Object(fields) => fields.iter().any(|(key, value)| match value.as_str() {
            Some(text) => key == "run" && writes(text, lost),
            None => is_written(value, lost),
        }),
        Value::Array(list) => list.iter().any(|value| is_written(value, lost)),
        _ => false,
    }
}

fn writes(text: &str, lost: &str) -> bool {
    let text = text.replace('>', " > ").replace("> > ", ">> ");
    commands(&text).any(|command| {
        let words = words(command);
        let pairs = words.iter().zip(words.iter().skip(1));
        let mut pairs = pairs.filter(|(word, _)| WRITERS.contains(*word));
        pairs.any(|(_, file)| path_of("", "", file) == lost)
    })
}

fn is_there(root: &Path, folder: &str) -> bool {
    let mut names = ACTIONS.iter();
    names.any(|name| root.join(folder).join(name).is_file())
}

/// The words of each `uses` and `run` of a file that start the lost one.
fn starts(root: &Path, value: &Value, place: Place<'_>, lost: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            let set = fields.get("working-directory").and_then(Value::as_str);
            let folder = set.map(|folder| path_of("", place.action, folder));
            let place = Place {
                here: folder.as_deref().unwrap_or(place.here),
                ..place
            };
            for (key, value) in fields {
                let Some(text) = value.as_str() else {
                    starts(root, value, place, lost, found);
                    continue;
                };
                let own = text
                    .strip_prefix("./")
                    .or_else(|| text.strip_prefix("$/"))
                    .map(|folder| folder.trim_end_matches('/'));
                let is_lost = |own: &str| {
                    let folder = lost.rsplit_once('/').map_or("", |(folder, _)| folder);
                    own == lost || own == folder && is_action_file(lost) && !is_there(root, own)
                };
                match key.as_str() {
                    "uses" if own.is_some_and(is_lost) => found.push(text.to_owned()),
                    "run" if !place.is_built => found.extend(starting(text, place, lost)),
                    _ => {}
                }
            }
        }
        Value::Array(list) => {
            for value in list {
                starts(root, value, place, lost, found);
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
    let mut folders = lost.split('/').rev().skip(1);
    let in_build = !lost.starts_with(HOME) && folders.any(|folder| BUILT.contains(&folder));
    if root.join(lost).exists() {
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
        let place = Place {
            here: "",
            action: file.rsplit_once('/').map_or("", |(folder, _)| folder),
            is_built: in_build && has_build(&value),
        };
        if !is_written(&value, lost) {
            starts(root, &value, place, lost, &mut words);
        }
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
    // Git is asked last, because a change can take many files away and a start of Git is slow.
    if !found.is_empty() && git::check_ignore(root, &["--no-index"], lost).unwrap_or(false) {
        found.clear();
    }
    found
}
