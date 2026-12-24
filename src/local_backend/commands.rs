//! Which backend a shell text starts, followed through the scripts of the repository.
use super::named;
use super::paths::{self, join};
use super::runners;
use crate::git;
use crate::guard;
use crate::stack::find::split;
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::rc::Rc;

pub(super) const DEPTH: u32 = 8;
/// A tool and the word that together on one line can start a backend.
pub(super) const STARTS: [(&str, &str); 4] = [
    ("compose", "up"),
    ("docker-compose", "up"),
    ("hard-eng", "stack"),
    ("supabase", "start"),
];
/// Programs that take each of their words as one shell command.
const TEXT_RUNNERS: [&str; 2] = ["concurrently", "start-server-and-test"];
/// Programs that run the program after `--`.
const DASH_RUNNERS: [&str; 4] = ["doppler", "dotenv", "dotenvx", "infisical"];
const SCRIPT_FILES: [&str; 6] = [".cjs", ".cts", ".js", ".mjs", ".mts", ".ts"];
const SHELLS: [&str; 6] = [".", "bash", "dash", "sh", "source", "zsh"];
const RUNTIMES: [&str; 7] = [
    "deno", "node", "python", "python3", "ruby", "ts-node", "tsx",
];
/// Runners of a program in a Python environment, and their flags with a value.
const ENVIRONMENTS: [&str; 5] = ["pdm", "pipenv", "poetry", "rye", "uv"];
const ENVIRONMENT_VALUES: [&str; 7] = [
    "--directory",
    "--env-file",
    "--extra",
    "--group",
    "--project",
    "--python",
    "--with",
];
/// The build tools write these, and they run only Gradle and Maven.
const BUILD_WRAPPERS: [&str; 2] = ["gradlew", "mvnw"];
const RUNTIME_VALUES: [&str; 5] = ["--env-file", "--import", "--loader", "--require", "-r"];
/// How `concurrently` and the like name a package script.
const SCRIPT_PREFIXES: [&str; 4] = ["bun:", "npm:", "pnpm:", "yarn:"];
pub(super) const SUPABASE_VALUES: [&str; 10] = [
    "--agent",
    "--dns-resolver",
    "--log-level",
    "--network-id",
    "--output",
    "--output-format",
    "--profile",
    "--project-ref",
    "--workdir",
    "-o",
];
const DOCKER_VALUES: [&str; 7] = [
    "--config",
    "--context",
    "--host",
    "--log-level",
    "-H",
    "-c",
    "-l",
];
pub(super) const COMPOSE_VALUES: [&str; 10] = [
    "--ansi",
    "--env-file",
    "--file",
    "--parallel",
    "--profile",
    "--progress",
    "--project-directory",
    "--project-name",
    "-f",
    "-p",
];

#[derive(Default)]
pub(crate) struct Started {
    pub supabase: bool,
    pub appwrite: bool,
    /// The pipeline file and each file that it includes.
    pub pipeline: BTreeSet<String>,
    /// Files that can start a backend in a way that is not read.
    pub unknown: BTreeSet<String>,
    /// True when a file that is not read as commands names a start.
    pub named: bool,
    /// Shell files that were read as commands.
    pub reached: BTreeSet<String>,
    /// Files that were read as sources or task files.
    pub read: BTreeSet<String>,
    /// True when the job can reach a file of the project.
    pub runs: bool,
    /// The jobs that can, by name.
    pub jobs: Vec<String>,
}

/// The place of the first word that is no flag and no value of one.
fn operand(words: &[String], with_values: &[&str]) -> Option<usize> {
    let mut at = 0;
    while let Some(word) = words.get(at) {
        if !word.starts_with('-') {
            return Some(at);
        }
        at += if with_values.contains(&word.as_str()) {
            2
        } else {
            1
        };
    }
    None
}

pub(super) fn from_operand<'w>(words: &'w [String], with_values: &[&str]) -> &'w [String] {
    let at = operand(words, with_values);
    at.and_then(|at| words.get(at..)).unwrap_or_default()
}

/// `NAME=value` before or between commands.
fn is_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    let name = name.strip_suffix('+').unwrap_or(name);
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The script file that a shell gets, or none with the text of `-c`.
fn shell_operand(words: &[String]) -> Result<Option<&String>, &[String]> {
    let mut at = 0;
    while let Some(word) = words.get(at) {
        if !word.starts_with(['-', '+']) {
            return Ok(Some(word));
        }
        let is_short = !word.starts_with("--");
        if is_short && word.contains('c') {
            return Err(words.get(at + 1..).unwrap_or_default());
        }
        at += if is_short && word.ends_with('o') {
            2
        } else {
            1
        };
    }
    Ok(None)
}

pub(super) fn names(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '-')
        .any(|one| one == word)
}

pub(super) fn is_shell(path: &str, text: &str) -> bool {
    let first = text.lines().next().unwrap_or_default();
    path.ends_with(".sh")
        || path.ends_with(".bash")
        || first.starts_with("#!")
            && ["sh", "bash", "zsh", "dash"]
                .iter()
                .any(|shell| names(first, shell))
}

pub(crate) struct Shell<'a> {
    top: &'a Path,
    pub(super) files: &'a [String],
    pub started: Started,
    seen: BTreeSet<(Option<String>, String)>,
    /// Files that were read as sources.
    pub(super) sources: BTreeSet<String>,
    known: Rc<HashSet<&'a str>>,
    /// The names of the packages of the repository, read when an import asks for one.
    pub(super) packages: Rc<OnceCell<Vec<String>>>,
}

impl<'a> Shell<'a> {
    pub(crate) fn new(top: &'a Path, files: &'a [String]) -> Shell<'a> {
        Shell {
            top,
            files,
            started: Started::default(),
            seen: BTreeSet::new(),
            sources: BTreeSet::new(),
            known: Rc::new(files.iter().map(String::as_str).collect()),
            packages: Rc::default(),
        }
    }

    /// A reader of the same repository that has started nothing yet.
    pub(super) fn fresh(&self) -> Shell<'a> {
        Shell {
            top: self.top,
            files: self.files,
            started: Started::default(),
            seen: BTreeSet::new(),
            sources: self.sources.clone(),
            known: Rc::clone(&self.known),
            packages: Rc::clone(&self.packages),
        }
    }

    pub(super) fn begin_job(&mut self) {
        // Each job is read in full, so that the same step of two jobs counts for both.
        self.seen.clear();
        self.started.runs = false;
    }

    pub(super) fn end_job(&mut self, job: &str, file: &str) {
        if self.started.runs {
            self.started.jobs.push(format!("the job {job} of {file}"));
        }
    }

    pub(super) fn has(&self, path: &str) -> bool {
        self.known.contains(path)
    }

    pub(super) fn unknown(&mut self, file: &str) {
        self.started.unknown.insert(file.to_owned());
    }

    pub(super) fn read(&self, path: &str) -> Option<String> {
        String::from_utf8(git::read_project_file(self.top, path)?).ok()
    }

    /// Reads a shell text that runs in the folder `dir`.
    pub(crate) fn run(&mut self, text: &str, dir: Option<String>, file: &str, depth: u32) {
        if depth > DEPTH {
            return self.unknown(file);
        }
        if !self.seen.insert((dir.clone(), text.to_owned())) {
            return;
        }
        let mut dir = dir;
        for words in guard::programs(&paths::expanded(text)) {
            self.program(&words, &mut dir, file, depth);
        }
    }

    pub(super) fn program(
        &mut self,
        words: &[String],
        dir: &mut Option<String>,
        file: &str,
        depth: u32,
    ) {
        let Some((first, rest)) = words.split_first() else {
            return;
        };
        if is_assignment(first) {
            return;
        }
        // A command that is a variable or the output of another one.
        if !first.contains('/') && paths::is_built_at_run_time(first) {
            return self.unknown(file);
        }
        let name = first.rsplit('/').next().unwrap_or(first);
        let name = name.split('@').next().unwrap_or(name);
        let verb = rest.first().map_or("", String::as_str);
        self.started.runs |= named::can_reach(name, rest);
        match name {
            "cd" | "pushd" => {
                if let Some(to) = from_operand(rest, &[]).first() {
                    *dir = dir.as_ref().and_then(|dir| join(dir, to));
                }
            }
            "bunx" | "npx" => {
                self.program(from_operand(rest, &["--package", "-p"]), dir, file, depth);
            }
            "mise" if matches!(verb, "exec" | "x") => self.after_dashes(rest, dir, file, depth),
            name if DASH_RUNNERS.contains(&name) => self.after_dashes(rest, dir, file, depth),
            "cross-env" | "xvfb-run" => {
                let after = from_operand(rest, &["-n", "-s", "--server-args", "--server-num"]);
                let after: Vec<String> = after
                    .iter()
                    .skip_while(|word| word.contains('='))
                    .cloned()
                    .collect();
                self.program(&after, dir, file, depth);
            }
            name if TEXT_RUNNERS.contains(&name) => self.texts(rest, dir, file, depth),
            name if runners::SCRIPT_RUNNERS.contains(&name) => {
                self.scripts(rest, dir, file, depth);
            }
            "turbo" => {
                let tasks = rest.iter().take_while(|word| *word != "--");
                for task in tasks.filter(|word| !word.starts_with('-') && *word != "run") {
                    let words = ["--recursive".to_owned(), "run".to_owned(), task.clone()];
                    self.package("pnpm", &words, dir, file, depth + 1);
                }
            }
            "nx" | "lerna" | "wireit" => self.unknown(file),
            name if ENVIRONMENTS.contains(&name) && verb == "run" => {
                let after = rest.get(1..).unwrap_or_default();
                let after = from_operand(after, &ENVIRONMENT_VALUES);
                self.program(after, dir, file, depth);
            }
            "hard-eng" if verb == "stack" => {
                let mut own = rest.iter().take_while(|word| *word != "--");
                if !own.any(|word| word == "--stop") {
                    self.started.supabase = true;
                    self.started.appwrite = true;
                }
            }
            "supabase" => {
                let command = from_operand(rest, &SUPABASE_VALUES).first();
                self.started.supabase |= command.is_some_and(|command| command == "start");
                if command.is_some_and(|command| paths::is_built_at_run_time(command)) {
                    self.unknown(file);
                }
            }
            "docker" => {
                let after = from_operand(rest, &DOCKER_VALUES);
                if let Some((command, after)) = after.split_first() {
                    if command == "compose" {
                        self.compose(after, file);
                    } else if paths::is_built_at_run_time(command) {
                        self.unknown(file);
                    }
                }
            }
            "docker-compose" => self.compose(rest, file),
            "deno" if verb == "task" => self.tasks(name, rest, dir, file, depth),
            "bun" | "npm" | "pnpm" | "yarn" => self.package(name, rest, dir, file, depth),
            "make" | "just" | "task" => self.tasks(name, rest, dir, file, depth),
            "mise" if matches!(verb, "r" | "run") => self.tasks("mise", rest, dir, file, depth),
            name if SHELLS.contains(&name) => match shell_operand(rest) {
                Ok(Some(path)) => self.file(path, dir, file, depth),
                // A text given with -c is already among the programs.
                Err(text) if text.first().is_some_and(|word| word == "\u{e000}") => {
                    self.unknown(file);
                }
                _ => {}
            },
            name if RUNTIMES.contains(&name) => self.runtime(rest, dir, file, depth),
            name if runners::is_test_runner(name) => self.configs(name, rest, dir, file, depth),
            _ if first.contains('/') || SCRIPT_FILES.iter().any(|end| first.ends_with(end)) => {
                self.file(first, dir, file, depth);
            }
            _ => self.unread_program(name, words, dir, file, depth),
        }
    }

    /// The commands that `concurrently` and the like get as words.
    fn texts(&mut self, words: &[String], dir: &mut Option<String>, file: &str, depth: u32) {
        for text in words.iter().filter(|word| !word.starts_with('-')) {
            let script = SCRIPT_PREFIXES
                .iter()
                .find_map(|prefix| text.strip_prefix(prefix));
            if let Some(script) = script {
                self.script(script, dir, file, depth);
            } else if text.contains(' ') {
                self.run(text, dir.clone(), file, depth + 1);
            } else {
                // A word alone can be the name of a script of the package.
                let words = ["run".to_owned(), text.clone()];
                self.package("bun", &words, dir, file, depth + 1);
            }
        }
    }

    fn runtime(&mut self, words: &[String], dir: &Option<String>, file: &str, depth: u32) {
        let verb = words.first().map_or("", String::as_str);
        let after = words.get(usize::from(verb == "run")..).unwrap_or_default();
        if let [flag, code, ..] = after
            && ["-c", "-e", "-p", "--eval", "--print"].contains(&flag.as_str())
        {
            return self.mention(file, code);
        }
        if let Some(path) = from_operand(after, &RUNTIME_VALUES).first() {
            self.file(path, dir, file, depth);
        }
    }

    fn after_dashes(&mut self, words: &[String], dir: &mut Option<String>, file: &str, depth: u32) {
        let at = words.iter().position(|word| word == "--");
        let after = at.and_then(|at| words.get(at + 1..));
        self.program(after.unwrap_or_default(), dir, file, depth);
    }

    fn compose(&mut self, words: &[String], file: &str) {
        let command = from_operand(words, &COMPOSE_VALUES).first();
        self.started.appwrite |= command.is_some_and(|command| command == "up");
        if command.is_some_and(|command| paths::is_built_at_run_time(command)) {
            self.unknown(file);
        }
    }

    /// The files that a command of `from` runs by this path or pattern.
    fn file(&mut self, path: &str, dir: &Option<String>, from: &str, depth: u32) {
        let base = split(path).1;
        let is_others = path.split('/').any(|part| part == "node_modules");
        if paths::is_outside(path) || is_others {
            return;
        }
        self.started.runs = true;
        if BUILD_WRAPPERS.contains(&base) {
            return;
        }
        let Some(full) = dir.as_ref().and_then(|dir| join(dir, path)) else {
            // A tool of the machine also stands behind a variable, so only a file of this kind counts.
            let can_be_own = paths::is_script(path)
                || paths::is_built_at_run_time(base)
                || self.files.iter().any(|file| split(file).1 == base);
            if can_be_own {
                self.unknown(from);
            }
            return;
        };
        let Some((start, rest)) = full.split_once('*') else {
            return self.one_file(&full, dir, from, depth);
        };
        let end = rest.rsplit('*').next().unwrap_or_default();
        let matches: Vec<&String> = self
            .files
            .iter()
            .filter(|file| file.starts_with(start) && file.ends_with(end))
            .collect();
        if matches.is_empty() {
            return self.unknown(from);
        }
        for file in matches {
            self.one_file(file, dir, from, depth);
        }
    }

    fn one_file(&mut self, path: &str, dir: &Option<String>, from: &str, depth: u32) {
        let Some(text) = self.read(path) else {
            // A script that is made at run time, or a file that is not text.
            if self.has(path) || paths::is_script(path) {
                self.unknown(from);
            }
            return;
        };
        if is_shell(path, &text) {
            self.started.reached.insert(path.to_owned());
            let text = paths::with_own_folder(&text, path);
            self.run(&text, dir.clone(), path, depth + 1);
        } else {
            self.source(path, &text, dir, depth + 1);
        }
    }

    /// A text that is not read as commands, with a line that names what would start a backend.
    pub(super) fn mention(&mut self, path: &str, text: &str) {
        let starts = |line: &str| {
            STARTS
                .iter()
                .any(|(tool, verb)| names(line, tool) && names(line, verb))
        };
        if text.lines().any(starts) {
            self.named(path);
        }
    }
}
