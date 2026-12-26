//! What a task runner, a test runner or a runner of package scripts runs.
use super::commands::Shell;
use super::paths::{self, join};
use crate::graph;
use crate::stack::find::upward;

struct TaskRunner {
    program: &'static str,
    folder_flags: &'static [&'static str],
    file_flags: &'static [&'static str],
    files: &'static [&'static str],
}

const TASK_RUNNERS: [TaskRunner; 5] = [
    TaskRunner {
        program: "make",
        folder_flags: &["-C", "--directory"],
        file_flags: &["-f", "--file", "--makefile"],
        files: &["GNUmakefile", "makefile", "Makefile"],
    },
    TaskRunner {
        program: "just",
        folder_flags: &["-d", "--working-directory"],
        file_flags: &["-f", "--justfile"],
        files: &["justfile", ".justfile", "Justfile"],
    },
    TaskRunner {
        program: "task",
        folder_flags: &["-d", "--dir"],
        file_flags: &["-t", "--taskfile"],
        files: &[
            "Taskfile.yml",
            "Taskfile.yaml",
            "taskfile.yml",
            "taskfile.yaml",
        ],
    },
    TaskRunner {
        program: "mise",
        folder_flags: &["-C", "--cd"],
        file_flags: &[],
        files: &["mise.toml", ".mise.toml"],
    },
    TaskRunner {
        program: "deno",
        folder_flags: &[],
        file_flags: &["-c", "--config"],
        files: &["deno.json", "deno.jsonc"],
    },
];
const CONFIG_ENDS: [&str; 6] = ["js", "mjs", "cjs", "ts", "mts", "cts"];
/// Test runners whose config files can start a backend themselves, with their flags for that file.
const TEST_RUNNERS: [(&str, &[&str]); 4] = [
    ("cypress", &["-C", "--config-file"]),
    ("jest", &["-c", "--config"]),
    ("playwright", &["-c", "--config"]),
    ("vitest", &["-c", "--config"]),
];
/// Runners of several package scripts.
pub(super) const SCRIPT_RUNNERS: [&str; 3] = ["npm-run-all", "run-p", "run-s"];
const SCRIPT_RUNNER_VALUES: [&str; 2] = ["--max-parallel", "--npm-path"];

pub(super) fn is_test_runner(name: &str) -> bool {
    TEST_RUNNERS.iter().any(|(runner, _)| *runner == name)
}

/// The value of one of these flags, as `-C dir`, `-Cdir` or `--directory=dir`.
fn flag_value<'w>(words: &'w [String], flags: &[&str]) -> Option<&'w str> {
    let mut words = words.iter();
    while let Some(word) = words.next() {
        for flag in flags {
            if word == flag {
                return words.next().map(String::as_str);
            }
            let attached = word.strip_prefix(flag);
            let value = if flag.starts_with("--") {
                attached.and_then(|rest| rest.strip_prefix('='))
            } else {
                attached.filter(|rest| !rest.is_empty())
            };
            if value.is_some() {
                return value;
            }
        }
    }
    None
}

impl Shell<'_> {
    pub(super) fn tasks(
        &mut self,
        runner: &str,
        words: &[String],
        dir: &Option<String>,
        from: &str,
        depth: u32,
    ) {
        let found = TASK_RUNNERS.iter().find(|one| one.program == runner);
        let Some(one) = found else {
            return;
        };
        let mut dir = dir.clone();
        if let Some(to) = flag_value(words, one.folder_flags) {
            dir = dir.and_then(|dir| join(&dir, to));
        }
        let Some(dir) = dir else {
            return self.unknown(from);
        };
        let path = match flag_value(words, one.file_flags) {
            Some(file) => join(&dir, file).filter(|path| self.has(path)),
            None => {
                let folders: Vec<&str> = match runner {
                    "make" => vec![&dir],
                    _ => upward(&dir).collect(),
                };
                let mut all = folders
                    .iter()
                    .flat_map(|at| one.files.iter().map(move |name| graph::join(at, name)));
                all.find(|path| self.has(path))
            }
        };
        let Some(path) = path else {
            return self.unknown(from);
        };
        self.task_file(&path, &Some(dir), depth);
    }

    /// A file of a task runner: each line can be a command.
    fn task_file(&mut self, path: &str, dir: &Option<String>, depth: u32) {
        if !self.sources.insert(path.to_owned()) {
            return;
        }
        let Some(text) = self.read(path) else {
            return self.unknown(path);
        };
        self.mention(path, &text);
        for line in text.lines() {
            let line = line.trim().trim_start_matches(['@', '-', ' ']);
            match line.strip_prefix("include ") {
                Some(other) => match dir.as_ref().and_then(|dir| join(dir, other.trim())) {
                    Some(other) if self.has(&other) => self.task_file(&other, dir, depth),
                    _ => self.unknown(path),
                },
                None => self.probe(line, dir, path, depth),
            }
        }
    }

    pub(super) fn configs(
        &mut self,
        runner: &str,
        words: &[String],
        dir: &Option<String>,
        from: &str,
        depth: u32,
    ) {
        let found = TEST_RUNNERS.iter().find(|(name, _)| *name == runner);
        let Some((_, flags)) = found else {
            return;
        };
        let Some(dir) = dir else {
            return self.unknown(from);
        };
        let defaults = |folder: &str| -> Vec<String> {
            let names =
                CONFIG_ENDS.map(|end| graph::join(folder, &format!("{runner}.config.{end}")));
            names.into()
        };
        let paths = match flag_value(words, flags) {
            Some(given) => match join(dir, given) {
                Some(path) if self.has(&path) => vec![path],
                Some(folder) if defaults(&folder).iter().any(|path| self.has(path)) => {
                    defaults(&folder)
                }
                _ => return self.unknown(from),
            },
            None => defaults(dir),
        };
        for path in paths {
            if !self.has(&path) {
                continue;
            }
            let Some(text) = self.read(&path) else {
                return self.unknown(&path);
            };
            self.source(&path, &text, &Some(dir.clone()), depth + 1);
        }
    }

    /// `run-s db web` runs the package scripts that it names.
    pub(super) fn scripts(
        &mut self,
        words: &[String],
        dir: &mut Option<String>,
        from: &str,
        depth: u32,
    ) {
        let mut words = words.iter();
        while let Some(word) = words.next() {
            if SCRIPT_RUNNER_VALUES.contains(&word.as_str()) {
                words.next();
                continue;
            }
            if !word.starts_with('-') {
                self.script(word, dir, from, depth);
            }
        }
    }

    /// One package script by name, as another runner takes it.
    pub(super) fn script(&mut self, name: &str, dir: &mut Option<String>, from: &str, depth: u32) {
        let name = name.split_whitespace().next().unwrap_or_default();
        if name.contains('*') || paths::is_built_at_run_time(name) {
            return self.unknown(from);
        }
        let words = ["run".to_owned(), name.to_owned()];
        self.package("npm", &words, dir, from, depth + 1);
    }
}
