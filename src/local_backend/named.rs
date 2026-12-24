//! A start that a file of the project names and that no job is seen to reach. The rule cannot
//! read every way from a job to such a file, so it names the jobs instead of refusing them.
use super::ci;
use super::commands::{COMPOSE_VALUES, SUPABASE_VALUES, Shell, Started, names};
use super::paths::join;
use super::sources;
use crate::stack::find::{self, Kind, split};
use std::collections::BTreeSet;
use std::path::Path;

const DOCUMENT_ENDS: [&str; 6] = [".adoc", ".markdown", ".md", ".mdx", ".rst", ".txt"];
const DOCUMENT_FOLDERS: [&str; 2] = ["doc", "docs"];
const LOCK_PARTS: [&str; 4] = ["-lock.", "-shrinkwrap.", ".lock", ".resolved"];
const COMMENT_STARTS: [&str; 6] = ["#", "//", "/*", "*", "-- ", "<!--"];
/// A line that ends like this goes on in the next one.
const OPEN_ENDS: [char; 4] = [',', '[', '(', '\\'];
const SUPABASE_STARTS: [(&str, &str); 2] = [("supabase", "start"), ("hard-eng", "stack")];
const APPWRITE_STARTS: [(&str, &str); 3] = [
    ("compose", "up"),
    ("docker-compose", "up"),
    ("hard-eng", "stack"),
];
/// Programs that can reach a file of the project: test runners, task runners and script runners.
const REACHING: [&str; 29] = [
    "ava",
    "cucumber-js",
    "cypress",
    "detox",
    "gradle",
    "jest",
    "just",
    "karma",
    "lerna",
    "maestro",
    "make",
    "mocha",
    "mvn",
    "nox",
    "npm-run-all",
    "nx",
    "phpunit",
    "playwright",
    "pytest",
    "rspec",
    "run-p",
    "run-s",
    "task",
    "tox",
    "turbo",
    "vitest",
    "wdio",
    "wireit",
    "cargo-nextest",
];
/// Programs that reach one only with one of these first words.
const REACHING_VERBS: [&str; 7] = ["bun", "cargo", "dart", "deno", "flutter", "go", "npm"];
const VERBS: [&str; 6] = ["drive", "nextest", "run", "t", "task", "test"];
/// `mise <word>` runs a task unless the word is one of these.
const MISE_OWN: [&str; 7] = [
    "activate", "install", "ls", "reshim", "settings", "trust", "use",
];
/// Programs that only print or search the words that they get.
const PRINTERS: [&str; 9] = [":", "[", "cat", "echo", "gh", "git", "grep", "printf", "rg"];

pub(super) fn can_reach(name: &str, rest: &[String]) -> bool {
    let verb = rest.first().map_or("", String::as_str);
    REACHING.contains(&name)
        || REACHING_VERBS.contains(&name) && VERBS.contains(&verb)
        || name == "mise" && !verb.is_empty() && !MISE_OWN.contains(&verb)
        || rest.iter().any(|word| word == "--test")
}

/// The value of a variable or `db` stands before the verb only in a file that names the tool.
fn is_stand_in(word: &str) -> bool {
    word.starts_with('$') || word == "db"
}

/// True when the verb follows the word at `at`, past the flags of the tool.
fn verb_follows(words: &[&str], at: usize, tool: &str, verb: &str, is_db_too: bool) -> bool {
    let values: &[&str] = if tool == "supabase" {
        &SUPABASE_VALUES
    } else {
        &COMPOSE_VALUES
    };
    let mut rest = words.iter().skip(at + 1);
    while let Some(word) = rest.next() {
        if *word == verb {
            return true;
        }
        if values.contains(word) {
            rest.next();
        } else if !(word.starts_with('-') || is_db_too && *word == "db" && tool == "supabase") {
            return false;
        }
    }
    false
}

/// The words of one command, with the quoted words of a list as words of their own.
fn words(line: &str) -> Vec<&str> {
    line.split(|c: char| c.is_whitespace() || "\"'`[](){}".contains(c))
        .filter(|word| !word.is_empty())
        .collect()
}

fn flattened(line: &str) -> String {
    let mut text = line.replace("$(", "$").replace("${", "$");
    for list in ["\",", "',", "`,"] {
        text = text.replace(list, " ");
    }
    text
}

/// True when a command in the line starts a backend. `stands_in` allows a variable or `db`
/// where the tool stands, and `db` between the tool and its verb.
fn line_starts(line: &str, starts: &[(&str, &str)], stands_in: impl Fn(&str) -> bool) -> bool {
    let line = flattened(line);
    line.split([';', '|', '&']).any(|command| {
        let words = words(command);
        words.iter().enumerate().any(|(at, word)| {
            let base = word.rsplit('/').next().unwrap_or(word);
            let base = base.split('@').next().unwrap_or(base);
            starts.iter().any(|(tool, verb)| {
                let is_tool = base == *tool || is_stand_in(word) && stands_in(tool);
                let is_stop = *tool == "hard-eng" && words.contains(&"--stop");
                is_tool && !is_stop && verb_follows(&words, at, tool, verb, stands_in(tool))
            })
        })
    })
}

fn logical_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut open = String::new();
    for line in text.lines().map(str::trim) {
        if COMMENT_STARTS.iter().any(|start| line.starts_with(start)) {
            continue;
        }
        open.push_str(line.trim_end_matches('\\'));
        open.push(' ');
        if !line.ends_with(OPEN_ENDS) {
            lines.push(std::mem::take(&mut open));
        }
    }
    lines.push(open);
    lines
}

fn file_starts(path: &str, text: &str, starts: &[(&str, &str)]) -> bool {
    if !starts.iter().any(|(tool, _)| text.contains(tool)) {
        return false;
    }
    let mut code = text.to_owned();
    if let Some(Ok(script)) = sources::parsed(path, text) {
        let is_exact = |wanted: &str| script.literals.iter().any(|literal| literal == wanted);
        if starts
            .iter()
            .any(|(tool, verb)| is_exact(tool) && is_exact(verb))
        {
            return true;
        }
        for comment in script.comments.iter().rev() {
            code.replace_range(comment.clone(), "\n");
        }
    }
    let stands_in = |tool: &str| tool != "hard-eng" && names(text, tool);
    logical_lines(&code)
        .iter()
        .any(|line| line_starts(line, starts, stands_in))
}

fn is_document_or_lock(path: &str) -> bool {
    let (folder, name) = split(path);
    DOCUMENT_ENDS.iter().any(|end| name.ends_with(end))
        || folder
            .split('/')
            .any(|part| DOCUMENT_FOLDERS.contains(&part))
        || LOCK_PARTS.iter().any(|part| name.contains(part))
        || name == "bun.lockb"
}

/// The files that this rule reads in their own way: CI files, manifests and backend files.
fn is_judged_apart(path: &str, started: &Started) -> bool {
    let (folder, name) = split(path);
    ci::is_ci_file(path)
        || started.pipeline.contains(path)
        || name == "package.json"
        || find::APPWRITE.contains(&name)
        || find::COMPOSE.contains(&name)
        || split(folder).1 == "supabase" && find::SUPABASE.contains(&name)
}

/// The files that only the scripts of a manifest lead to, so that a job has to call one.
fn behind_scripts(top: &Path, files: &[String], started: &Started) -> BTreeSet<String> {
    let mut shell = Shell::new(top, files);
    let manifests = files
        .iter()
        .filter(|path| find::is_own(path) && split(path).1 == "package.json");
    for path in manifests {
        let manifest = shell.read(path);
        let manifest: Option<serde_json::Value> =
            manifest.and_then(|text| serde_json::from_str(&text).ok());
        let scripts = manifest
            .as_ref()
            .and_then(|all| all.get("scripts")?.as_object());
        for script in scripts
            .into_iter()
            .flatten()
            .filter_map(|(_, one)| one.as_str())
        {
            shell.run(script, Some(split(path).0.to_owned()), path, 0);
        }
    }
    let mut found = shell.sources;
    found.extend(shell.started.reached);
    found.retain(|path| !started.read.contains(path));
    found
}

fn listed(jobs: &[String]) -> String {
    let shown: Vec<&str> = jobs.iter().take(3).map(String::as_str).collect();
    match jobs.len() - shown.len() {
        0 => shown.join(" and "),
        more => format!("{} and {more} more", shown.join(", ")),
    }
}

/// Why the jobs cannot be judged: a file that names a start, and the jobs that can reach it.
pub(crate) fn unreached(
    top: &Path,
    files: &[String],
    started: &Started,
    kind: &Kind,
) -> Option<String> {
    if started.jobs.is_empty() {
        return None;
    }
    let starts: &[(&str, &str)] = match kind {
        Kind::Supabase { .. } => &SUPABASE_STARTS,
        Kind::Appwrite { .. } => &APPWRITE_STARTS,
    };
    let shell = Shell::new(top, files);
    let behind = behind_scripts(top, files, started);
    let path = files.iter().find(|path| {
        find::is_own(path)
            && !is_document_or_lock(path)
            && !is_judged_apart(path, started)
            && !started.reached.contains(*path)
            && !behind.contains(*path)
            && shell
                .read(path)
                .is_some_and(|text| file_starts(path, &text, starts))
    })?;
    Some(format!(
        "{path} names a start, no job is seen to reach it, and {} can reach it. To have this judged, start the backend in the job with `hard-eng stack -- <your test command>`",
        listed(&started.jobs)
    ))
}

impl Shell<'_> {
    /// A program that is not read, with the words that it gets.
    pub(super) fn unread_program(
        &mut self,
        name: &str,
        words: &[String],
        dir: &Option<String>,
        file: &str,
        depth: u32,
    ) {
        if PRINTERS.contains(&name) {
            return;
        }
        let line = words.join(" ");
        if line_starts(&line, &SUPABASE_STARTS, |_| false)
            || line_starts(&line, &APPWRITE_STARTS, |_| false)
        {
            self.named(file);
        }
        // A wrapper such as a retry runs the command that stands after its own words.
        let mut inner = line.split_whitespace().skip(1);
        let runs = |word: &&str| {
            let base = word.rsplit('/').next().unwrap_or(word);
            let is_file = dir.as_ref().and_then(|dir| join(dir, word));
            REACHING.contains(&base)
                || REACHING_VERBS.contains(&base)
                || is_file.is_some_and(|path| self.has(&path))
        };
        if let Some(first) = inner.find(runs) {
            let command: Vec<&str> = std::iter::once(first).chain(inner).collect();
            self.started.runs = true;
            self.probe(&command.join(" "), dir, file, depth);
        }
    }
}
