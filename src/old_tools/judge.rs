//! What of one commit nothing starts. Any doubt keeps a tool: a word of its name anywhere, a script that holds
//! more than it, a package that asks for it.

use super::lock::{self, CHOICES, Fault, package_of};
use super::{Removal, Row, TABLE, base_name};
use crate::graph::{DEPENDENCY_SECTIONS, join};
use crate::install;
use crate::install::pin::MADE;
use crate::work::{CheckError, has_modules_folder};
use crate::{dart_layers, git, guard, layers, own_scripts, plain, switch_off, version_only};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MANIFEST: &str = "package.json";
const BLOCK_END: &str = "<!-- hard-eng:end";
const OTHER_LOCKS: [&str; 4] = [
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
];
const LOCKS: [&str; 7] = [
    lock::NAME,
    "bun.lockb",
    "deno.lock",
    OTHER_LOCKS[0],
    OTHER_LOCKS[1],
    OTHER_LOCKS[2],
    OTHER_LOCKS[3],
];
/// These group or ignore packages, and start none.
const UPDATERS: [&str; 6] = [
    "renovate.json",
    "renovate.json5",
    ".renovaterc",
    ".renovaterc.json",
    "dependabot.yml",
    "dependabot.yaml",
];
/// Comment words that switch a check off, beside those of `switch_off`. They start nothing.
const MORE_COMMENTS: [&str; 5] = [
    "eslint-enable",
    "tslint:disable",
    "tslint:enable",
    "fallow-ignore",
    "dart-decimate-ignore",
];
/// A script with such a name can be started by a package manager, a host or a person, with no file saying so.
const LIVE: [&str; 13] = [
    "prepare",
    "preinstall",
    "install",
    "postinstall",
    "prepublish",
    "prepublishOnly",
    "prepack",
    "postpack",
    "publish",
    "build",
    "start",
    "dev",
    "test",
];
const DEPLOY: &str = "deploy";
/// A word before the name of a script in a command that starts it.
const RUNNERS: [&str; 9] = [
    "bun",
    "npm",
    "pnpm",
    "yarn",
    "turbo",
    "nx",
    "run-s",
    "run-p",
    "concurrently",
];
/// A document tells a person and starts no dead-code reader by itself.
const DOCUMENTS: [&str; 5] = [".md", ".mdx", ".mdc", ".txt", ".rst"];
const IGNORES: [&str; 3] = [".gitignore", ".dockerignore", ".npmignore"];
/// Keys of Fallow and Dart Decimate settings that state a rule of the project.
const RULE_KEYS: [&str; 7] = [
    "rulePacks",
    "rule_packs",
    "policyPacks",
    "policy_packs",
    "bannedDependencies",
    "boundaries",
    "extends",
];
const NOTHING: &str =
    "nothing in this repository starts it; a host or another repository that runs it breaks";

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The places where `word` stands as a whole word, in any letter case.
fn places<'a>(text: &'a str, word: &str) -> impl Iterator<Item = usize> + use<'a> {
    let lower = text.to_ascii_lowercase();
    let word = word.to_ascii_lowercase();
    let length = word.len();
    let found: Vec<usize> = lower
        .match_indices(&word)
        .map(|(at, _)| at)
        .filter(|at| {
            let before = text.get(..*at).and_then(|head| head.chars().next_back());
            let after = text.get(at + length..).and_then(|rest| rest.chars().next());
            !before.is_some_and(is_word) && !after.is_some_and(is_word)
        })
        .collect();
    found.into_iter()
}

fn has_word(text: &str, word: &str) -> bool {
    places(text, word).next().is_some()
}

fn has_any(text: &str, words: &BTreeSet<String>) -> bool {
    words.iter().any(|word| has_word(text, word))
}

/// Whether a line starts the script of this name: a runner, and the name as a word of the command later.
fn runs(line: &str, script: &str) -> bool {
    let cut = |c: char| c.is_whitespace() || "`'\"()[]{},;&|=".contains(c);
    let mut words = line.split(cut).filter(|word| !word.is_empty());
    let is_runner = |word: &str| {
        let last = word.rsplit('/').next().unwrap_or(word);
        RUNNERS.contains(&last)
    };
    words.any(is_runner) && words.any(|word| word.trim_end_matches(['.', ':']) == script)
}

/// A word of a command as the name of a package or a program: no path before it and no version after it.
fn program(word: &str) -> &str {
    let word = match word.rsplit_once("node_modules/.bin/") {
        Some((_, program)) => program,
        None => word,
    };
    let word = package_of(word);
    if word.starts_with('@') {
        word
    } else {
        word.rsplit('/').next().unwrap_or(word)
    }
}

#[derive(Debug)]
struct Manifest {
    path: String,
    text: String,
    value: Value,
}

struct Script {
    dir: String,
    name: String,
    text: String,
    steps: Option<Vec<Step>>,
}

/// What one program of a script is.
enum Step {
    /// A tool of the table, by its row.
    Tool(usize),
    /// Another script of the same package.
    Script(String),
    Other,
}

fn row_of(word: &str) -> Option<usize> {
    let word = program(word);
    TABLE
        .iter()
        .position(|row| row.commands.contains(&word) || row.packages.contains(&word))
}

fn step(words: &[String], scripts: &BTreeSet<&str>) -> Step {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let tool = |word: Option<&&str>| {
        word.and_then(|word| row_of(word))
            .map_or(Step::Other, Step::Tool)
    };
    let Some((first, rest)) = words.split_first() else {
        return Step::Other;
    };
    let rest: Vec<&str> = rest
        .iter()
        .copied()
        .skip_while(|word| *word == "--bun")
        .collect();
    match program(first) {
        "bunx" | "npx" | "pnpx" => tool(rest.first()),
        "bun" | "npm" | "pnpm" | "yarn" => match rest.split_first() {
            Some((&("x" | "exec" | "dlx"), after)) => tool(after.first()),
            Some((&"run", after)) => match after.first() {
                Some(name) if scripts.contains(name) => Step::Script((*name).to_owned()),
                name => tool(name),
            },
            Some((name, _)) if scripts.contains(name) => Step::Script((*name).to_owned()),
            _ => tool(rest.first()),
        },
        _ => tool(Some(first)),
    }
}

fn scripts_of(manifests: &BTreeMap<String, Manifest>) -> Vec<Script> {
    let mut found = Vec::new();
    for (dir, manifest) in manifests {
        let table = manifest.value.get("scripts").and_then(Value::as_object);
        let names: BTreeSet<&str> = table
            .into_iter()
            .flat_map(|all| all.keys().map(String::as_str))
            .collect();
        for (name, text) in table.into_iter().flatten() {
            let text = text.as_str().unwrap_or_default();
            let steps = guard::plain_calls(text).map(|calls| {
                let calls = calls.iter().filter(|words| !words.is_empty());
                calls.map(|words| step(words, &names)).collect()
            });
            found.push(Script {
                dir: dir.clone(),
                name: name.clone(),
                text: text.to_owned(),
                steps,
            });
        }
    }
    found
}

/// The scripts that hold only tools of `dead`, each with the rows that it holds.
fn removable(scripts: &[Script], dead: &BTreeSet<usize>) -> BTreeMap<usize, BTreeSet<usize>> {
    let mut found: BTreeSet<usize> = (0..scripts.len())
        .filter(|at| {
            let steps = scripts.get(*at).and_then(|script| script.steps.as_ref());
            steps.is_some_and(|steps| {
                !steps.is_empty()
                    && steps.iter().all(|step| match step {
                        Step::Tool(row) => dead.contains(row),
                        Step::Script(_) => true,
                        Step::Other => false,
                    })
            })
        })
        .collect();
    let named = |dir: &str, name: &str| {
        scripts
            .iter()
            .position(|script| script.dir == dir && script.name == name)
    };
    loop {
        let lost = found.iter().copied().find(|at| {
            let Some(script) = scripts.get(*at) else {
                return true;
            };
            script.steps.iter().flatten().any(|step| match step {
                Step::Script(name) => {
                    named(&script.dir, name).is_none_or(|to| !found.contains(&to))
                }
                _ => false,
            })
        });
        let Some(lost) = lost else { break };
        found.remove(&lost);
    }
    // The rows that each one holds, also through the scripts that it starts.
    let mut rows: BTreeMap<usize, BTreeSet<usize>> =
        found.iter().map(|at| (*at, BTreeSet::new())).collect();
    for _ in 0..=found.len() {
        for at in &found {
            let Some(script) = scripts.get(*at) else {
                continue;
            };
            let mut all = rows.get(at).cloned().unwrap_or_default();
            for step in script.steps.iter().flatten() {
                match step {
                    Step::Tool(row) => {
                        all.insert(*row);
                    }
                    Step::Script(name) => {
                        let to = named(&script.dir, name).and_then(|to| rows.get(&to));
                        all.extend(to.into_iter().flatten().copied());
                    }
                    Step::Other => {}
                }
            }
            rows.insert(*at, all);
        }
    }
    // A ring of scripts that starts no tool is none of a tool.
    rows.retain(|_, all| !all.is_empty());
    rows
}

fn is_live(script: &Script, scripts: &[Script]) -> bool {
    let name = script.name.as_str();
    let is_named =
        |name: &str| LIVE.contains(&name) || name == DEPLOY || own_scripts::SCRIPTS.contains(&name);
    let is_around = |of: &str| {
        is_named(of)
            || ["pack", "version", "stop", "restart", "uninstall", "commit"].contains(&of)
            || scripts
                .iter()
                .any(|one| one.dir == script.dir && one.name == of)
    };
    is_named(name)
        || ["pre", "post"]
            .iter()
            .any(|start| name.strip_prefix(start).is_some_and(is_around))
}

/// A line of a file that names something, found by Git.
struct Hit {
    path: String,
    line: u64,
    text: String,
}

struct Tree<'a> {
    folder: &'a str,
    files: BTreeSet<String>,
    texts: BTreeMap<String, String>,
    /// By folder from the top, each package file of the repository that can be read.
    manifests: BTreeMap<String, Manifest>,
}

impl Tree<'_> {
    fn is_under(&self, path: &str) -> bool {
        path.starts_with(self.folder) && !has_modules_folder(path)
    }

    /// The path as the project names it.
    fn shown(&self, path: &str) -> String {
        git::shown(Path::new(path.strip_prefix(self.folder).unwrap_or(path)))
    }

    /// A file that this program writes whole, or a line of its block in a file for agents.
    fn is_own(&self, path: &str, line: u64) -> bool {
        let name = path.strip_prefix(self.folder).unwrap_or(path);
        if MADE.contains(&name) || MADE.contains(&path) {
            return true;
        }
        let Some(text) = install::FILES
            .contains(&name)
            .then(|| self.texts.get(path))
            .flatten()
        else {
            return false;
        };
        let mut is_inside = false;
        for (number, held) in (1_u64..).zip(text.lines()) {
            is_inside |= held.contains(install::START);
            if number == line {
                return is_inside;
            }
            is_inside &= !held.contains(BLOCK_END);
        }
        false
    }
}

fn read<'a>(top: &Path, folder: &'a str, start: &str) -> Result<Tree<'a>, CheckError> {
    let files: BTreeSet<String> = git::files_at(top, start, ".")?.into_iter().collect();
    let is_read = |path: &&String| {
        let name = base_name(path);
        let own = path.strip_prefix(folder).unwrap_or(path);
        let is_under = path.starts_with(folder);
        !has_modules_folder(path)
            && (name == MANIFEST
                || install::FILES.contains(&own)
                || path.starts_with(".github/workflows/")
                || is_under
                    && (name == lock::NAME
                        || OTHER_LOCKS.contains(&name)
                        || name == "deno.lock"
                        || layers::is_settings(path)
                        || dart_layers::is_settings(path)
                        || TABLE.iter().any(|row| row.is_config(path))))
    };
    let wanted: Vec<String> = files.iter().filter(is_read).cloned().collect();
    let texts: BTreeMap<String, String> = git::texts_at(top, start, &wanted)?
        .into_iter()
        .filter_map(|(path, bytes)| Some((path, String::from_utf8(bytes).ok()?)))
        .collect();
    let manifests = texts
        .iter()
        .filter(|(path, _)| base_name(path) == MANIFEST)
        .filter_map(|(path, text)| {
            let value = plain::value(text).ok().flatten().filter(Value::is_object)?;
            let dir = path.strip_suffix(MANIFEST).unwrap_or_default();
            let manifest = Manifest {
                path: path.clone(),
                text: text.clone(),
                value,
            };
            Some((dir.trim_end_matches('/').to_owned(), manifest))
        })
        .collect();
    Ok(Tree {
        folder,
        files,
        texts,
        manifests,
    })
}

/// The dependency entries of one tool, by the folder of the package file.
fn entries(tree: &Tree<'_>, row: &Row) -> BTreeMap<String, BTreeSet<String>> {
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (dir, manifest) in &tree.manifests {
        if !tree.is_under(&manifest.path) {
            continue;
        }
        for section in DEPENDENCY_SECTIONS {
            let table = manifest.value.get(section).and_then(Value::as_object);
            for name in table.into_iter().flat_map(|all| all.keys()) {
                if row.is_package(name) {
                    found.entry(dir.clone()).or_default().insert(name.clone());
                }
            }
        }
    }
    found
}

/// A lock of Bun: by its own name and from the top, each package folder that it names.
struct Lock {
    spaces: Vec<(String, String)>,
}

fn lock_in(tree: &Tree<'_>, dir: &str) -> Option<Lock> {
    let path = join(dir, lock::NAME);
    let file = plain::object(tree.texts.get(&path)?).ok()?;
    let spaces = file.get("workspaces")?.as_object()?;
    let named = |inner: &String| {
        (
            inner.clone(),
            join(dir, inner).trim_end_matches('/').to_owned(),
        )
    };
    Some(Lock {
        spaces: spaces.keys().map(named).collect(),
    })
}

/// The folder of the nearest lock of Bun at or above a folder of the project.
fn lock_above<'a>(tree: &Tree<'_>, dir: &'a str) -> Option<&'a str> {
    let top = tree.folder.trim_end_matches('/');
    let mut at = dir;
    loop {
        if tree.files.contains(&join(at, lock::NAME)) {
            return Some(at);
        }
        if at == top || at.is_empty() {
            return None;
        }
        at = at.rsplit_once('/').map_or("", |(above, _)| above);
    }
}

/// Why the packages of one tool cannot be taken out, whatever starts it.
fn blocked(
    tree: &Tree<'_>,
    row: &Row,
    held: &BTreeMap<String, BTreeSet<String>>,
) -> Option<String> {
    let packages: BTreeSet<String> = held.values().flatten().cloned().collect();
    for manifest in tree.manifests.values() {
        let told = tree.shown(&manifest.path);
        let value = &manifest.value;
        let table = |name: &str| value.get(name).and_then(Value::as_object);
        let patched = table("patchedDependencies").into_iter().flatten();
        if patched
            .map(|(key, _)| package_of(key))
            .any(|name| row.is_package(name))
        {
            return Some(format!("{told} patches one of its packages"));
        }
        if table("peerDependencies").is_some_and(|all| all.keys().any(|name| row.is_package(name)))
        {
            return Some(format!("{told} asks its users for it as a peer"));
        }
        let choices = CHOICES.iter().filter_map(|name| table(name)).flatten();
        for (key, choice) in choices {
            let is_of_row = row.is_package(package_of(key));
            let is_nested = key.contains('>') || !choice.is_string();
            if is_nested && (is_of_row || row.is_package(&key.replace("**/", ""))) {
                return Some(format!(
                    "{told} has a choice about it in a form that is not read"
                ));
            }
        }
        for section in DEPENDENCY_SECTIONS {
            let specs = table(section).into_iter().flatten();
            let is_alias = |spec: &str| {
                spec.strip_prefix("npm:")
                    .is_some_and(|spec| row.is_package(package_of(spec)))
            };
            if specs.filter_map(|(_, spec)| spec.as_str()).any(is_alias) {
                return Some(format!(
                    "{told} takes one of its packages under another name"
                ));
            }
        }
    }
    if packages.is_empty() {
        return None;
    }
    let mut used = BTreeSet::new();
    for dir in held.keys() {
        let Some(at) = lock_above(tree, dir) else {
            continue;
        };
        let above = at.rsplit_once('/').map_or("", |(above, _)| above);
        if at != tree.folder.trim_end_matches('/')
            && !at.is_empty()
            && lock_above(tree, above).is_some()
        {
            return Some(format!(
                "{} has a lock of its own below another one",
                tree.shown(at)
            ));
        }
        let is_named =
            lock_in(tree, at).is_some_and(|lock| lock.spaces.iter().any(|(_, named)| named == dir));
        if !is_named {
            return Some(format!(
                "the {} above {} does not name its package",
                lock::NAME,
                tree.shown(dir)
            ));
        }
        used.insert(join(at, lock::NAME));
    }
    for path in tree.files.iter().filter(|path| !has_modules_folder(path)) {
        let name = base_name(path);
        let names_one = || {
            let text = tree.texts.get(path);
            text.is_none_or(|text| {
                packages
                    .iter()
                    .any(|package| text.contains(package.as_str()))
            })
        };
        let is_other = name == "bun.lockb"
            || (OTHER_LOCKS.contains(&name) || name == "deno.lock") && names_one()
            || name == lock::NAME && !used.contains(path) && names_one();
        if is_other {
            return Some(format!(
                "{} holds the packages too, and it is not changed",
                tree.shown(path)
            ));
        }
    }
    None
}

struct Judging<'a> {
    tree: Tree<'a>,
    scripts: Vec<Script>,
    hits: Vec<Hit>,
    /// By row: the words that name the tool, and its dependency entries.
    words: BTreeMap<usize, BTreeSet<String>>,
    entries: BTreeMap<usize, BTreeMap<String, BTreeSet<String>>>,
}

/// What one line of a file says about one tool.
enum Line {
    Starts(String),
    /// A line that names it and starts nothing.
    Leftover,
    Nothing,
}

fn without_comments(text: &str) -> String {
    let mut text = text.to_owned();
    for word in switch_off::COMMENTS.iter().chain(&MORE_COMMENTS) {
        text = text.replace(word, " ");
    }
    text
}

impl Judging<'_> {
    fn words_of(&self, row: usize) -> BTreeSet<String> {
        self.words.get(&row).cloned().unwrap_or_default()
    }

    fn is_dead_config(&self, path: &str, dead: &BTreeSet<usize>) -> bool {
        let is_of = |row: &usize| TABLE.get(*row).is_some_and(|row| row.is_config(path));
        self.tree.is_under(path) && dead.iter().any(is_of)
    }

    fn line(&self, hit: &Hit, row: usize, names: &[&str], dead: &BTreeSet<usize>) -> Line {
        let name = base_name(&hit.path);
        let words = self.words_of(row);
        let is_named = has_any(&hit.text, &words);
        let script = names.iter().find(|script| runs(&hit.text, script));
        if !is_named && script.is_none() {
            return Line::Nothing;
        }
        let dir = hit.path.strip_suffix(MANIFEST).unwrap_or_default();
        let is_read_apart =
            name == MANIFEST && self.tree.manifests.contains_key(dir.trim_end_matches('/'));
        if is_read_apart
            || LOCKS.contains(&name)
            || has_modules_folder(&hit.path)
            || self.is_dead_config(&hit.path, dead)
            || self.tree.is_own(&hit.path, hit.line)
        {
            return Line::Nothing;
        }
        let is_editor = hit.path.split('/').any(|part| part == ".vscode");
        if is_editor
            || UPDATERS.contains(&name)
            || (script.is_none() && !has_any(&without_comments(&hit.text), &words))
        {
            return Line::Leftover;
        }
        Line::Starts(format!("{} names it", self.tree.shown(&hit.path)))
    }

    /// The first thing that keeps a tool, with the tools of `dead` going.
    fn alive(&self, row: usize, dead: &BTreeSet<usize>) -> Option<String> {
        let removable = removable(&self.scripts, dead);
        let words = self.words_of(row);
        let mut names = Vec::new();
        for (at, rows) in &removable {
            let Some(script) = self.scripts.get(*at).filter(|_| rows.contains(&row)) else {
                continue;
            };
            if is_live(script, &self.scripts) {
                return Some(format!("the script {} runs it by its name", script.name));
            }
            names.push(script);
        }
        for (at, script) in self.scripts.iter().enumerate() {
            if removable.contains_key(&at) {
                continue;
            }
            if has_any(&script.text, &words) {
                return Some(format!(
                    "the script {} holds more than this tool",
                    script.name
                ));
            }
            let calls = guard::programs(&script.text);
            let calls = calls.iter().filter(|words| {
                !matches!(words.first().map(String::as_str), Some("echo" | "printf"))
            });
            for call in calls {
                let of = names
                    .iter()
                    .find(|one| own_scripts::names(call, &one.name, one.dir == script.dir));
                if let Some(of) = of {
                    return Some(format!("the script {} calls {}", script.name, of.name));
                }
            }
        }
        let names: Vec<&str> = names.iter().map(|script| script.name.as_str()).collect();
        for manifest in self.tree.manifests.values() {
            let told = self.tree.shown(&manifest.path);
            for (key, value) in manifest.value.as_object().into_iter().flatten() {
                let is_apart = key == "scripts"
                    || DEPENDENCY_SECTIONS.contains(&key.as_str())
                    || key == "trustedDependencies"
                    || CHOICES.contains(&key.as_str());
                if is_apart {
                    continue;
                }
                let text = value.to_string();
                let is_named = has_any(key, &words) || has_any(&text, &words);
                if is_named || names.iter().any(|script| runs(&text, script)) {
                    return Some(format!("the key {key} of {told} names it"));
                }
            }
        }
        for hit in &self.hits {
            if let Line::Starts(why) = self.line(hit, row, &names, dead) {
                return Some(why);
            }
        }
        let is_eslint = TABLE.get(row).is_some_and(|row| row.name == "ESLint");
        let next = || {
            self.tree.manifests.values().find(|manifest| {
                DEPENDENCY_SECTIONS.iter().any(|section| {
                    let spec = manifest.value.get(section).and_then(|all| all.get("next"));
                    spec.is_some_and(|spec| !is_from_16(spec.as_str().unwrap_or_default()))
                })
            })
        };
        if let Some(manifest) = is_eslint.then(next).flatten() {
            return Some(format!(
                "Next.js before 16 in {} runs it in its build",
                self.tree.shown(&manifest.path)
            ));
        }
        None
    }

    fn packages(&self, dead: &BTreeSet<usize>) -> BTreeSet<String> {
        let all = dead.iter().filter_map(|row| self.entries.get(row));
        all.flat_map(|held| held.values().flatten().cloned())
            .collect()
    }
}

/// Whether each version that the range starts with is 16 or later. A range with no number is not known.
fn is_from_16(spec: &str) -> bool {
    let digits: String = spec
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse::<u32>().is_ok_and(|major| major >= 16)
}

/// The package files and the lock as the removal of `dead` writes them.
struct Plan {
    written: BTreeMap<String, String>,
    scripts: Vec<usize>,
}

impl Judging<'_> {
    fn plan(&self, dead: &BTreeSet<usize>) -> Result<Plan, Fault> {
        let packages = self.packages(dead);
        let scripts: Vec<usize> = removable(&self.scripts, dead)
            .into_keys()
            .filter(|at| {
                let script = self.scripts.get(*at);
                script.is_some_and(|script| {
                    let manifest = self.tree.manifests.get(&script.dir);
                    manifest.is_some_and(|manifest| self.tree.is_under(&manifest.path))
                })
            })
            .collect();
        let mut written = BTreeMap::new();
        let mut after: BTreeMap<String, Value> = BTreeMap::new();
        for (dir, manifest) in &self.tree.manifests {
            if !self.tree.is_under(&manifest.path) {
                continue;
            }
            let gone = scripts.iter().filter_map(|at| self.scripts.get(*at));
            let gone: BTreeSet<&str> = gone
                .filter(|script| script.dir == *dir)
                .map(|script| script.name.as_str())
                .collect();
            let text = lock::manifest(&manifest.text, &packages, &gone).map_err(Fault::Unsure)?;
            let value = plain::value(&text).ok().flatten();
            let value = value.ok_or_else(|| Fault::Unsure(format!("{dir} would not be read")))?;
            if text != manifest.text {
                written.insert(manifest.path.clone(), text);
            }
            after.insert(dir.clone(), value);
        }
        let folders = dead.iter().filter_map(|row| self.entries.get(row));
        let locks: BTreeSet<&str> = folders
            .flat_map(|held| held.keys())
            .filter_map(|dir| lock_above(&self.tree, dir))
            .collect();
        for at in locks {
            let path = join(at, lock::NAME);
            let (Some(text), Some(held)) = (self.tree.texts.get(&path), lock_in(&self.tree, at))
            else {
                return Err(Fault::Unsure(format!(
                    "{} cannot be read",
                    self.tree.shown(&path)
                )));
            };
            let manifests: Vec<(&str, &Value)> = held
                .spaces
                .iter()
                .filter_map(|(inner, dir)| Some((inner.as_str(), after.get(dir)?)))
                .collect();
            if manifests.len() != held.spaces.len() {
                return Err(Fault::Unsure(
                    "a package file of a workspace cannot be read".into(),
                ));
            }
            let pruned = lock::prune(text, &packages, &manifests)?;
            if pruned != *text {
                written.insert(path, pruned);
            }
        }
        Ok(Plan { written, scripts })
    }

    /// The tool that a package belongs to.
    fn owner(&self, package: &str, dead: &BTreeSet<usize>) -> Option<usize> {
        dead.iter().copied().find(|row| {
            let held = self.entries.get(row);
            held.is_some_and(|held| held.values().any(|all| all.contains(package)))
        })
    }

    /// The tools that go, with what they write. A tool that stays takes the reason into `kept`.
    fn settle(
        &self,
        mut dead: BTreeSet<usize>,
        kept: &mut BTreeMap<usize, String>,
    ) -> (BTreeSet<usize>, Plan) {
        loop {
            while let Some((row, why)) = dead
                .iter()
                .find_map(|row| Some((*row, self.alive(*row, &dead)?)))
            {
                dead.remove(&row);
                kept.insert(row, why);
            }
            let (row, why) = match self.plan(&dead) {
                Ok(plan) => return (dead, plan),
                Err(Fault::Asks { place, package }) => (
                    self.owner(&package, &dead),
                    format!("{place} in {} asks for {package}", lock::NAME),
                ),
                Err(Fault::Unsure(why)) => {
                    let alone = |row: &&usize| self.plan(&BTreeSet::from([**row])).is_err();
                    let row = dead.iter().find(alone).or_else(|| dead.iter().next_back());
                    (row.copied(), format!("{}: {why}", lock::NAME))
                }
            };
            let Some(row) = row.or_else(|| dead.iter().next_back().copied()) else {
                let none = Plan {
                    written: BTreeMap::new(),
                    scripts: Vec::new(),
                };
                return (dead, none);
            };
            dead.remove(&row);
            kept.insert(row, why);
        }
    }
}

fn parsed_settings(path: &str, text: &str) -> Option<Value> {
    if layers::is_settings(path) {
        layers::parsed(text.as_bytes())
    } else {
        dart_layers::parsed(text.as_bytes())
    }
}

/// The key of a rule that only this tool judges, which no check of Hard Eng runs.
fn rule_key(settings: &Value) -> Option<&'static str> {
    let places = [Some(settings), settings.get("cli")];
    let is_filled = |value: &Value| {
        !(value.is_null()
            || value.as_array().is_some_and(Vec::is_empty)
            || value.as_object().is_some_and(serde_json::Map::is_empty))
    };
    RULE_KEYS.into_iter().find(|key| {
        places.iter().flatten().any(|place| {
            let held = place.get(key);
            if *key == "boundaries" {
                // Its layers are judged by Hard Eng; only its banned calls are not.
                return held
                    .and_then(|held| held.get("calls"))
                    .is_some_and(is_filled);
            }
            held.is_some_and(is_filled)
        })
    })
}

/// Where one of the two readers of settings is started.
#[derive(Default)]
struct Starts {
    anywhere: bool,
    /// The folders of workflow steps that name their working folder.
    folders: BTreeSet<String>,
}

fn starts_reader(text: &str, reader: &str) -> bool {
    let calls = guard::programs(text);
    calls.iter().flatten().any(|word| program(word) == reader)
}

impl Starts {
    fn workflow(&mut self, text: &str, reader: &str) {
        let Ok((file, _)) = version_only::yaml::read(text) else {
            self.anywhere |= has_word(text, reader);
            return;
        };
        let folder_of = |table: Option<&Value>| {
            let run = table?.get("defaults")?.get("run")?;
            run.get("working-directory")?.as_str().map(str::to_owned)
        };
        let whole = folder_of(Some(&Value::Object(file.clone())));
        let jobs = file.get("jobs").and_then(Value::as_object);
        for job in jobs.into_iter().flat_map(|jobs| jobs.values()) {
            let of_job = folder_of(Some(job)).or_else(|| whole.clone());
            let steps = job.get("steps").and_then(Value::as_array);
            let used = job.get("uses").into_iter();
            let used = used.chain(
                steps
                    .into_iter()
                    .flatten()
                    .filter_map(|step| step.get("uses")),
            );
            self.anywhere |= used
                .filter_map(Value::as_str)
                .any(|used| has_word(used, reader));
            for step in steps.into_iter().flatten() {
                let run = step.get("run").and_then(Value::as_str).unwrap_or_default();
                if !starts_reader(run, reader) {
                    // A form of a start that the shell reader does not see.
                    self.anywhere |= guard::plain_calls(run).is_none() && has_word(run, reader);
                    continue;
                }
                let folder = step.get("working-directory").and_then(Value::as_str);
                let folder = folder.map(str::to_owned).or_else(|| of_job.clone());
                let moves = ["cd ", "--root", "--config", "--workspace", " -r ", " -c "];
                match folder {
                    Some(folder)
                        if !folder.contains("${{")
                            && !moves.iter().any(|word| run.contains(word)) =>
                    {
                        let folder = folder.trim_start_matches("./").trim_end_matches('/');
                        self.folders.insert(git::plain_path(folder.as_bytes()));
                    }
                    _ => self.anywhere = true,
                }
            }
        }
    }

    fn found(judging: &Judging<'_>, reader: &str) -> Starts {
        let tree = &judging.tree;
        let mut all = Starts::default();
        let mut workflows = BTreeSet::new();
        for script in &judging.scripts {
            all.anywhere |= starts_reader(&script.text, reader);
        }
        for manifest in tree.manifests.values() {
            let other = manifest.value.as_object().into_iter().flatten();
            let other = other.filter(|(key, _)| {
                ["lint-staged", "husky", "simple-git-hooks"].contains(&key.as_str())
            });
            all.anywhere |= other
                .map(|(_, value)| value.to_string())
                .any(|text| has_word(&text, reader));
        }
        for hit in judging
            .hits
            .iter()
            .filter(|hit| has_word(&hit.text, reader))
        {
            let name = base_name(&hit.path);
            if hit.path.starts_with(".github/workflows/") {
                workflows.insert(hit.path.as_str());
                continue;
            }
            let lower = name.to_ascii_lowercase();
            let is_apart = DOCUMENTS.iter().any(|kind| lower.ends_with(kind))
                || IGNORES.contains(&name)
                || LOCKS.contains(&name)
                || name == MANIFEST
                || layers::is_settings(&hit.path)
                || dart_layers::is_settings(&hit.path)
                || hit
                    .path
                    .split('/')
                    .any(|part| part == ".vscode" || part == "features")
                || has_modules_folder(&hit.path)
                || tree.is_own(&hit.path, hit.line);
            let text = without_comments(&hit.text);
            let is_program = places(&text, reader).any(|at| {
                let before = text.get(..at).and_then(|head| head.chars().next_back());
                before != Some('.')
            });
            all.anywhere |= !is_apart && is_program;
        }
        for path in workflows {
            let name = path.strip_prefix(tree.folder).unwrap_or(path);
            if MADE.contains(&name) || MADE.contains(&path) {
                continue;
            }
            match tree.texts.get(path) {
                Some(text) => all.workflow(text, reader),
                None => all.anywhere = true,
            }
        }
        all
    }
}

/// A tool of Hard Eng itself, whose settings a project may still hold.
struct Reader {
    name: &'static str,
    program: &'static str,
    is_settings: fn(&str) -> bool,
    has_layers: fn(Vec<u8>) -> bool,
}

const READERS: [Reader; 2] = [
    Reader {
        name: "Fallow",
        program: "fallow",
        is_settings: layers::is_settings,
        has_layers: |text| layers::stated(Some(text)).is_some(),
    },
    Reader {
        name: "Dart Decimate",
        program: "dart-decimate",
        is_settings: dart_layers::is_settings,
        has_layers: |text| !dart_layers::stated_in(Some(text)).is_empty(),
    },
];

/// The settings of Fallow and Dart Decimate that state nothing Hard Eng reads, and that nothing starts.
fn settings(judging: &Judging<'_>, removal: &mut Removal) {
    let tree = &judging.tree;
    for reader in &READERS {
        let files: Vec<&String> = tree
            .files
            .iter()
            .filter(|path| tree.is_under(path) && (reader.is_settings)(path))
            .collect();
        if files.is_empty() {
            continue;
        }
        let starts = Starts::found(judging, reader.program);
        if starts.anywhere {
            continue;
        }
        let dir = |path: &str| path.rsplit_once('/').map_or("", |(dir, _)| dir).to_owned();
        let mut read = BTreeSet::new();
        for folder in &starts.folders {
            let mut at = join(tree.folder.trim_end_matches('/'), folder);
            at = at.trim_end_matches('/').to_owned();
            loop {
                let here: Vec<&&String> = files.iter().filter(|path| dir(path) == at).collect();
                if !here.is_empty() || at.is_empty() {
                    read.extend(here.into_iter().map(|path| (*path).clone()));
                    break;
                }
                at = dir(&at);
            }
        }
        let mut gone = Vec::new();
        for path in files {
            if read.contains(path) {
                continue;
            }
            let Some(text) = tree.texts.get(path) else {
                continue;
            };
            let Some(value) = parsed_settings(path, text) else {
                continue;
            };
            match rule_key(&value) {
                Some(key) => removal.left.push(format!(
                    "Kept, and no check runs this rule now: {} holds {key}",
                    tree.shown(path)
                )),
                None if !(reader.has_layers)(text.clone().into_bytes()) => {
                    removal.deleted.insert(path.clone());
                    gone.push(tree.shown(path));
                }
                None => {}
            }
        }
        if !gone.is_empty() {
            removal.gone.push(format!(
                "{} settings: {} out; {NOTHING}",
                reader.name,
                gone.join(", ")
            ));
        }
    }
}

pub(super) fn removal(top: &Path, folder: &str, start: &str) -> Result<Removal, CheckError> {
    let tree = read(top, folder, start)?;
    let scripts = scripts_of(&tree.manifests);
    let mut words = BTreeMap::new();
    let mut held = BTreeMap::new();
    let mut kept = BTreeMap::new();
    let mut present = BTreeSet::new();
    for (at, row) in TABLE.iter().enumerate() {
        let entries = entries(&tree, row);
        let has_config = tree
            .files
            .iter()
            .any(|path| tree.is_under(path) && row.is_config(path));
        let is_in_script = scripts.iter().any(|script| {
            let steps = script.steps.iter().flatten();
            steps
                .into_iter()
                .any(|step| matches!(step, Step::Tool(one) if *one == at))
        });
        if !has_config && entries.is_empty() && !is_in_script {
            continue;
        }
        let named: BTreeSet<String> = row
            .commands
            .iter()
            .chain(row.packages)
            .map(|name| (*name).to_owned())
            .chain(entries.values().flatten().cloned())
            .collect();
        match blocked(&tree, row, &entries) {
            Some(why) => {
                kept.insert(at, why);
            }
            None => {
                present.insert(at);
            }
        }
        words.insert(at, named);
        held.insert(at, entries);
    }
    let mut asked: BTreeSet<String> = words.values().flatten().cloned().collect();
    let all: BTreeSet<usize> = present.clone();
    let candidates = removable(&scripts, &all);
    asked.extend(
        candidates
            .keys()
            .filter_map(|at| scripts.get(*at))
            .map(|script| script.name.clone()),
    );
    for reader in &READERS {
        let is_held = |path: &String| tree.is_under(path) && (reader.is_settings)(path);
        if tree.files.iter().any(is_held) {
            asked.insert(reader.program.into());
        }
    }
    let mut removal = Removal::default();
    if asked.is_empty() {
        return Ok(removal);
    }
    let asked: Vec<&str> = asked.iter().map(String::as_str).collect();
    let hits = git::word_lines(top, start, &asked)?
        .into_iter()
        .map(|(path, line, text)| Hit { path, line, text })
        .collect();
    let judging = Judging {
        tree,
        scripts,
        hits,
        words,
        entries: held,
    };
    let (dead, plan) = judging.settle(present, &mut kept);
    let tree = &judging.tree;
    removal.written = plan.written;
    for at in &dead {
        let Some(row) = TABLE.get(*at) else { continue };
        let mut items: Vec<String> = Vec::new();
        for path in &tree.files {
            if tree.is_under(path) && row.is_config(path) {
                removal.deleted.insert(path.clone());
                items.push(tree.shown(path));
            }
        }
        let packages: BTreeSet<&String> = judging
            .entries
            .get(at)
            .into_iter()
            .flat_map(|held| held.values().flatten())
            .collect();
        items.extend(packages.into_iter().map(ToString::to_string));
        let held = removable(&judging.scripts, &dead);
        let scripts = plan
            .scripts
            .iter()
            .filter(|script| held.get(*script).is_some_and(|rows| rows.contains(at)));
        let scripts: Vec<String> = scripts
            .filter_map(|script| judging.scripts.get(*script))
            .map(|script| {
                let dir = tree.shown(&script.dir);
                if dir.is_empty() {
                    script.name.clone()
                } else {
                    format!("{dir}: {}", script.name)
                }
            })
            .collect();
        match scripts.len() {
            0 => {}
            1 => items.push(format!("the script {}", scripts.join(""))),
            _ => items.push(format!("the scripts {}", scripts.join(", "))),
        }
        if items.is_empty() {
            continue;
        }
        removal
            .gone
            .push(format!("{}: {} out; {NOTHING}", row.name, items.join(", ")));
        let leftovers: BTreeSet<String> = judging
            .hits
            .iter()
            .filter(|hit| matches!(judging.line(hit, *at, &[], &dead), Line::Leftover))
            .map(|hit| tree.shown(&hit.path))
            .collect();
        removal.left.extend(
            leftovers
                .into_iter()
                .map(|path| format!("Left as it is: {path} names {}", row.name)),
        );
    }
    for (at, why) in kept {
        if let Some(row) = TABLE.get(at) {
            removal.kept.push(format!("{} stays: {why}", row.name));
        }
    }
    settings(&judging, &mut removal);
    Ok(removal)
}
