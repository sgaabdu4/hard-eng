//! The test runs that a shell text of a CI job starts, also through package scripts and script files.

mod environment;
mod packages;

use super::config::{self, Folder};
use super::{Project, joined};
use crate::graph::folder_of;
use crate::guard::{Started, started};
use std::collections::BTreeSet;

const DEPTH: usize = 6;
/// Programs whose words can name a test run that they do not start.
const TALK: [&str; 10] = [
    "echo", "printf", "grep", "rg", "git", "cat", "sed", "awk", "ls", "find",
];
const MANAGERS: [&str; 4] = ["npm", "pnpm", "yarn", "bun"];
const AT_ONCE: [&str; 3] = ["concurrently", "start-server-and-test", "start-test"];
const NOT_SCRIPTS: [&str; 8] = ["exec", "dlx", "x", "install", "i", "ci", "add", "create"];

pub(super) enum Suite {
    Playwright {
        /// The folders that hold the recording of a failed run.
        folders: Vec<String>,
        /// Each report that alone holds the traces too, with a file of it that holds them.
        reports: Vec<(String, String)>,
        /// A folder that only the run knows.
        is_unknown: bool,
    },
    Flutter {
        /// The files that keep the report or the log.
        kept: Vec<String>,
        /// A file whose name or folder only the run knows.
        is_unknown: bool,
    },
}

pub(super) struct Walk<'a> {
    pub(super) project: &'a Project<'a>,
    pub(super) found: Vec<Suite>,
    /// The script files and composite actions that the runs come from.
    pub(super) used: BTreeSet<String>,
    pub(super) notes: BTreeSet<String>,
    /// A command that writes out all variables of the job.
    pub(super) dump: Option<String>,
    /// The variables that a command writes out by name.
    pub(super) printed: BTreeSet<String>,
    seen: BTreeSet<(String, String)>,
}

/// Where a shell text runs: its folder, when the text gives it, and the files that get its output.
#[derive(Clone)]
pub(super) struct At {
    pub(super) folder: Option<String>,
    /// `None` for a file whose place only the run knows.
    pub(super) outputs: Vec<Option<String>>,
}

fn base(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

/// The value of an option, as `--name value` or `--name=value`.
fn option<'a>(words: &'a [String], names: &[&str]) -> Option<&'a str> {
    words.iter().enumerate().find_map(|(at, word)| {
        if names.contains(&word.as_str()) {
            return words.get(at + 1).map(String::as_str);
        }
        let (name, value) = word.split_once('=')?;
        names.contains(&name).then_some(value)
    })
}

impl<'a> Walk<'a> {
    pub(super) fn new(project: &'a Project<'a>) -> Self {
        Walk {
            project,
            found: Vec::new(),
            used: BTreeSet::new(),
            notes: BTreeSet::new(),
            dump: None,
            printed: BTreeSet::new(),
            seen: BTreeSet::new(),
        }
    }

    /// Follows the `cd` commands of the text, which hold for the commands after them.
    pub(super) fn run(&mut self, text: &str, at: &At, depth: usize) {
        let mut folder = at.folder.clone();
        for call in started(text) {
            let outputs = call.outputs.iter().map(|file| {
                let folder = folder.as_deref()?;
                joined(folder, file)
            });
            let here = At {
                outputs: outputs.chain(at.outputs.iter().cloned()).collect(),
                folder: folder.clone(),
            };
            if call.words.first().is_some_and(|word| word == "cd") {
                let to = call.words.get(1);
                folder = folder.zip(to).and_then(|(from, to)| joined(&from, to));
                continue;
            }
            self.call(&call, &here, depth);
        }
    }

    fn call(&mut self, call: &Started, at: &At, depth: usize) {
        let words = &call.words;
        self.shows(words);
        let Some(first) = words.first() else {
            return;
        };
        if TALK.contains(&base(first)) || depth >= DEPTH {
            return;
        }
        for (place, word) in words.iter().enumerate() {
            let rest = words.get(place + 1..).unwrap_or_default();
            let name = base(word);
            let next = rest.first().map(String::as_str);
            if (name == "playwright" || name.starts_with("playwright@")) && next == Some("test") {
                self.playwright(rest, at);
                return;
            }
            if name == "flutter" && self.flutter(rest, at) {
                return;
            }
            if MANAGERS.contains(&name) {
                self.package(name, rest, at, depth);
                return;
            }
            if name == "turbo" {
                self.turbo(rest, at, depth);
                return;
            }
            if AT_ONCE.contains(&name) {
                for one in rest.iter().filter(|one| !one.starts_with('-')) {
                    if one.contains(' ') {
                        self.run(one, at, depth + 1);
                    } else {
                        // `concurrently` also writes a script as `npm:name`.
                        let script = one.split_once(':').filter(|it| MANAGERS.contains(&it.0));
                        let script = script.map_or(one.as_str(), |it| it.1);
                        for name in self.matched(script, at) {
                            self.script(&name, self.nearest(at), at, depth);
                        }
                    }
                }
                return;
            }
        }
        self.file(words, at, depth);
    }

    fn file(&mut self, words: &[String], at: &At, depth: usize) {
        let Some((first, rest)) = words.split_first() else {
            return;
        };
        let is_reader = matches!(base(first), "sh" | "bash" | "zsh" | "dash" | "source" | ".");
        let named = if is_reader {
            rest.iter().find(|word| !word.starts_with('-'))
        } else {
            first.contains(['/', '.']).then_some(first)
        };
        let Some(path) = named.and_then(|name| joined(at.folder.as_deref()?, name)) else {
            return;
        };
        let Some(text) = self.project.text(&path) else {
            return;
        };
        let is_shell = is_reader
            || path.ends_with(".sh")
            || path.ends_with(".bash")
            || text
                .lines()
                .next()
                .is_some_and(|line| line.starts_with("#!") && line.contains("sh"));
        let key = (path.clone(), at.folder.clone().unwrap_or_default());
        if is_shell && self.seen.insert(key.clone()) {
            self.used.insert(path);
            self.run(&text, at, depth + 1);
            self.seen.remove(&key);
        }
    }

    /// `words` start at `test`.
    fn playwright(&mut self, words: &[String], at: &At) {
        let skips = ["--list", "--help", "-h"];
        if words.iter().any(|word| skips.contains(&word.as_str())) {
            return;
        }
        let from = at.folder.as_deref();
        let given = option(words, &["--config", "-c"]);
        let config = match given {
            Some(path) => from.and_then(|from| joined(from, path)),
            None => from.map(str::to_owned),
        };
        let config = config.map(|path| {
            if self.project.has(&path) {
                return (folder_of(&path).to_owned(), Some(path));
            }
            let found = ["ts", "js", "mts", "mjs", "cts", "cjs"]
                .iter()
                .filter_map(|end| joined(&path, &format!("playwright.config.{end}")))
                .find(|file| self.project.has(file));
            (path, found)
        });
        let Some((folder, file)) = config else {
            self.found.push(Suite::Playwright {
                folders: Vec::new(),
                reports: Vec::new(),
                is_unknown: true,
            });
            return;
        };
        let read = file.and_then(|file| config::read(self.project, &file));
        let read = read.unwrap_or_default();
        self.notes.extend(read.notes);
        let package = {
            let here = At {
                folder: Some(folder.clone()),
                outputs: Vec::new(),
            };
            self.nearest(&here).pop().unwrap_or_default()
        };
        let mut folders = Vec::new();
        let mut is_unknown = false;
        let mut add = |found: Option<String>| match found {
            Some(path) => folders.push(path),
            None => is_unknown = true,
        };
        let settled = |set: &Folder, default: &str| match set {
            Folder::Default => joined(&package, default),
            Folder::Named(path) => joined(&folder, path),
            Folder::Computed => None,
        };
        if let Some(path) = option(words, &["--output"]) {
            add(from.and_then(|from| joined(from, path)));
        } else if read.outputs.is_empty() {
            add(joined(&package, "test-results"));
        } else {
            for set in &read.outputs {
                add(settled(set, "test-results"));
            }
        }
        let wanted = match option(words, &["--reporter"]) {
            Some(list) => list
                .split(',')
                .filter_map(|one| config::report_of(one, None))
                .collect(),
            None => read.reports,
        };
        let written: Vec<_> = wanted
            .iter()
            .map(|report| {
                let place = settled(&report.place, report.default)?;
                let trace = match report.trace {
                    "" => place.clone(),
                    below => format!("{place}/{below}"),
                };
                Some((place, trace))
            })
            .collect();
        // With one side not known, ask for the other; a report at an unknown place may be kept.
        let mut reports = Vec::new();
        if written.contains(&None) {
            folders.clear();
            is_unknown = true;
        } else if !written.is_empty() {
            if is_unknown {
                folders.clear();
                is_unknown = false;
            }
            reports.extend(written.into_iter().flatten());
        }
        if is_unknown {
            self.notes.insert(format!(
                "a Playwright run has an output folder that cannot be read (config in `{folder}`), so that folder is not judged"
            ));
        }
        folders.sort();
        folders.dedup();
        self.found.push(Suite::Playwright {
            folders,
            reports,
            is_unknown,
        });
    }

    /// `words` start after `flutter`.
    fn flutter(&mut self, words: &[String], at: &At) -> bool {
        let command = words.iter().find(|word| !word.starts_with('-'));
        let is_journey = match command.map(String::as_str) {
            Some("drive") => true,
            Some("test") => words.iter().any(|word| word.contains("integration_test")),
            _ => false,
        };
        if !is_journey {
            return false;
        }
        let mut kept = at.outputs.clone();
        let reports = words.iter().enumerate().filter_map(|(place, word)| {
            if word == "--file-reporter" {
                return words.get(place + 1).map(String::as_str);
            }
            word.strip_prefix("--file-reporter=")
        });
        let files = reports.filter_map(|report| report.split_once(':'));
        let from = at.folder.as_deref();
        kept.extend(files.map(|(_, file)| joined(from?, file)));
        let is_unknown = kept.iter().any(Option::is_none);
        let kept = kept.into_iter().flatten().collect();
        self.found.push(Suite::Flutter { kept, is_unknown });
        true
    }
}
