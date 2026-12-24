//! Which backend a shell text starts, followed through the scripts of the repository.
use crate::git;
use crate::guard;
use crate::stack::find::joined;
use std::collections::BTreeSet;
use std::path::Path;

const DEPTH: u32 = 8;
/// A tool and the word that together on one line can start a backend.
const STARTS: [(&str, &str); 4] = [
    ("compose", "up"),
    ("docker-compose", "up"),
    ("hard-eng", "stack"),
    ("supabase", "start"),
];
/// Programs that take each of their words as one shell command.
const TEXT_RUNNERS: [&str; 2] = ["concurrently", "start-server-and-test"];
/// Programs that run the program after `--`.
const DASH_RUNNERS: [&str; 4] = ["doppler", "dotenv", "dotenvx", "infisical"];
/// Test runners whose config files can start a backend themselves.
const TEST_RUNNERS: [(&str, &[&str]); 2] = [
    (
        "playwright",
        &[
            "playwright.config.js",
            "playwright.config.mjs",
            "playwright.config.ts",
        ],
    ),
    (
        "vitest",
        &["vitest.config.js", "vitest.config.mjs", "vitest.config.ts"],
    ),
];
const SCRIPT_FILES: [&str; 6] = [".cjs", ".cts", ".js", ".mjs", ".mts", ".ts"];
const SHELLS: [&str; 6] = [".", "bash", "dash", "sh", "source", "zsh"];
const RUNTIMES: [&str; 6] = ["deno", "node", "python", "python3", "ts-node", "tsx"];
const TASK_RUNNERS: [(&str, &str); 4] = [
    ("make", "Makefile"),
    ("just", "justfile"),
    ("task", "Taskfile.yml"),
    ("mise", "mise.toml"),
];
const SUPABASE_VALUES: [&str; 10] = [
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
const COMPOSE_VALUES: [&str; 10] = [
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
}

/// A folder from the repository root; none when the path leaves it or is built at run time.
pub(crate) fn join(folder: &str, to: &str) -> Option<String> {
    if to.starts_with(['/', '~']) || to.contains(['$', '\u{e000}']) {
        return None;
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in to.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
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

fn names(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '-')
        .any(|one| one == word)
}

fn is_shell(path: &str, text: &str) -> bool {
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
}

impl<'a> Shell<'a> {
    pub(crate) fn new(top: &'a Path, files: &'a [String]) -> Shell<'a> {
        Shell {
            top,
            files,
            started: Started::default(),
            seen: BTreeSet::new(),
        }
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
        for words in guard::programs(text) {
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
        let name = first.rsplit('/').next().unwrap_or(first);
        let name = name.split('@').next().unwrap_or(name);
        let verb = rest.first().map_or("", String::as_str);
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
            name if TEXT_RUNNERS.contains(&name) => {
                for text in rest.iter().filter(|word| !word.starts_with('-')) {
                    // A word alone can be the name of a script of the package.
                    if text.contains(' ') {
                        self.run(text, dir.clone(), file, depth + 1);
                    } else {
                        let words = ["bun".to_owned(), "run".to_owned(), text.clone()];
                        self.package("bun", &words[1..], dir, file, depth + 1);
                    }
                }
            }
            "turbo" => {
                let tasks = rest.iter().take_while(|word| *word != "--");
                for task in tasks.filter(|word| !word.starts_with('-') && *word != "run") {
                    let words = ["--recursive".to_owned(), "run".to_owned(), task.clone()];
                    self.package("pnpm", &words, dir, file, depth + 1);
                }
            }
            "nx" | "lerna" => self.unknown(file),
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
            }
            "docker" => {
                let after = from_operand(rest, &DOCKER_VALUES);
                if let Some((command, after)) = after.split_first()
                    && command == "compose"
                {
                    self.compose(after);
                }
            }
            "docker-compose" => self.compose(rest),
            "bun" | "npm" | "pnpm" | "yarn" => self.package(name, rest, dir, file, depth),
            "make" | "just" | "task" => self.tasks(name, dir),
            "mise" if verb == "run" => self.tasks(name, dir),
            name if SHELLS.contains(&name) => {
                // A text given with -c is already among the programs.
                if !rest.iter().any(|word| word == "-c")
                    && let Some(path) = from_operand(rest, &["-o"]).first()
                {
                    self.file(path, dir, depth);
                }
            }
            name if RUNTIMES.contains(&name) => {
                let skipped = usize::from(verb == "run");
                let after = rest.get(skipped..).unwrap_or_default();
                if let Some(path) = from_operand(after, &[]).first() {
                    self.file(path, dir, depth);
                }
            }
            name if TEST_RUNNERS.iter().any(|(runner, _)| *runner == name) => {
                self.configs(name, dir);
            }
            _ if first.contains('/') || SCRIPT_FILES.iter().any(|end| first.ends_with(end)) => {
                self.file(first, dir, depth);
            }
            _ => {}
        }
    }

    fn after_dashes(&mut self, words: &[String], dir: &mut Option<String>, file: &str, depth: u32) {
        let at = words.iter().position(|word| word == "--");
        let after = at.and_then(|at| words.get(at + 1..));
        self.program(after.unwrap_or_default(), dir, file, depth);
    }

    fn configs(&mut self, runner: &str, dir: &Option<String>) {
        let found = TEST_RUNNERS.iter().find(|(name, _)| *name == runner);
        let (Some((_, configs)), Some(dir)) = (found, dir) else {
            return;
        };
        for config in *configs {
            let path = joined(dir, config);
            if let Some(text) = self.read(&path) {
                self.mention(&path, &text);
            }
        }
    }

    fn compose(&mut self, words: &[String]) {
        let command = from_operand(words, &COMPOSE_VALUES).first();
        self.started.appwrite |= command.is_some_and(|command| command == "up");
    }

    /// A file of the repository that a command runs.
    fn file(&mut self, path: &str, dir: &Option<String>, depth: u32) {
        let Some(path) = dir.as_ref().and_then(|dir| join(dir, path)) else {
            return;
        };
        let Some(text) = self.read(&path) else { return };
        if is_shell(&path, &text) {
            self.run(&text, dir.clone(), &path, depth + 1);
        } else {
            self.mention(&path, &text);
        }
    }

    /// A file that is not read as commands, with a line that names what would start a backend.
    fn mention(&mut self, path: &str, text: &str) {
        let starts = |line: &str| {
            STARTS
                .iter()
                .any(|(tool, verb)| names(line, tool) && names(line, verb))
        };
        if text.lines().any(starts) {
            self.unknown(path);
        }
    }

    fn tasks(&mut self, runner: &str, dir: &Option<String>) {
        let found = TASK_RUNNERS.iter().find(|(name, _)| *name == runner);
        let (Some((_, file)), Some(dir)) = (found, dir) else {
            return;
        };
        let path = joined(dir, file);
        if let Some(text) = self.read(&path) {
            self.mention(&path, &text);
        }
    }
}
