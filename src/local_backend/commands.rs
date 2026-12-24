//! Which backend a shell text starts, followed through the scripts of the repository.
use crate::git;
use crate::guard;
use crate::stack::find::{joined, split, upward};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

const DEPTH: u32 = 8;
const PACKAGE: &str = "package.json";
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
const FOLDER_FLAGS: [&str; 4] = ["--cwd", "--dir", "--prefix", "-C"];
const WORKSPACE_FLAGS: [&str; 4] = ["--filter", "--workspace", "-F", "-w"];
const EVERY_WORKSPACE: [&str; 3] = ["--recursive", "--workspaces", "-r"];

#[derive(Default)]
pub(crate) struct Started {
    pub supabase: bool,
    pub appwrite: bool,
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

fn from_operand<'w>(words: &'w [String], with_values: &[&str]) -> &'w [String] {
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
    files: &'a [String],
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

    fn unknown(&mut self, file: &str) {
        self.started.unknown.insert(file.to_owned());
    }

    fn read(&self, path: &str) -> Option<String> {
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

    fn program(&mut self, words: &[String], dir: &mut Option<String>, file: &str, depth: u32) {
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
            "mise" if matches!(verb, "exec" | "x") => {
                let at = rest.iter().position(|word| word == "--");
                let after = at.and_then(|at| rest.get(at + 1..));
                self.program(after.unwrap_or_default(), dir, file, depth);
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
            "make" | "just" | "task" | "mise" => self.tasks(name, dir),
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
            _ if first.contains('/') => self.file(first, dir, depth),
            _ => {}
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

    /// A file that is not read as commands, and names what would start a backend.
    fn mention(&mut self, path: &str, text: &str) {
        let supabase = names(text, "supabase") && names(text, "start");
        let stack = names(text, "hard-eng") && names(text, "stack");
        let compose = names(text, "compose") && names(text, "up");
        if supabase || stack || compose {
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

    /// The `package.json` files that a script call can mean, with their folders.
    fn manifests(&self, folder: Option<&str>) -> Vec<(String, Value)> {
        let found: Vec<String> = match folder {
            Some(folder) => upward(folder)
                .map(|at| joined(at, PACKAGE))
                .find(|path| self.files.contains(path))
                .into_iter()
                .collect(),
            None => self
                .files
                .iter()
                .filter(|path| split(path).1 == PACKAGE)
                .cloned()
                .collect(),
        };
        found
            .iter()
            .filter_map(|path| {
                let manifest = serde_json::from_str(&self.read(path)?).ok()?;
                Some((split(path).0.to_owned(), manifest))
            })
            .collect()
    }

    fn package(
        &mut self,
        tool: &str,
        words: &[String],
        dir: &mut Option<String>,
        file: &str,
        depth: u32,
    ) {
        let mut folder = dir.clone();
        let mut is_every = false;
        let mut operands = Vec::new();
        let mut at = 0;
        while let Some(word) = words.get(at) {
            if word == "--" {
                break;
            }
            let (flag, value) = match word.split_once('=') {
                Some((flag, value)) => (flag, Some(value)),
                None => (word.as_str(), None),
            };
            let takes_value = FOLDER_FLAGS.contains(&flag) || WORKSPACE_FLAGS.contains(&flag);
            if FOLDER_FLAGS.contains(&flag) {
                let to = value.or_else(|| words.get(at + 1).map(String::as_str));
                folder = folder.and_then(|folder| join(&folder, to?));
            }
            is_every |= WORKSPACE_FLAGS.contains(&flag) || EVERY_WORKSPACE.contains(&flag);
            if !word.starts_with('-') {
                operands.push(at);
            }
            at += if takes_value && value.is_none() { 2 } else { 1 };
        }
        let mut operands = operands.into_iter();
        let Some(mut at) = operands.next() else {
            return;
        };
        let mut name = words.get(at).map_or("", String::as_str);
        if matches!(name, "x" | "dlx" | "exec") {
            let after = words.get(at + 1..).unwrap_or_default();
            let after = after.iter().skip_while(|word| *word == "--");
            let after: Vec<String> = after.cloned().collect();
            return self.program(from_operand(&after, &[]), &mut folder, file, depth);
        }
        if name == "workspace" {
            is_every = true;
            operands.next();
        }
        if matches!(name, "run" | "run-script" | "workspace") {
            let Some(next) = operands.next() else { return };
            at = next;
            name = words.get(at).map_or("", String::as_str);
        } else if tool == "npm" && !matches!(name, "restart" | "start" | "stop" | "t" | "test")
            || tool == "bun" && name == "test"
        {
            return;
        }
        if name == "t" {
            name = "test";
        }
        if folder.is_none() && !is_every {
            return self.unknown(file);
        }
        let folder = folder.filter(|_| !is_every);
        let mut is_script = false;
        for (at, manifest) in self.manifests(folder.as_deref()) {
            let script = |name: &str| manifest.get("scripts")?.get(name)?.as_str();
            let Some(body) = script(name) else { continue };
            is_script = true;
            let path = joined(&at, PACKAGE);
            if let Some(before) = script(&format!("pre{name}")) {
                self.run(before, Some(at.clone()), &path, depth + 1);
            }
            self.run(body, Some(at.clone()), &path, depth + 1);
        }
        // With no script of that name these tools run a program of the packages.
        if !is_script {
            self.program(words.get(at..).unwrap_or_default(), dir, file, depth);
        }
    }
}
