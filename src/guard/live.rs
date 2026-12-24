use super::deploy::started;
use super::options::{Argument, Form, scan};
use super::shell::{Call, RUN_TIME, Reading, Word};
use super::{Refusal, unwrap};
use std::collections::BTreeSet;

const LOADERS: [&str; 4] = ["dotenv", "dotenv-cli", "dotenvx", "env-cmd"];
const MANAGERS: [&str; 4] = ["npm", "pnpm", "yarn", "bun"];
/// Programs whose first operand is a script, with the options that hold one instead.
const RUNNERS: [(&str, &str, &[&str]); 23] = [
    ("node", "rC", &["-e", "-p", "--eval", "--print"]),
    ("nodemon", "rewdx", &["-x", "--exec"]),
    ("bun", "r", &["-e", "-p", "--eval", "--print"]),
    ("tsx", "rC", &["-e", "-p", "--eval", "--print"]),
    ("ts-node", "rPOCITD", &["-e", "-p", "--eval", "--print"]),
    ("vite-node", "rc", &[]),
    ("babel-node", "r", &["-e", "-p", "--eval", "--print"]),
    ("deno", "cr", &[]),
    ("dart", "D", &[]),
    ("python", "WXm", &["-c"]),
    ("python2", "WXm", &["-c"]),
    ("python3", "WXm", &["-c"]),
    ("ruby", "Ir", &["-e"]),
    ("perl", "Im", &["-e", "-E"]),
    ("php", "dc", &["-r"]),
    ("sh", "oO", &["-c"]),
    ("bash", "oO", &["-c"]),
    ("zsh", "o", &["-c"]),
    ("dash", "o", &["-c"]),
    ("psql", "cdfFhLopPRTUv", &["-c", "--command"]),
    ("mysql", "euhPDS", &["-e", "--execute"]),
    ("mariadb", "euhPDS", &["-e", "--execute"]),
    ("mongosh", "fup", &["--eval"]),
];
const LONG: [&str; 18] = [
    "env-file",
    "env-file-if-exists",
    "require",
    "import",
    "loader",
    "experimental-loader",
    "conditions",
    "cwd",
    "filter",
    "config",
    "import-map",
    "project",
    "tsconfig",
    "rcfile",
    "init-file",
    "dbname",
    "host",
    "username",
];
const LIVE: [&str; 4] = ["prod", "production", "prd", "live"];
const DATABASES: [&str; 4] = ["psql", "mysql", "mariadb", "mongosh"];
const DATABASE_LONG: [&str; 13] = [
    "command", "file", "execute", "eval", "host", "port", "user", "username", "database", "dbname",
    "variable", "set", "output",
];
/// Commands inside a text for a database that run a file.
const INCLUDES: [&str; 6] = [
    "\\i ",
    "\\ir ",
    "\\include ",
    "\\include_relative ",
    "\\. ",
    "source ",
];
/// Options of a program that loads values, whose next word is a value and no script.
const LOADED: [&str; 17] = [
    "-e",
    "-f",
    "-p",
    "-r",
    "-v",
    "--account",
    "--directory",
    "--env",
    "--env-file",
    "--environments",
    "--extra",
    "--file",
    "--group",
    "--project",
    "--python",
    "--with",
    "--with-requirements",
];
/// Words with which a text for a database can change it.
const WRITES: [&str; 20] = [
    "insert", "update", "delete", "truncate", "drop", "alter", "create", "replace", "merge",
    "grant", "revoke", "call", "do", "copy", "into", "nextval", "setval", "execute", "import",
    "load",
];
/// The start of the name of a function that writes, such as `deleteMany` or `delete_old_rows`.
const WRITERS: [&str; 11] = [
    "insert",
    "update",
    "delete",
    "drop",
    "replace",
    "remove",
    "rename",
    "save",
    "bulkwrite",
    "findoneand",
    "findandmodify",
];
/// Own commands of a program that run no code of the project.
const OWN_COMMANDS: [(&str, &[&str]); 2] = [
    (
        "bun",
        &[
            "a",
            "add",
            "audit",
            "build",
            "c",
            "ci",
            "create",
            "i",
            "info",
            "init",
            "install",
            "link",
            "outdated",
            "patch",
            "patch-commit",
            "pm",
            "publish",
            "remove",
            "rm",
            "unlink",
            "update",
            "upgrade",
            "why",
        ],
    ),
    (
        "dart",
        &[
            "analyze",
            "compile",
            "create",
            "devtools",
            "doc",
            "fix",
            "format",
            "info",
            "install",
            "installed",
            "language-server",
            "pub",
            "uninstall",
        ],
    ),
];
/// Options with which a program reads a script and runs nothing.
const READS: [(&str, &[&str]); 7] = [
    ("node", &["-c", "--check"]),
    ("php", &["-l"]),
    ("ruby", &["-c"]),
    ("sh", &["-n"]),
    ("bash", &["-n"]),
    ("zsh", &["-n"]),
    ("dash", &["-n"]),
];
/// Words of a runner before its script.
const STEPS: [&str; 3] = ["run", "watch", "script"];

#[derive(Debug, Clone, PartialEq)]
pub enum Script {
    /// Its text stands in the command.
    Inline,
    /// Its name or its folder is built at run time.
    Hidden,
    /// Named by a module, not by a file.
    Module,
    File {
        folder: String,
        path: String,
    },
}

/// The scripts of one command text, and whether it reads a file with production values.
#[derive(Default)]
pub(super) struct Live {
    file: Option<String>,
    folder: Option<String>,
    package: Option<String>,
    /// The folder in which Bun starts in the mode for production.
    mode: Option<String>,
    is_folder_hidden: bool,
    /// Set for all later commands.
    is_mode_kept: bool,
    scripts: Vec<Script>,
    packaged: Vec<Packed>,
}

/// A script of a package by its name.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Packed {
    pub folder: String,
    pub name: String,
    /// The package of the workspace, by its name, its folder or a pattern. Empty for all of them.
    pub package: Option<String>,
    pub is_deno: bool,
}

pub(super) struct Ask<'a> {
    /// The folder and the text of each script that such a name can mean.
    pub packaged: &'a dyn Fn(&Packed) -> Vec<(String, String)>,
    /// If a folder holds a file.
    pub has: &'a dyn Fn(&str, &str) -> bool,
    pub unmerged: &'a dyn Fn(&Script) -> Option<String>,
}

impl Live {
    pub(super) fn keep(&mut self, reading: &Reading) {
        self.look(&reading.kept);
        self.is_mode_kept |= reading.kept.iter().any(is_mode);
    }

    pub(super) fn see(&mut self, made: &Call) {
        let mut call = made.clone();
        unwrap(&mut call, &mut Vec::new());
        self.look(&call.assignments);
        self.start(&call, &call.words);
    }

    fn look<'w>(&mut self, words: impl IntoIterator<Item = &'w Word>) {
        let ends = |c: char| c.is_whitespace() || "=,;|&()<>'\"`".contains(c);
        let mut parts = words
            .into_iter()
            .flat_map(|word| [&word.text, &word.source])
            .flat_map(|text| text.split(ends));
        if self.file.is_none() {
            self.file = parts.find(|part| is_production(part)).map(str::to_owned);
        }
    }

    fn start(&mut self, call: &Call, words: &[Word]) {
        let Some((first, rest)) = words.split_first() else {
            return;
        };
        let path = &*first.text;
        let name = super::program(path);
        if LOADERS.contains(&name) {
            self.look(rest);
            let is_choice = |word: &Word| ["-c", "-e", "--environments"].contains(&&*word.text);
            let after = rest.iter().skip_while(|word| !is_choice(word)).nth(1);
            if let Some(word) = after.filter(|word| LIVE.contains(&&*word.text)) {
                self.file.get_or_insert_with(|| word.text.clone());
            }
            let is_mark = |word: &Word| word.text == "--";
            let at = rest.iter().position(is_mark).map(|at| at + 1);
            let at = at.or_else(|| first_run(rest));
            return self.start(call, at.and_then(|at| rest.get(at..)).unwrap_or_default());
        }
        self.look(options(rest));
        match name {
            "source" | "." => self.look(rest.first()),
            "eval" => self.look(rest),
            "cd" | "pushd" => self.enter(rest.iter().find(|word| !word.text.starts_with('-'))),
            "uv" | "poetry" | "pipenv" | "op" => {
                let at = first_run(rest);
                self.start(call, at.and_then(|at| rest.get(at..)).unwrap_or_default());
            }
            _ if name.starts_with("python3.") => self.run(call, "python3", rest),
            _ if MANAGERS.contains(&name) || ["npx", "bunx", "pnpx"].contains(&name) => {
                self.manage(call, name, rest);
            }
            _ if RUNNERS.iter().any(|(runner, ..)| *runner == name) => self.run(call, name, rest),
            _ if is_own_file(path) => self.file(path),
            _ => {}
        }
    }

    fn enter(&mut self, folder: Option<&Word>) {
        let folder = folder.map_or("~", |word| &*word.text);
        self.is_folder_hidden |= folder.contains(RUN_TIME) || folder.starts_with('~');
        self.folder = Some(match &self.folder {
            Some(before) if !folder.starts_with('/') => format!("{before}/{folder}"),
            _ => folder.to_owned(),
        });
    }

    /// The folder and the package of the workspace that the options of a package manager name.
    fn manage(&mut self, call: &Call, name: &str, words: &[Word]) {
        let form = Form {
            values: match name {
                "bun" => "rF",
                "npm" => "Cw",
                _ => "CF",
            },
            long: &["env-file", "filter", "cwd", "dir", "prefix", "workspace"],
            ..Form::default()
        };
        let (before, at) = scan(words, form, true);
        let rest = words.get(at..).unwrap_or_default();
        let is_run = |word: &Word| ["run", "run-script"].contains(&&*word.text);
        // npm takes its options also after the name of the script.
        let (after, _) = match rest.split_first() {
            _ if name == "npm" => scan(rest, form, false),
            Some((step, rest)) if is_run(step) => scan(rest, form, true),
            _ => (Vec::new(), 0),
        };
        let (folder, package) = (self.folder.clone(), self.package.clone());
        for argument in before.iter().chain(&after) {
            match argument {
                Argument::Value(option, value) => match &**option {
                    "-C" | "--cwd" | "--dir" | "--prefix" => self.enter(Some(value)),
                    "-F" | "-w" | "--filter" | "--workspace" => {
                        self.package = Some(value.text.clone());
                    }
                    _ => {}
                },
                Argument::Flag(option)
                    if ["-r", "--recursive", "--workspaces", "--ws"].contains(&&**option) =>
                {
                    self.package = Some(String::new());
                }
                _ => {}
            }
        }
        if let [first, package, ..] = rest
            && (name, &*first.text) == ("yarn", "workspace")
        {
            self.package = Some(package.text.clone());
        }
        if name == "bun" {
            self.look_at_mode(call);
        }
        self.managed(call, name, words, form);
        (self.folder, self.package) = (folder, package);
    }

    /// A package manager starts a script of the package, a program, or with Bun a file.
    fn managed(&mut self, call: &Call, name: &str, words: &[Word], form: Form) {
        let (_, at) = scan(words, form, true);
        let rest = words.get(at..).unwrap_or_default();
        let step = rest.first().map_or("", |word| &*word.text);
        if name == "bun" && !["run", "x"].contains(&step) {
            return self.run(call, name, words);
        }
        if ["run", "run-script"].contains(&step) {
            let rest = rest.get(1..).unwrap_or_default();
            let (_, at) = scan(rest, form, true);
            let Some(script) = rest.get(at) else {
                return;
            };
            if name == "bun" && is_own_file(&script.text) {
                self.file(&script.text);
            } else {
                self.package(&script.text);
            }
        } else if let Some((program, rest)) = started(name, words) {
            let words: Vec<Word> = std::iter::once(Word::plain(&program))
                .chain(rest.iter().cloned())
                .collect();
            if runs(&program) || LOADERS.contains(&&*program) {
                self.start(call, &words);
            } else {
                self.package(&program);
            }
        } else if ["test", "start", "stop", "restart"].contains(&step) {
            self.package(step);
        }
    }

    fn package(&mut self, script: &str) {
        if script.contains(RUN_TIME) {
            self.scripts.push(Script::Hidden);
        } else {
            self.packaged.push(Packed {
                folder: self.folder.clone().unwrap_or_default(),
                name: script.to_owned(),
                package: self.package.clone(),
                is_deno: false,
            });
        }
    }

    fn file(&mut self, path: &str) {
        let is_hidden = self.is_folder_hidden && !path.starts_with('/');
        self.scripts.push(if path.contains(RUN_TIME) || is_hidden {
            Script::Hidden
        } else {
            Script::File {
                folder: self.folder.clone().unwrap_or_default(),
                path: path.to_owned(),
            }
        });
    }

    fn run(&mut self, call: &Call, name: &str, words: &[Word]) {
        let Some((_, values, inline)) = RUNNERS.iter().find(|(runner, ..)| *runner == name) else {
            return;
        };
        let form = Form {
            values,
            long: &LONG,
            ..Form::default()
        };
        let is_database = DATABASES.contains(&name);
        let holds = |word: &Word, option: &str| {
            let short = option.strip_prefix('-').filter(|own| own.len() == 1);
            let letters = word.text.strip_prefix('-');
            let letters = letters.filter(|own| !own.starts_with('-'));
            word.text == option
                || word
                    .text
                    .split_once('=')
                    .is_some_and(|(own, _)| own == option)
                || short.is_some_and(|own| letters.is_some_and(|all| all.contains(own)))
        };
        if is_database {
            return self.database(call, name, words, inline);
        }
        let (mut arguments, mut at) = scan(words, form, true);
        while let Some(step) = words.get(at)
            && STEPS.contains(&&*step.text)
        {
            let (more, next) = scan(words.get(at + 1..).unwrap_or_default(), form, true);
            arguments.extend(more);
            at += 1 + next;
        }
        let before = words.get(..at).unwrap_or_default();
        let is_inline = |word: &Word| inline.iter().any(|option| holds(word, option));
        let is_module = |one: &Argument| matches!(one, Argument::Value(name, _) if name == "-m");
        let script = words.get(at).map(|word| &*word.text);
        let reads = READS.iter().find(|(own, _)| *own == name);
        if reads.is_some_and(|(_, all)| {
            let is_read = |word: &Word| all.iter().any(|option| holds(word, option));
            before.iter().any(is_read)
        }) {
            return;
        }
        if super::SHELLS.contains(&name) {
            // The guard reads the text of a shell itself.
            if before.iter().any(is_inline) {
            } else if let Some(path) = script {
                self.file(path);
            } else {
                self.given(call);
            }
        } else if before.iter().any(is_inline) {
            self.scripts.push(Script::Inline);
        } else if name.starts_with("python") && arguments.iter().any(is_module) {
            self.scripts.push(Script::Module);
        } else {
            match script {
                Some("-") | None if !call.files.is_empty() => self.given(call),
                Some("-") => self.scripts.push(Script::Inline),
                Some("eval" | "repl") if name == "deno" => self.scripts.push(Script::Inline),
                Some("task") if name == "deno" => {
                    let rest = words.get(at + 1..).unwrap_or_default();
                    let (_, at) = scan(rest, form, true);
                    if let Some(task) = rest.get(at) {
                        self.package(&task.text);
                        if let Some(packed) = self.packaged.last_mut() {
                            packed.is_deno = true;
                        }
                    }
                }
                Some(word)
                    if name == "deno"
                        && !is_file(word)
                        && !before.iter().any(|word| word.text == "run") => {}
                Some(word)
                    if ["bun", "dart"].contains(&name)
                        && !is_file(word)
                        && !word.contains(RUN_TIME) =>
                {
                    self.command(name, word, words.get(..at));
                }
                Some(path) if is_installed(path) => {}
                Some(path) => self.file(path),
                None if before.iter().any(|word| is_question(&word.text)) => {}
                None => self.scripts.push(Script::Inline),
            }
        }
    }

    fn given(&mut self, call: &Call) {
        let files = call.files.iter().map(|word| &*word.text);
        let files = files.filter(|path| !path.starts_with("/dev/"));
        files.for_each(|path| self.file(path));
    }

    /// Bun reads the file of the mode by itself.
    fn look_at_mode(&mut self, call: &Call) {
        if self.is_mode_kept || call.assignments.iter().any(is_mode) {
            self.mode = Some(self.folder.clone().unwrap_or_default());
        }
    }

    /// A word after `bun` or `dart` that names no file.
    fn command(&mut self, name: &str, word: &str, before: Option<&[Word]>) {
        let is_run = before.is_some_and(|all| all.iter().any(|one| one.text == "run"));
        let own = OWN_COMMANDS.iter().find(|(own, _)| *own == name);
        if !is_run && own.is_some_and(|(_, all)| all.contains(&word)) {
            return;
        }
        if name == "bun" && !["test", "repl", "exec"].contains(&word) {
            self.package(word);
        } else {
            self.scripts.push(match word {
                "repl" | "exec" => Script::Inline,
                _ => Script::Module,
            });
        }
    }

    /// Counts only a text that can change rows, because a read is no change of live data.
    fn database(&mut self, call: &Call, name: &str, words: &[Word], inline: &[&str]) {
        let runner = RUNNERS.iter().find(|(runner, ..)| *runner == name);
        let form = Form {
            values: runner.map_or("", |(_, values, _)| values),
            long: &DATABASE_LONG,
            ..Form::default()
        };
        let (arguments, _) = scan(words, form, false);
        let fed = call.input.iter().chain(call.piped.iter().flatten());
        let mut texts: Vec<&Word> = fed.collect();
        let mut has_address = false;
        for argument in &arguments {
            match argument {
                Argument::Value(option, text) if inline.contains(&&**option) => texts.push(text),
                Argument::Value(option, path) if ["-f", "--file"].contains(&&**option) => {
                    self.file(&path.text);
                }
                Argument::Operand(path) if name == "mongosh" => {
                    if has_address || is_file_of_code(&path.text) {
                        self.file(&path.text);
                    }
                    has_address = true;
                }
                _ => {}
            }
        }
        for text in texts {
            if text.text.contains(RUN_TIME) {
                self.scripts.push(Script::Hidden);
            } else if writes(&text.text) {
                self.scripts.push(Script::Inline);
            }
            included(&text.text)
                .into_iter()
                .for_each(|path| self.file(path));
        }
        self.given(call);
    }

    pub(super) fn refusal(self, ask: &Ask) -> Option<Refusal> {
        let of_mode = || file_of_mode(self.mode.as_ref()?, ask);
        let mut file = self.file.clone().or_else(of_mode);
        let mut scripts = self.scripts;
        for wanted in &self.packaged {
            let found = packaged(wanted, self.is_mode_kept, ask, &mut BTreeSet::new());
            file = file.or(found.file.filter(|_| !found.folders.is_empty()));
            scripts.extend(found.folders.into_iter().map(|folder| Script::File {
                folder,
                path: PACKAGE.to_owned(),
            }));
        }
        let file = file?;
        let why = scripts.iter().find_map(ask.unmerged)?;
        Some(Refusal::Merge(format!(
            "This run uses the production values of `{file}`, and {why}. A script that can change live data runs only from the merged base branch, with nothing else in the folder. Merge the script first, then run it in a clean checkout of the base branch. Compare the rows before and after with `hard-eng rows`. To try the script, give it local or test values."
        )))
    }
}

/// The file that Bun reads by itself in the mode for production.
fn file_of_mode(folder: &str, ask: &Ask) -> Option<String> {
    let names = [".env.production.local", ".env.production"];
    let found = names.into_iter().find(|name| (ask.has)(folder, name))?;
    Some(found.to_owned())
}

const PACKAGE: &str = "package.json";

/// What the scripts of packages do.
#[derive(Default)]
struct Packaged {
    /// The packages in which it starts a script of the project.
    folders: Vec<String>,
    /// The file with production values that it names.
    file: Option<String>,
}

fn packaged(wanted: &Packed, is_live: bool, ask: &Ask, seen: &mut BTreeSet<Packed>) -> Packaged {
    let mut found = Packaged::default();
    if !seen.insert(wanted.clone()) {
        return found;
    }
    for (folder, text) in (ask.packaged)(wanted) {
        let mut inner = Live {
            folder: Some(folder.clone()),
            is_mode_kept: is_live,
            ..Live::default()
        };
        let mut texts = vec![text];
        while let Some(text) = texts.pop() {
            let Ok(reading) = super::shell::read(&text) else {
                continue;
            };
            inner.keep(&reading);
            for call in &reading.calls {
                let mut call = call.clone();
                call.piped = reading.piped(call.at);
                call.files.extend(reading.poured(call.at));
                inner.see(&call);
                unwrap(&mut call, &mut texts);
                if let Some((first, rest)) = call.words.split_first()
                    && super::SHELLS.contains(&super::program(&first.text))
                {
                    texts.extend(super::shell_text(rest, &call.input));
                }
            }
        }
        let of_mode = || file_of_mode(inner.mode.as_ref()?, ask);
        let file = inner.file.clone().or_else(of_mode);
        found.file = found.file.or(file);
        if !inner.scripts.is_empty() {
            found.folders.push(folder);
        }
        for next in &inner.packaged {
            let next = packaged(next, inner.is_mode_kept, ask, seen);
            found.folders.extend(next.folders);
            found.file = found.file.or(next.file);
        }
    }
    found
}

/// The first word that starts a script, past the options and their values.
fn first_run(words: &[Word]) -> Option<usize> {
    let mut is_value = false;
    words.iter().position(|word| {
        let is_skipped = is_value || word.text.starts_with('-');
        is_value = !is_value && LOADED.contains(&&*word.text);
        !is_skipped && runs(&word.text)
    })
}

/// If the words set the mode for production.
fn is_mode(word: &Word) -> bool {
    let value = word.source.strip_prefix("NODE_ENV=");
    value.is_some_and(|value| value.trim_matches(['"', '\'']) == "production")
}

/// The files that a text for a database runs.
fn included(text: &str) -> Vec<&str> {
    text.split(['\n', ';'])
        .filter_map(|part| {
            let part = part.trim();
            let path = INCLUDES.iter().find_map(|word| part.strip_prefix(word))?;
            Some(path.trim().trim_matches(['"', '\'']))
        })
        .collect()
}

/// If `copy` in the text after it only reads rows. What it reads them with is judged by its own words.
fn is_read_by_copy(after: &str) -> bool {
    let mut depth = 0_u32;
    let mut word = String::new();
    let mut is_to = false;
    for c in after.chars().chain([' ']) {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c.to_ascii_lowercase());
            continue;
        }
        if is_to && (!word.is_empty() || !c.is_whitespace()) {
            return word != "program";
        }
        if depth == 0 {
            match &*word {
                "to" => is_to = true,
                "from" => return false,
                _ if c == ';' => return false,
                _ => {}
            }
        }
        word.clear();
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    false
}

/// If a text for a database holds a word that writes, or calls a function with such a name.
pub(super) fn writes(text: &str) -> bool {
    let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut left = text;
    while let Some(from) = left.find(is_part) {
        let word = left.get(from..).unwrap_or_default();
        let to = word.find(|c| !is_part(c)).unwrap_or(word.len());
        left = word.get(to..).unwrap_or_default();
        let word = word.get(..to).unwrap_or_default().to_ascii_lowercase();
        let is_call = left.trim_start().starts_with('(');
        // `replace(a, b, c)` gives a new text.
        let is_write = if is_call && word == "replace" || word == "copy" && is_read_by_copy(left) {
            false
        } else {
            WRITES.contains(&&*word)
                || is_call && WRITERS.iter().any(|start| word.starts_with(start))
        };
        if is_write {
            return true;
        }
    }
    false
}

fn is_question(word: &str) -> bool {
    ["-v", "-V", "-h", "--version", "--help"].contains(&word)
}

fn runs(word: &str) -> bool {
    let name = super::program(word);
    name.starts_with("python3.")
        || MANAGERS.contains(&name)
        || RUNNERS.iter().any(|(runner, ..)| *runner == name)
        || is_own_file(word)
}

fn is_installed(path: &str) -> bool {
    path.contains("node_modules/")
        || path.contains("venv/")
        || ["/usr/", "/opt/", "/bin/", "/sbin/"]
            .iter()
            .any(|folder| path.starts_with(folder))
}

fn is_file_of_code(path: &str) -> bool {
    [".js", ".mjs", ".cjs", ".ts"]
        .iter()
        .any(|ending| path.ends_with(ending))
}

/// A program by its path, or a file with the ending of a script.
fn is_own_file(path: &str) -> bool {
    !is_installed(path) && is_file(path)
}

fn is_file(path: &str) -> bool {
    let endings = [
        "js", "mjs", "cjs", "ts", "mts", "cts", "tsx", "jsx", "py", "rb", "sh", "dart", "php", "pl",
    ];
    let name = super::program(path);
    let has_ending = name
        .rsplit_once('.')
        .is_some_and(|(_, ending)| endings.contains(&ending));
    has_ending || path.contains('/')
}

/// The words that name a file of values: an option about `env` and the word after it.
fn options(words: &[Word]) -> impl Iterator<Item = &Word> {
    let is_named = |word: &Word| {
        let name = word.text.split('=').next().unwrap_or_default();
        name.starts_with("--env") || name.starts_with("--dart-define-from-file")
    };
    let before = std::iter::once(false).chain(words.iter().map(is_named));
    words
        .iter()
        .zip(before)
        .filter(move |(word, after)| *after || is_named(word))
        .map(|(word, _)| word)
}

/// A file with the values of an environment, by its name or by its folder.
fn is_production(path: &str) -> bool {
    let mut parts = path.rsplit('/').map(str::to_ascii_lowercase);
    let name = parts.next().unwrap_or_default();
    let folders: Vec<String> = parts.take(2).collect();
    let holds = |text: &str, names: &[&str]| {
        text.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|part| names.contains(&part))
    };
    let is_env = holds(&name, &["env", "envrc"])
        || folders
            .iter()
            .any(|folder| holds(folder, &["env", "envs", "environment", "environments"]));
    let is_live = |text: &str| holds(text, &LIVE) && !holds(text, &["non", "pre"]);
    is_env
        && !holds(&name, &["example", "sample", "template", "dist"])
        && (is_live(&name) || folders.iter().any(|folder| is_live(folder)))
}
