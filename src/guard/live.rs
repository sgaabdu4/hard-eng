use super::deploy::started;
use super::options::{Argument, Form, scan};
use super::shell::{Call, RUN_TIME, Reading, Word};
use super::{Refusal, unwrap};
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use std::collections::BTreeSet;
use std::path::Path;

const LOADERS: [&str; 4] = ["dotenv", "dotenv-cli", "dotenvx", "env-cmd"];
/// Programs from a package that set variables and start the program after them.
const SETTERS: [&str; 2] = ["cross-env", "cross-env-shell"];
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
/// Programs that change a database, with the starts of the words that do it. With no word, each run does.
const CHANGERS: [(&str, &[&str]); 14] = [
    (
        "prisma",
        &[
            "deploy", "dev", "push", "execute", "reset", "seed", "resolve",
        ],
    ),
    ("drizzle-kit", &["push", "migrate"]),
    ("knex", &["migrate:", "seed:"]),
    ("sequelize", &["db:"]),
    ("sequelize-cli", &["db:"]),
    ("typeorm", &["migration:run", "migration:revert", "schema:"]),
    ("alembic", &["upgrade", "downgrade"]),
    (
        "dbmate",
        &["up", "migrate", "rollback", "down", "drop", "load"],
    ),
    ("flyway", &["migrate", "clean", "undo", "repair"]),
    ("goose", &["up", "down", "redo", "reset"]),
    ("pg_restore", &[]),
    ("mongorestore", &[]),
    ("mongoimport", &[]),
    ("mysqlimport", &[]),
];
const TRIAL: &str = "--dry-run";
/// Options of a JavaScript runner that run a file of the project before the script.
const PRELOADS: [&str; 5] = [
    "-r",
    "--require",
    "--import",
    "--loader",
    "--experimental-loader",
];
/// Words of a runner before its script.
const STEPS: [&str; 3] = ["run", "watch", "script"];

#[derive(Debug, Clone, PartialEq)]
pub enum Script {
    /// Its text stands in the command.
    Inline,
    /// Its name or its folder is built at run time.
    Hidden,
    /// A module or a program from a package, by the words that start it.
    Module(String),
    File {
        folder: String,
        path: String,
    },
}

/// The production values that a command gets.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Values {
    /// The file that holds them.
    file: Option<String>,
    is_mode: bool,
    /// The folder in which Bun starts in the mode for production.
    mode: Option<String>,
    /// The call itself asks for a trial that changes nothing.
    is_trial: bool,
    /// A file of such values that code in the command names, with the folder of the command.
    named: Vec<(String, String)>,
}

impl Values {
    fn or(self, other: &Values) -> Values {
        Values {
            file: self.file.or_else(|| other.file.clone()),
            is_mode: self.is_mode || other.is_mode,
            mode: self.mode.or_else(|| other.mode.clone()),
            is_trial: self.is_trial,
            named: if self.named.is_empty() {
                other.named.clone()
            } else {
                self.named
            },
        }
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

    /// The file by its name, or the one that Bun reads by itself.
    fn found(&self, ask: &Ask) -> Option<String> {
        let of_mode = || file_of_mode(self.mode.as_ref()?, ask);
        self.file.clone().or_else(of_mode)
    }
}

/// The scripts of one command text, each with the production values that it gets.
#[derive(Default)]
pub(super) struct Live {
    /// What all later commands get.
    kept: Values,
    /// What the present command gets.
    own: Values,
    folder: Option<String>,
    package: Option<String>,
    is_folder_hidden: bool,
    /// The file that holds the text with these commands, when that is no command of the agent.
    holder: Option<Script>,
    scripts: Vec<(Script, Values)>,
    packaged: Vec<(Packed, Values)>,
    /// Texts for a shell that these commands start.
    texts: Vec<String>,
    /// A file with production values, and the file of other values that a command puts them into.
    copied: Option<(String, String)>,
    /// Each file with production values whose text a command writes to the log, with its folder.
    printed: Vec<(String, String)>,
    /// Scripts that a run takes in besides its own, such as `source lib.sh` or `node -r ./setup.js`.
    loaded: Vec<Script>,
    /// Each file of production values that `source` took in.
    took: Vec<String>,
    /// Files that `NODE_OPTIONS` before this command runs before its script of Node.
    preloads: Vec<Script>,
}

/// Programs that can name a file and never write what stands in it.
const SAYS_NO_VALUE: [&str; 9] = [
    "[", "[[", "cd", "echo", "ls", "printf", "stat", "test", "touch",
];

/// A script of a package by its name.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Packed {
    pub folder: String,
    pub name: String,
    /// The package of the workspace, by its name, its folder or a pattern. Empty for all of them.
    pub package: Option<String>,
    pub is_deno: bool,
    /// The words that the call puts behind its text.
    pub after: Vec<String>,
    /// The command goes to a folder that is not known here, so the package can be another one.
    pub is_hidden: bool,
}

pub(super) struct Ask<'a> {
    /// The folder and the text of each script that such a name can mean.
    pub packaged: &'a dyn Fn(&Packed) -> Vec<(String, String)>,
    /// If a folder holds a file with values that the base branch does not hold.
    pub has: &'a dyn Fn(&str, &str) -> bool,
    pub unmerged: &'a dyn Fn(&Script) -> Option<String>,
    /// The file with production values that the text of a script names.
    pub named: &'a dyn Fn(&Script) -> Vec<String>,
    pub untried: &'a dyn Fn(&Script) -> Option<String>,
}

/// The file with the production values, and why the run is refused.
enum Fault {
    Unmerged(String, String),
    Untried(String, String),
    /// A script of the package starts a program that changes what runs outside this machine.
    Outside(String, Refusal),
}

impl Live {
    pub(super) fn keep(&mut self, reading: &Reading) {
        self.kept.look(&reading.kept);
        self.kept.is_mode |= reading.kept.iter().any(is_mode);
        let first = |call: &Call| {
            let word = call.words.first().map_or("", |word| &*word.text);
            super::program(word).to_owned()
        };
        let tees = reading.calls.iter().filter(|call| first(call) == "tee");
        let redirects = reading.writes.iter().map(|write| {
            let before = reading.calls.iter().map(|call| call.at);
            let last = before.filter(|at| *at < write.at).max();
            (write, write.group.or(last).unwrap_or(write.at))
        });
        for (write, at) in redirects.chain(tees.map(|call| (call, call.at))) {
            let is_joined = |call: &&Call| {
                let mut pipes = reading.pipes.iter();
                (at..write.at).contains(&call.at)
                    || pipes.any(|(before, part)| part.contains(&at) && before.contains(&call.at))
            };
            let sources = reading.calls.iter().filter(is_joined);
            let sources = sources.filter(|call| !SAYS_NO_VALUE.contains(&&*first(call)));
            let words = sources.flat_map(|call| call.words.iter().skip(1).chain(&call.files));
            let words = words.chain(&write.files).chain(write.words.iter().skip(1));
            self.copy(&words.cloned().collect::<Vec<Word>>());
        }
    }

    /// Later commands that read the copy get production values that their words do not show.
    fn copy(&mut self, words: &[Word]) {
        let files = words.iter().filter(|word| !word.text.starts_with('-'));
        let files: Vec<&str> = files.map(|word| &*word.text).collect();
        let Some((to, from)) = files.split_last() else {
            return;
        };
        let live = from.iter().find(|file| is_production(file));
        if let Some(live) = live.filter(|_| is_of_values(to) && !is_production(to)) {
            self.copied = Some(((*live).to_owned(), (*to).to_owned()));
        }
    }

    pub(super) fn see(&mut self, call: &Call) {
        self.own = Values::default();
        self.begin(call);
    }

    /// Files of production values that a call prints, from the folder where the shell stands.
    pub(super) fn print(&mut self, files: Vec<String>, folder: Option<String>) {
        if let Some(folder) = folder {
            let files = files.into_iter();
            self.printed
                .extend(files.map(|file| (folder.clone(), file)));
        }
    }

    /// Starts the command behind the programs that only start another one.
    fn begin(&mut self, call: &Call) {
        let mut call = call.clone();
        let known = self.texts.len();
        unwrap(&mut call, &mut self.texts);
        self.own.look(&call.assignments);
        self.preloads = self.preload(&call.assignments);
        self.own.is_mode |= call.assignments.iter().any(is_mode);
        self.own.is_trial |= call.words.iter().any(|word| word.text == TRIAL);
        if self.texts.len() > known {
            self.keep_own();
        }
        self.start(&call, &call.words);
    }

    /// A text for a shell is read as commands of their own.
    fn keep_own(&mut self) {
        self.kept = std::mem::take(&mut self.kept).or(&self.own);
    }

    fn name_in(&mut self, code: Option<Code>, text: &str) {
        let files = code
            .map(|code| named_values(code, text))
            .unwrap_or_default();
        let folder = self.folder.clone().unwrap_or_default();
        if self.own.named.is_empty() {
            self.own.named = files
                .into_iter()
                .map(|file| (folder.clone(), file))
                .collect();
        }
    }

    /// Files that `NODE_OPTIONS` runs before each script of Node.
    fn preload(&self, assignments: &[Word]) -> Vec<Script> {
        let options = assignments
            .iter()
            .filter_map(|word| word.text.strip_prefix("NODE_OPTIONS="));
        let mut found = Vec::new();
        for options in options {
            let words: Vec<&str> = options
                .trim_matches(['\'', '"'])
                .split_whitespace()
                .collect();
            let pairs = words.iter().zip(words.iter().skip(1));
            let given = pairs
                .filter(|(option, _)| PRELOADS.contains(option))
                .map(|(_, file)| *file);
            let joined = words.iter().filter_map(|word| {
                let (option, file) = word.split_once('=')?;
                PRELOADS.contains(&option).then_some(file)
            });
            // A path may stand in quotes of its own: `--require "./a.js"`.
            let files = given
                .chain(joined)
                .map(|file| file.trim_matches(['\'', '"']));
            let files: Vec<&str> = files.collect();
            let own = files.into_iter().filter(|file| is_own_path(file));
            found.extend(own.filter_map(|file| self.script(file)));
        }
        found
    }

    fn load(&mut self, path: &str) {
        let script = self.script(path);
        self.loaded.extend(script);
    }

    /// A script file that the guard can judge, with the folder it is named from.
    fn script(&self, path: &str) -> Option<Script> {
        let is_known =
            !path.contains(RUN_TIME) && !(self.is_folder_hidden && !path.starts_with('/'));
        let folder = self.folder.clone().unwrap_or_default();
        is_known.then(|| Script::File {
            folder,
            path: path.to_owned(),
        })
    }

    fn values(&self) -> Values {
        self.own.clone().or(&self.kept)
    }

    fn add(&mut self, script: Script) {
        self.scripts.push((script, self.values()));
    }

    fn start(&mut self, call: &Call, words: &[Word]) {
        let Some((first, rest)) = words.split_first() else {
            return;
        };
        let path = &*first.text;
        let name = super::program(path);
        if super::wrapper(name).is_some() {
            let words = words.to_vec();
            return self.begin(&Call {
                assignments: Vec::new(),
                words,
                ..call.clone()
            });
        }
        if LOADERS.contains(&name) {
            self.own.look(rest);
            let is_choice = |word: &Word| ["-c", "-e", "--environments"].contains(&&*word.text);
            let after = rest.iter().skip_while(|word| !is_choice(word)).nth(1);
            if let Some(word) = after.filter(|word| LIVE.contains(&&*word.text)) {
                self.own.file.get_or_insert_with(|| word.text.clone());
            }
            let is_mark = |word: &Word| word.text == "--";
            let at = rest.iter().position(is_mark).map(|at| at + 1);
            let at = at.or_else(|| first_run(rest));
            return self.start(call, at.and_then(|at| rest.get(at..)).unwrap_or_default());
        }
        self.own.look(options(rest));
        // The shell reads the file, and the program gets its text.
        let is_made = |word: &&Word| word.text.contains(RUN_TIME);
        self.own.look(rest.iter().filter(is_made));
        match name {
            "source" | "." => {
                self.kept.look(rest.first());
                let values = rest.first().filter(|word| is_production(&word.text));
                if let Some(word) = values {
                    self.took.push(word.text.clone());
                }
                let script = rest.first().filter(|word| !is_production(&word.text));
                if let Some(word) = script.filter(|word| is_file(&word.text)) {
                    self.load(&word.text);
                }
            }
            "eval" => {
                self.kept.look(rest);
                let words: Vec<&str> = rest.iter().map(|word| &*word.text).collect();
                self.texts.push(words.join(" "));
            }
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
            "cp" | "install" | "ln" | "mv" | "rsync" => self.copy(rest),
            "dd" => {
                let of = |start: &str| {
                    let mut files = rest.iter().filter_map(|word| word.text.strip_prefix(start));
                    files.next().map(Word::plain)
                };
                self.copy(
                    &[of("if="), of("of=")]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>(),
                );
            }
            _ if is_changer(name) => self.change(name, rest),
            _ if is_own_file(path) => self.file(path),
            _ => {}
        }
    }

    /// The folder of now, for a text that moves only itself.
    pub(super) fn place(&self) -> (Option<String>, bool) {
        (self.folder.clone(), self.is_folder_hidden)
    }

    pub(super) fn go_back(&mut self, place: (Option<String>, bool)) {
        (self.folder, self.is_folder_hidden) = place;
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
            long: &[
                "env-file",
                "filter",
                "filter-prod",
                "cwd",
                "dir",
                "prefix",
                "workspace",
            ],
            ..Form::default()
        };
        let (before, at) = scan(words, form, true);
        let rest = words.get(at..).unwrap_or_default();
        let is_run = |word: &Word| ["run", "run-script"].contains(&&*word.text);
        // npm takes its options also after the name of the script.
        let (after, _) = match rest.split_first() {
            _ if name == "npm" => scan(rest, form, false),
            Some((step, rest)) if is_run(step) => scan(rest, form, true),
            // The page of pnpm on containers names the package behind this command.
            Some((step, rest)) if (name, &*step.text) == ("pnpm", "deploy") => {
                let (mut all, at) = scan(rest, form, false);
                all.retain(|one| {
                    matches!(one, Argument::Value(option, value)
                        if ["-F", "--filter", "--filter-prod"].contains(&&**option) && !value.text.is_empty())
                });
                (all, at)
            }
            _ => (Vec::new(), 0),
        };
        let (folder, package) = (self.folder.clone(), self.package.clone());
        for argument in before.iter().chain(&after) {
            match argument {
                Argument::Value(option, value) => match &**option {
                    "-C" | "--cwd" | "--dir" | "--prefix" => self.enter(Some(value)),
                    "-F" | "-w" | "--filter" | "--filter-prod" | "--workspace" => {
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
            self.look_at_mode();
        }
        let is_all = name == "yarn" && rest.first().is_some_and(|word| word.text == "workspaces");
        if is_all {
            self.package = Some(String::new());
            let at = rest.iter().position(|word| word.text == "run");
            let named = at.and_then(|at| rest.get(at + 1..)?.split_first());
            if let Some((script, words)) = named {
                self.package(&script.text, passed(name, words, form));
            }
        } else {
            self.managed(call, name, words, form);
        }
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
        // For a package of the workspace pnpm has a command of its own with this name, which starts no script.
        if (name, step) == ("pnpm", "deploy") && self.package.is_some() {
            return;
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
                let words = rest.get(at + 1..).unwrap_or_default();
                self.package(&script.text, passed(name, words, form));
            }
        } else if let Some((program, rest)) = started(name, words) {
            let words: Vec<Word> = std::iter::once(Word::plain(&program))
                .chain(rest.iter().cloned())
                .collect();
            let is_starter = SETTERS.contains(&&*program) || LOADERS.contains(&&*program);
            if is_starter || runs(&program) || is_changer(&program) {
                self.start(call, &words);
            } else {
                self.package(&program, passed(name, rest, form));
            }
        } else if ["test", "start", "stop", "restart"].contains(&step) {
            let words = rest.get(1..).unwrap_or_default();
            self.package(step, passed(name, words, form));
        }
    }

    fn package(&mut self, script: &str, after: Vec<String>) {
        if script.contains(RUN_TIME) {
            self.add(Script::Hidden);
        } else {
            let packed = Packed {
                folder: self.folder.clone().unwrap_or_default(),
                name: script.to_owned(),
                package: self.package.clone(),
                is_deno: false,
                after,
                is_hidden: self.is_folder_hidden,
            };
            self.packaged.push((packed, self.values()));
        }
    }

    fn file(&mut self, path: &str) {
        let script = self.script(path).unwrap_or(Script::Hidden);
        self.add(script);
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
        // tsx takes node's options, and `deno run -` reads its code as node does.
        let (as_name, given) = match (name, words.split_first()) {
            ("tsx", _) => ("node", words),
            ("deno", Some((run, rest))) if run.text == "run" => ("node", rest),
            _ => (name, words),
        };
        let mut with_program = vec![Word::plain(as_name)];
        with_program.extend(given.iter().cloned());
        let whole = Call {
            words: with_program,
            ..call.clone()
        };
        if let Some((language, text)) = super::fed::text(&whole) {
            self.name_in(language_code(language), &text);
        }
        let (mut arguments, mut at) = scan(words, form, true);
        while let Some(step) = words.get(at)
            && STEPS.contains(&&*step.text)
        {
            let (more, next) = scan(words.get(at + 1..).unwrap_or_default(), form, true);
            arguments.extend(more);
            at += 1 + next;
        }
        // Code is given among the runner's own options, not in the script's arguments.
        let own = words.get(..(at + 1).min(words.len())).unwrap_or_default();
        let code = own.iter().zip(own.iter().skip(1));
        let mut code = code.filter(|(option, _)| {
            let letters = option
                .text
                .strip_prefix('-')
                .filter(|own| !own.starts_with('-'));
            let short = inline.iter().filter_map(|one| one.strip_prefix('-'));
            let short: Vec<&str> = short.filter(|one| one.len() == 1).collect();
            letters.is_some_and(|all| short.iter().any(|one| all.ends_with(one)))
        });
        let is_code = name.starts_with("python") || is_js_runner(name);
        if let Some((_, text)) = code.next().filter(|_| is_code) {
            let kind = if name.starts_with("python") {
                Code::Python
            } else {
                Code::JavaScript
            };
            self.name_in(Some(kind), &text.text);
        }
        let before = words.get(..at).unwrap_or_default();
        if is_js_runner(name) {
            self.loaded.extend(self.preloads.clone());
            for argument in &arguments {
                if let Argument::Value(option, value) = argument
                    && PRELOADS.contains(&&**option)
                    && is_own_path(&value.text)
                {
                    self.load(&value.text);
                }
            }
        }
        let is_inline = |word: &Word| inline.iter().any(|option| holds(word, option));
        let script = words.get(at).map(|word| &*word.text);
        let reads = READS.iter().find(|(own, _)| *own == name);
        if reads.is_some_and(|(_, all)| {
            let is_read = |word: &Word| all.iter().any(|option| holds(word, option));
            before.iter().any(is_read)
        }) {
            return;
        }
        if super::SHELLS.contains(&name) {
            if let Some(text) = super::shell_text(words, &call.input) {
                self.keep_own();
                self.texts.push(text);
            }
            if before.iter().any(is_inline) {
            } else if let Some(path) = script {
                self.file(path);
            } else {
                self.given(call);
            }
        } else if before.iter().any(is_inline) {
            self.add(Script::Inline);
        } else if name.starts_with("python")
            && let Some(module) = arguments.iter().find_map(|one| match one {
                Argument::Value(name, word) if name == "-m" => Some(&*word.text),
                _ => None,
            })
        {
            self.add(Script::Module(format!("python -m {module}")));
        } else if name == "node"
            && let Some(at) = before
                .iter()
                .position(|word| word.text.starts_with("--run"))
        {
            let named = before.get(at).and_then(|word| word.text.split_once('='));
            let words = words.get(at + 1..).unwrap_or_default();
            if let Some((_, script)) = named {
                self.package(script, passed(name, words, form));
            } else if let Some((script, words)) = words.split_first() {
                self.package(&script.text, passed(name, words, form));
            }
        } else {
            match script {
                Some("-") | None if !(call.files.is_empty() && call.poured.is_empty()) => {
                    self.given(call);
                }
                Some("-") => self.add(Script::Inline),
                Some("eval" | "repl") if name == "deno" => {
                    // Its own options, as -p or --ext=ts, come before the code.
                    let rest = words.get(at + 1..).unwrap_or_default();
                    let (_, code) = scan(rest, form, true);
                    if let Some(code) = rest.get(code) {
                        self.name_in(Some(Code::TypeScript), &code.text);
                    }
                    self.add(Script::Inline);
                }
                Some("task") if name == "deno" => {
                    let rest = words.get(at + 1..).unwrap_or_default();
                    let (_, at) = scan(rest, form, true);
                    if let Some(task) = rest.get(at) {
                        let words = rest.get(at + 1..).unwrap_or_default();
                        self.package(&task.text, passed(name, words, form));
                        if let Some((packed, _)) = self.packaged.last_mut() {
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
                    let after = words.get(at + 1..).unwrap_or_default();
                    self.command(name, word, (before, passed(name, after, form)));
                }
                Some(path) if is_installed(path) => {}
                Some(path) => self.file(path),
                None if before.iter().any(|word| is_question(&word.text)) => {}
                None => self.add(Script::Inline),
            }
        }
    }

    fn given(&mut self, call: &Call) {
        let files = call.files.iter().chain(call.poured.iter());
        let files = files.map(|word| &*word.text);
        let files = files.filter(|path| !path.starts_with("/dev/"));
        files.for_each(|path| self.file(path));
    }

    /// Bun reads the file of the mode by itself.
    fn look_at_mode(&mut self) {
        if self.kept.is_mode || self.own.is_mode {
            self.own.mode = Some(self.folder.clone().unwrap_or_default());
        }
    }

    /// A word after `bun` or `dart` that names no file.
    fn command(&mut self, name: &str, word: &str, (before, after): (&[Word], Vec<String>)) {
        let is_run = before.iter().any(|one| one.text == "run");
        let own = OWN_COMMANDS.iter().find(|(own, _)| *own == name);
        if !is_run && own.is_some_and(|(_, all)| all.contains(&word)) {
            return;
        }
        if name == "bun" && !["test", "repl", "exec"].contains(&word) {
            self.package(word, after);
        } else {
            self.add(match word {
                "repl" | "exec" => Script::Inline,
                "test" => Script::Module(format!("{name} test")),
                _ => Script::Module(format!("{name} run {word}")),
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
                self.add(Script::Hidden);
            } else if writes(&text.text) {
                self.add(Script::Inline);
            }
            included(&text.text)
                .into_iter()
                .for_each(|path| self.file(path));
        }
        self.given(call);
    }

    pub(super) fn refusal(self, ask: &Ask) -> Option<Refusal> {
        let copied = self.copied.as_ref().map(|(from, to)| format!(
            "This puts the production values of `{from}` into `{to}`. Each program that reads `{to}` then uses the production values, so later commands would change live data and nothing would show it. Name `{from}` in the one command that needs it, and give `{to}` local or test values."
        ));
        // A copy, each file that is printed, and the run after them are told at once.
        let mut printed: Vec<&String> = Vec::new();
        for (folder, file) in &self.printed {
            if !printed.contains(&file) && (ask.has)(folder, file) {
                printed.push(file);
            }
        }
        let prints = printed.iter().map(|file| {
            format!("This prints the production values of `{file}` into the log, where they stay. `grep -c '^NAME=' <file>` tells whether the file sets a name.")
        });
        let fault = self.fault(ask);
        let all: Vec<String> = copied.into_iter().chain(prints).chain(fault).collect();
        (!all.is_empty()).then(|| Refusal::Merge(all.join(" ")))
    }

    /// Why a run with production values is refused: each script that gets them, at once.
    fn fault(&self, ask: &Ask) -> Option<String> {
        let mut told: Vec<String> = Vec::new();
        for fault in self.faults(ask) {
            let text = match fault {
                Fault::Unmerged(file, why) => format!(
                    "This run uses the production values of `{file}`, and {why}. A script that can change live data runs only from the merged base branch, with nothing else in the folder. Merge the script first, then run it in a clean checkout of the base branch. Compare the rows before and after with `hard-eng rows`. To try the script, give it local or test values."
                ),
                Fault::Untried(file, why) => {
                    format!("This run uses the production values of `{file}`, and {why}.")
                }
                Fault::Outside(script, why) => {
                    format!("The package script `{script}` runs this: {}", why.text())
                }
            };
            if !told.contains(&text) {
                told.push(text);
            }
        }
        (!told.is_empty()).then(|| told.join(" "))
    }

    /// Each script and package script of the command that gets production values and is not
    /// merged or has no trial.
    fn faults(&self, ask: &Ask) -> Vec<Fault> {
        self.faults_in(ask, &mut BTreeSet::new())
    }

    fn faults_in(&self, ask: &Ask, seen: &mut BTreeSet<(Packed, Values)>) -> Vec<Fault> {
        let mut all: Vec<Fault> = self
            .own_scripts()
            .filter_map(|(script, values)| self.fault_of(script, values, ask))
            .collect();
        for (wanted, values) in &self.packaged {
            all.extend(packaged(wanted, values, ask, seen));
        }
        all
    }

    /// The scripts that the command runs, then those that they take in.
    fn own_scripts(&self) -> impl Iterator<Item = (&Script, &Values)> {
        static NONE: std::sync::LazyLock<Values> = std::sync::LazyLock::new(Values::default);
        let loaded = self.loaded.iter().map(|script| (script, &*NONE));
        let all = self.scripts.iter().map(|(script, values)| (script, values));
        all.chain(loaded)
    }

    /// Why this script with these values is refused.
    fn fault_of(&self, script: &Script, values: &Values, ask: &Ask) -> Option<Fault> {
        let (file, held) = match values.found(ask) {
            Some(file) => (file, self.holder.as_ref().unwrap_or(script)),
            // The script itself loads them, so it is judged and not the one that starts it;
            // code that stands in a package script is judged as that script.
            None => {
                let held = match script {
                    Script::Inline | Script::Hidden => self.holder.as_ref().unwrap_or(script),
                    _ => script,
                };
                (named_by(script, values, ask)?, held)
            }
        };
        if let Some(why) = (ask.unmerged)(held) {
            return Some(Fault::Unmerged(file, why));
        }
        // A build in the mode for production gets such values too, so only a named file asks for a trial.
        if values.file.is_none() || values.is_trial {
            return None;
        }
        let tried = match script {
            Script::Inline | Script::Hidden => held,
            _ => script,
        };
        Some(Fault::Untried(file, (ask.untried)(tried)?))
    }

    /// A program that changes a database by its own files, such as migrations.
    fn change(&mut self, name: &str, words: &[Word]) {
        let steps = CHANGERS.iter().find(|(own, _)| *own == name);
        let is_step = |word: &Word| {
            steps.is_some_and(|(_, steps)| steps.iter().any(|step| word.text.starts_with(step)))
        };
        if steps.is_some_and(|(_, steps)| steps.is_empty()) || words.iter().any(is_step) {
            self.add(Script::Module(name.to_owned()));
        }
    }
}

/// The file of production values that the code of a run names itself, when the folder holds it.
fn named_by(script: &Script, values: &Values, ask: &Ask) -> Option<String> {
    let mut held = values
        .named
        .iter()
        .filter(|(folder, file)| (ask.has)(folder, file));
    if let Some((_, file)) = held.next() {
        return Some(file.clone());
    }
    let Script::File { folder, path } = script else {
        return None;
    };
    // Code often names the file beside itself, as `path.resolve(__dirname, '../.env.production')`.
    let own = Path::new(folder).join(path);
    let beside = own.parent().and_then(Path::to_str).unwrap_or_default();
    let files = (ask.named)(script).into_iter();
    files.into_iter().find_map(|file| {
        if (ask.has)(folder, &file) {
            return Some(file);
        }
        // Named from the command's folder, not as `tool/../../.env.production`.
        let shown = super::request::plain(&Path::new(beside).join(&file));
        let shown = shown
            .to_str()
            .filter(|shown| !shown.is_empty() && !file.starts_with('/'));
        (ask.has)(beside, &file).then(|| shown.map_or(file.clone(), str::to_owned))
    })
}

fn language_code(language: super::fed::Language) -> Option<Code> {
    match language {
        super::fed::Language::Python => Some(Code::Python),
        super::fed::Language::JavaScript => Some(Code::JavaScript),
        super::fed::Language::Plain => None,
    }
}

/// The file that Bun reads by itself in the mode for production.
fn file_of_mode(folder: &str, ask: &Ask) -> Option<String> {
    let names = [".env.production.local", ".env.production"];
    let found = names.into_iter().find(|name| (ask.has)(folder, name))?;
    Some(found.to_owned())
}

const PACKAGE: &str = "package.json";

/// How many scripts that start each other are followed.
const FOLLOWED: usize = 200;

fn packaged(
    wanted: &Packed,
    values: &Values,
    ask: &Ask,
    seen: &mut BTreeSet<(Packed, Values)>,
) -> Vec<Fault> {
    if seen.len() > FOLLOWED || !seen.insert((wanted.clone(), values.clone())) {
        return Vec::new();
    }
    // Each package the name can mean, as under `pnpm -r run`, is told.
    (ask.packaged)(wanted)
        .into_iter()
        .flat_map(|(folder, text)| {
            let mut inner = Live {
                folder: Some(folder.clone()),
                kept: values.clone(),
                holder: Some(Script::File {
                    folder: folder.clone(),
                    path: PACKAGE.to_owned(),
                }),
                ..Live::default()
            };
            let mut texts = vec![text];
            let mut found = Vec::new();
            while let Some(text) = texts.pop() {
                let Ok(reading) = super::shell::read(&text) else {
                    continue;
                };
                inner.keep(&reading);
                for call in &reading.calls {
                    let mut call = call.clone();
                    call.piped = reading.piped(call.at);
                    call.poured = reading.poured(call.at);
                    let mut plain = call.clone();
                    unwrap(&mut plain, &mut Vec::new());
                    let carried = super::carried::tails(&reading, &call).unwrap_or_default();
                    let outside = std::iter::once(&plain).chain(&carried).find_map(|call| {
                        let (first, rest) = call.words.split_first()?;
                        super::deploy::judge(super::program(&first.text), rest)
                    });
                    if let Some(why) = outside.filter(|_| !wanted.is_hidden) {
                        found.push(Fault::Outside(wanted.name.clone(), why));
                    }
                    inner.see(&call);
                    texts.append(&mut inner.texts);
                }
            }
            found.extend(inner.faults_in(ask, seen));
            found
        })
        .collect()
}

/// The words that a package manager puts behind the text of a script.
fn passed(manager: &str, words: &[Word], form: Form) -> Vec<String> {
    let mark = words.iter().position(|word| word.text == "--");
    let (own, given) = words.split_at(mark.unwrap_or(words.len()));
    let given = given.get(1..).unwrap_or_default().iter().cloned();
    let own: Vec<Word> = if ["npm", "node"].contains(&manager) {
        let (arguments, _) = scan(own, form, false);
        let operands = arguments.into_iter().filter_map(|argument| match argument {
            Argument::Operand(word) => Some(word),
            _ => None,
        });
        operands.collect()
    } else {
        own.to_vec()
    };
    own.into_iter().chain(given).map(|word| word.text).collect()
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
pub(crate) fn writes(text: &str) -> bool {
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
        || is_changer(name)
}

fn is_changer(name: &str) -> bool {
    CHANGERS.iter().any(|(own, _)| *own == name)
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

/// A file such as `.env` or `.env.local`, from which programs take their values by themselves.
fn is_of_values(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let is_model =
        |part: &str| ["example", "sample", "template", "dist", "bak", "backup"].contains(&part);
    (name == ".env" || name.starts_with(".env.")) && !name.split('.').any(is_model)
}

/// The kind of a script whose text is read for the file of values that it loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Code {
    Shell,
    Python,
    JavaScript,
    TypeScript,
}

/// The file with production values that code loads by itself, such as `load_dotenv('.env.production')`:
/// a string of the code that names one, or for a shell script a command that takes one in.
pub(crate) fn named_values(code: Code, text: &str) -> Vec<String> {
    // Most scripts name no such file, and these need no grammar.
    if mentioned(text).is_none() {
        return Vec::new();
    }
    let grammar = match code {
        Code::Shell => return loaded_by_shell(text),
        Code::Python => SupportLang::Python,
        Code::JavaScript => SupportLang::JavaScript,
        Code::TypeScript => SupportLang::TypeScript,
    };
    let Ok(doc) = StrDoc::try_new(text, grammar) else {
        return Vec::new();
    };
    let strings = crate::code::below(doc.tree.root_node()).into_iter();
    let strings =
        strings.filter(|node| ["string_content", "string_fragment"].contains(&node.kind()));
    // After `${root}` or `{ROOT}` the path goes on from a folder, not from the top of the disk.
    let named = strings.filter_map(|node| {
        let part = text.get(node.byte_range())?;
        let after = text
            .get(..node.start_byte())
            .is_some_and(|before| before.ends_with('}'));
        Some(if after {
            part.trim_start_matches('/')
        } else {
            part
        })
    });
    named
        .filter(|part| is_values_file(part))
        .map(str::to_owned)
        .collect()
}

pub(crate) fn mentioned(text: &str) -> Option<&str> {
    let ends = |c: char| c.is_whitespace() || "'\"`()[]{},;=<>".contains(c);
    // Each such name holds `.env`, so only the words around it are read: a long bundle is
    // searched, not split.
    text.match_indices(".env").find_map(|(at, _)| {
        let before = text.get(..at)?;
        let start = before.rfind(ends).map_or(0, |found| {
            let end = before.get(found..).unwrap_or_default().chars().next();
            found + end.map_or(1, char::len_utf8)
        });
        let after = text.get(at..)?;
        let end = after.find(ends).map_or(text.len(), |found| at + found);
        text.get(start..end).filter(|part| is_values_file(part))
    })
}

pub(super) fn is_values_file(part: &str) -> bool {
    let name = part.rsplit('/').next().unwrap_or(part);
    let is_named = name.starts_with(".env") || name.ends_with(".env") || name.ends_with(".envrc");
    is_named && is_production(part)
}

/// The file of production values that a shell script takes in, read by the same rules as a command.
fn loaded_by_shell(text: &str) -> Vec<String> {
    let mut live = Live::default();
    // The text a command hands to another shell (`bash -c`, `env -S`) is read the same way.
    let mut texts = vec![text.to_owned()];
    while let Some(text) = texts.pop() {
        let Ok(reading) = super::shell::read(&text) else {
            continue;
        };
        live.keep(&reading);
        for call in &reading.calls {
            live.see(call);
            texts.append(&mut live.texts);
        }
    }
    let scripts = live.scripts.iter().map(|(_, values)| values);
    let packaged = live.packaged.iter().map(|(_, values)| values);
    // The file a run gets, and the files that code in the script's commands names.
    let run = scripts.chain(packaged).flat_map(|values| {
        let named = values.named.iter().map(|(_, file)| file.clone());
        values.file.clone().into_iter().chain(named)
    });
    // Values the script exports for what follows, as `export $(grep -v '^#' .env.production | xargs)`.
    let kept = live.kept.file.clone();
    // After `$DIR/` or `$(dirname "$0")/` the path goes on from the script's folder, as after
    // `${root}` in other code.
    let from_folder = |name: String| match name.strip_prefix(RUN_TIME) {
        Some(rest) => rest
            .trim_start_matches(RUN_TIME)
            .trim_start_matches('/')
            .to_owned(),
        None => name,
    };
    let all = live.took.into_iter().chain(kept).chain(run);
    let mut all: Vec<String> = all.map(from_folder).collect();
    all.dedup();
    all
}

/// A file with the values of an environment, by its name or by its folder.
pub(super) fn is_production(path: &str) -> bool {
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

/// A program of `RUNNERS` that runs JavaScript or TypeScript given with `--eval`, and takes a
/// preload.
fn is_js_runner(name: &str) -> bool {
    let mut all = RUNNERS.iter();
    all.any(|(own, _, inline)| *own == name && inline.contains(&"--eval"))
}

/// A path to a file of the project itself, not the name of a package.
fn is_own_path(file: &str) -> bool {
    ["./", "../", "/"]
        .iter()
        .any(|start| file.starts_with(start))
}
