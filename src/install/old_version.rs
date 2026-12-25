//! The older Hard Eng, a set of Python programs in `.hooks/`: what it left in a project, and its way out.

use super::{InstallError, failed, hooks, pin, unreadable};
use crate::git::{self, GitError, shown};
use crate::project;
use crate::tools::sha256_hex;
use crate::work::TempFolder;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) const FLAG: &str = "--replace-old";
const FOLDER: &str = ".hooks/";
/// It names the commit of the older version that is installed, and its skills.
const RECORD: &str = ".hooks/hard-eng-source.json";
const GATES: &str = "hard-eng.gates.json";
const SOURCE: &str = "https://github.com/sgaabdu4/hard-eng";
/// Settings and records that only the older version reads. They differ in each project.
const STATE: [&str; 4] = [
    RECORD,
    GATES,
    "hard-eng.debt.json",
    "hard-eng.shard-times.json",
];
const OWN: [&str; 3] = [
    ".agents/biome.json",
    ".claude/output-styles/biome.json",
    ".codex/rules/hard-eng.rules",
];
const SKILLS: &str = ".agents/skills/";
const LONGEST: usize = 120;
const SKILL_LINKS: &str = ".claude/skills/";
/// Guides about tools, which came with the older version and need nothing of it.
const KEPT_SKILLS: [&str; 2] = ["appwrite-backend", "building-flutter-apps"];
const WORKFLOWS: &str = ".github/workflows/";
const JOBS: [&str; 3] = ["hard-eng", "pr-text", "remove-claude-footer"];
const START: &str = "<!-- hard-eng:start -->\n";
const END: &str = "<!-- hard-eng:end -->";
const SCAN_RULE: &str = "replace Semgrep's default test exclusions";
const ROLES: &str = ".claude/rules/model-roles.md";
const OVERLAY: &str = " (with optional machine-local overlay at ";
/// Each text that the older version ever wrote as a hook of Git.
const LAUNCHERS: [&str; 8] = [
    "b6422a92776c8f42b73e261da83869f776d3ec25ed0046bf69ac3aab2c2e3c86",
    "06b71992f1c85032c51cc30daef255fbc3098b53ddcc99863a94ac75cc312c73",
    "81e6ba0f4d116385782feed78edf1122c7336ee91c538c075c624c62c71490f6",
    "536fd8c92b45637ab491271a0380ba51e35e7baa4974671399be0f52b26367dd",
    "3206843a59f8091c747d7f43d9f9b20b6075d74da44dd283ad30c60459880590",
    "94105dd394ec1b1e235324e599ebaf483ff82a93abbe851e313c330d2d8aeed4",
    "a7fe85fcec706466459d46de4f959e51de1c165ae2dae1ff61262381399f35a9",
    "558fa2399ae7e36f62f16215860e2b938cf05e4aa2c6e6cf5caa105a63ee4ad0",
];
/// A line with one of these leads nowhere once the older version is out.
const SIGNS: [&str; 7] = [
    ".hooks/",
    "hard-eng.py",
    GATES,
    "hard-eng.debt.json",
    "hard-eng.yml",
    r"\.hooks\/",
    r"hard-eng\.gates",
];
/// `setup` writes this file in its new place and changes the settings that name it.
const TYPES: &str = "untrusted-input.d.ts";
const HISTORY: [&str; 2] = ["features/", ".agents/learning/"];
/// The first words of a command that is of the project and that no job here starts by itself.
const PROGRAMS: [&str; 5] = ["bash", "node", "python3", "sh", "uv"];

/// What the older version left in a project.
#[derive(Default)]
pub(super) struct Old {
    files: Vec<String>,
    /// The new text of each file that holds a part of it.
    edits: BTreeMap<String, String>,
    git_hooks: Vec<PathBuf>,
    changed: Vec<String>,
    /// The other files with the lines that still name it.
    named: Vec<String>,
    commands: Vec<String>,
    checks: Vec<String>,
    revision: Option<String>,
    top: PathBuf,
}

/// `None` where nothing of the older version is left. A clone can hold its Git hooks after the project moved.
pub(super) fn find(root: &Path) -> Result<Option<Old>, InstallError> {
    let Ok(place) = root.canonicalize() else {
        return Ok(None);
    };
    let Ok(top) = git::repository(&place) else {
        return Ok(None);
    };
    let paths = git::tree_paths(&place, "").map_err(failed)?;
    let workflows: Vec<&String> = paths
        .iter()
        .filter(|path| is_old_workflow(&place, path))
        .collect();
    let is_there = |name: &str| paths.iter().any(|path| path == name);
    let is_in_tree = !workflows.is_empty()
        || [RECORD, ".hooks/hard-eng.py", GATES]
            .into_iter()
            .any(is_there);
    let git_hooks = launchers(&place, is_in_tree)?;
    let mut old = Old {
        git_hooks,
        top,
        ..Old::default()
    };
    if !is_in_tree {
        return Ok((!old.git_hooks.is_empty()).then_some(old));
    }
    old.files = workflows.into_iter().cloned().collect();
    old.sort_files(&place, &paths);
    old.read_gates(&place, is_there(project::FILE))?;
    old.plan_edits(&place, &paths)?;
    old.name_lines(&place, &paths);
    old.files.sort();
    Ok(Some(old))
}

impl Old {
    pub(super) fn is_in_tree(&self) -> bool {
        !self.files.is_empty() || !self.edits.is_empty() || !self.changed.is_empty()
    }

    fn sort_files(&mut self, root: &Path, paths: &[String]) {
        let record = text(root, RECORD).and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let skills: Vec<&str> = record
            .iter()
            .filter_map(|record| record.get("skills")?.as_array())
            .flatten()
            .filter_map(Value::as_str)
            .filter(|skill| !KEPT_SKILLS.contains(skill))
            .collect();
        let of_skill = |path: &str, folder: &str| {
            let below = path.strip_prefix(folder)?;
            let skill = below.split('/').next()?;
            skills
                .contains(&skill)
                .then(|| below == skill || folder == SKILLS)
        };
        for path in paths {
            if path.starts_with(FOLDER)
                || of_skill(path, SKILLS) == Some(true)
                || OWN.contains(&path.as_str())
                || STATE.contains(&path.as_str())
                || of_skill(path, SKILL_LINKS) == Some(true) && root.join(path).is_symlink()
                || is_scan_rule(root, path)
            {
                self.files.push(path.clone());
            }
        }
        let revision = record.as_ref().and_then(|record| record.get("revision"));
        self.revision = revision.and_then(Value::as_str).map(str::to_owned);
    }

    /// Leaves each file that is not, byte for byte, the one of the installed older version.
    fn keep_changed(&mut self, root: &Path) -> Result<(), InstallError> {
        let is_copy = |path: &String| {
            [FOLDER, SKILLS]
                .iter()
                .any(|folder| path.starts_with(folder))
                || OWN.contains(&path.as_str())
        };
        let (copies, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.files)
            .into_iter()
            .partition(|path| is_copy(path) && !STATE.contains(&path.as_str()));
        self.files = others;
        if copies.is_empty() {
            return Ok(());
        }
        let theirs = published(self.revision.as_deref().unwrap_or_default())?;
        let ours = git::objects_at(root, "HEAD").map_err(failed)?;
        for path in copies {
            if ours
                .get(&path)
                .is_some_and(|own| theirs.get(&path) == Some(own))
            {
                self.files.push(path);
            } else {
                self.changed.push(path);
            }
        }
        self.files.sort();
        Ok(())
    }

    fn read_gates(&mut self, root: &Path, has_settings: bool) -> Result<(), InstallError> {
        let Some(text) = text(root, GATES) else {
            return Ok(());
        };
        let gates: Value = serde_json::from_str(&text).map_err(|why| {
            InstallError::new(
                format!("{GATES} is not JSON: {why}."),
                format!("repair {GATES}"),
            )
        })?;
        let list = |value: &Value, name: &str| {
            let list = value.get(name).and_then(Value::as_array);
            list.cloned().unwrap_or_default()
        };
        let shipping = gates.get("shipping").cloned().unwrap_or_default();
        if let Some(base) = shipping.get("base").and_then(Value::as_str)
            && !has_settings
        {
            self.edits
                .insert(project::FILE.to_owned(), pin::settings(base));
        }
        let words = |value: &Value| value.as_str().map(str::to_owned);
        self.checks = list(&shipping, "checks").iter().filter_map(words).collect();
        let whole = serde_json::json!({ "path": ".", "checks": list(&gates, "shared") });
        for package in [whole].into_iter().chain(list(&gates, "packages")) {
            let folder = package.get("path").and_then(Value::as_str).unwrap_or(".");
            for check in list(&package, "checks") {
                let command: Vec<String> =
                    list(&check, "command").iter().filter_map(words).collect();
                let [first, rest @ ..] = command.as_slice() else {
                    continue;
                };
                let is_script = first == "bun" && rest.first().is_some_and(|word| word == "run");
                if is_script || PROGRAMS.contains(&first.as_str()) {
                    let command = command.join(" ");
                    let mut short: String = command.chars().take(LONGEST).collect();
                    if short.len() < command.len() {
                        short.push_str(" ...");
                    }
                    self.commands.push(format!("{folder}: {short}"));
                }
            }
        }
        if let Some(delivery) = shipping
            .get("delivery")
            .filter(|value| value.as_array().is_some_and(|steps| !steps.is_empty()))
        {
            self.commands.push(format!("after a merge: {delivery}"));
        }
        Ok(())
    }

    fn plan_edits(&mut self, root: &Path, paths: &[String]) -> Result<(), InstallError> {
        for name in [hooks::CLAUDE, hooks::CODEX, hooks::ANTIGRAVITY] {
            if let Some(text) = text(root, name)
                && let Some(new) = hooks::without_old(name, &text)?
            {
                self.edits.insert(name.to_owned(), new);
            }
        }
        for name in ["AGENTS.md", "CLAUDE.md", ".gitignore", ROLES] {
            let Some(old) = text(root, name).filter(|_| paths.iter().any(|path| path == name))
            else {
                continue;
            };
            let new = match name {
                ".gitignore" => old
                    .split_inclusive('\n')
                    .filter(|line| line.trim() != ".git/")
                    .collect(),
                ROLES => between(&old, OVERLAY, ")").unwrap_or_else(|| old.clone()),
                _ => between(&old, START, END)
                    .map_or_else(|| old.clone(), |text| text.trim_start().to_owned()),
            };
            if new.trim().is_empty() {
                self.files.push(name.to_owned());
            } else if new != old {
                self.edits.insert(name.to_owned(), new);
            }
        }
        Ok(())
    }

    fn name_lines(&mut self, root: &Path, paths: &[String]) {
        let gone: BTreeSet<&String> = self.files.iter().chain(&self.changed).collect();
        for path in paths {
            if gone.contains(path)
                || self.git_hooks.contains(&root.join(path))
                || HISTORY.iter().any(|folder| path.starts_with(folder))
                || root.join(path).is_symlink()
            {
                continue;
            }
            let Some(text) = self.edits.get(path).cloned().or_else(|| text(root, path)) else {
                continue;
            };
            let lines: Vec<String> = (1..)
                .zip(text.lines())
                .filter(|(_, line)| {
                    !line.contains(TYPES) && SIGNS.iter().any(|sign| line.contains(sign))
                })
                .map(|(number, _)| number.to_string())
                .collect();
            if !lines.is_empty() {
                let word = if lines.len() == 1 { "line" } else { "lines" };
                self.named
                    .push(format!("{path}: {word} {}", lines.join(", ")));
            }
        }
    }

    /// One line for each piece, and one for a whole folder.
    fn pieces(&self) -> Vec<String> {
        let mut folders: BTreeMap<String, usize> = BTreeMap::new();
        let mut lines = Vec::new();
        for path in &self.files {
            let folder = if path.starts_with(FOLDER) {
                ".hooks".to_owned()
            } else if let Some(skill) = path
                .strip_prefix(SKILLS)
                .and_then(|rest| rest.split('/').next())
            {
                format!("{SKILLS}{skill}")
            } else if path.starts_with(SKILL_LINKS) {
                SKILL_LINKS.trim_end_matches('/').to_owned()
            } else {
                lines.push(path.clone());
                continue;
            };
            *folders.entry(folder).or_default() += 1;
        }
        let folders = folders.into_iter().map(|(folder, count)| {
            let word = if count == 1 { "file" } else { "files" };
            format!("{folder}: {count} {word}")
        });
        let edits = self.edits.keys().filter(|name| *name != project::FILE);
        folders
            .chain(lines)
            .chain(edits.map(|name| format!("{name}: only its part of the older version")))
            .chain(self.git_hooks.iter().map(|hook| self.shown(hook)))
            .collect()
    }

    fn shown(&self, hook: &Path) -> String {
        shown(hook.strip_prefix(&self.top).unwrap_or(hook))
    }

    pub(super) fn refusal(&self, command: &str) -> InstallError {
        InstallError {
            reason: format!(
                "this project holds the older Hard Eng, which this version replaces:{}\n",
                listed(&self.pieces())
            ),
            next: format!(
                "on a branch with no open change, run `{command} {FLAG}`. It takes these out, installs this version, and names what is left for you. A file whose text this project changed stays. The revert of that one commit brings the older version back."
            ),
        }
    }

    /// Takes each piece out. Gives what the person must know.
    pub(super) fn take_out(mut self, root: &Path) -> Result<String, InstallError> {
        if self.is_in_tree() {
            let open = git::uncommitted(root).map_err(failed)?;
            let open: Vec<String> = open
                .into_iter()
                .filter(|path| !path.starts_with(".he/"))
                .collect();
            if !open.is_empty() {
                return Err(InstallError::new(
                    format!(
                        "these files have changes that are in no commit, so no revert could bring the older version back as it was:{}\n",
                        listed(&open)
                    ),
                    "commit them, or put them away".into(),
                ));
            }
            self.keep_changed(root)?;
        }
        let failed = |name: &str, error: &io::Error| {
            InstallError::new(
                format!("cannot take out {name}: {error}."),
                "repair that fault, bring the files back with `git restore .`".into(),
            )
        };
        for name in &self.files {
            remove(root, name).map_err(|error| failed(name, &error))?;
        }
        for (name, text) in &self.edits {
            fs::write(root.join(name), text).map_err(|error| failed(name, &error))?;
        }
        for hook in &self.git_hooks {
            let own = beside(hook);
            let inside = hook.strip_prefix(&self.top).ok();
            let tracked = inside
                .filter(|path| !path.starts_with(".git"))
                .and_then(Path::to_str);
            let done = match tracked {
                _ if own.is_file() => fs::rename(&own, hook),
                Some(name) => remove(&self.top, name),
                None => fs::remove_file(hook),
            };
            done.map_err(|error| failed(&self.shown(hook), &error))?;
        }
        Ok(self.report())
    }

    fn report(&self) -> String {
        let mut said = format!(
            "hard-eng install: took out the older Hard Eng:{}",
            listed(&self.pieces())
        );
        let mut left: Vec<String> = self
            .changed
            .iter()
            .map(|path| {
                format!("{path}: this project changed or added it. Take it out, or move it if you need it")
            })
            .collect();
        left.extend(self.named.iter().cloned());
        if !left.is_empty() {
            said.push_str(&format!(
                "\nLeft for you, because these files are yours and still name the older version:{}",
                listed(&left)
            ));
        }
        if !self.commands.is_empty() {
            said.push_str(&format!(
                "\nThe older version ran these commands of the project. See that something still runs each one that you need:{}",
                listed(&self.commands)
            ));
        }
        if !self.checks.is_empty() {
            said.push_str(&format!(
                "\nThe branch rule of the host asked for these checks: {}. After the merge it must ask for the new ones, and `hard-eng branch-rules` names them.",
                self.checks.join(", ")
            ));
        }
        said
    }
}

fn listed(lines: &[String]) -> String {
    lines.iter().map(|line| format!("\n- {line}")).collect()
}

fn text(root: &Path, name: &str) -> Option<String> {
    fs::read_to_string(root.join(name)).ok()
}

/// The text without its first part from `start` to `end`, or `None` where it has no such part.
fn between(text: &str, start: &str, end: &str) -> Option<String> {
    let (before, rest) = text.split_once(start)?;
    let (_, after) = rest.split_once(end)?;
    Some(format!("{before}{after}"))
}

/// By path, the object of each file of the older version at this commit of it.
fn published(revision: &str) -> Result<BTreeMap<String, String>, InstallError> {
    let read = || -> Result<BTreeMap<String, String>, GitError> {
        let folder = TempFolder::create("hard-eng-old").map_err(|error| GitError(error.0))?;
        let place = folder.path();
        let source = source();
        for words in [
            vec!["init", "--quiet"],
            vec![
                "fetch",
                "--quiet",
                "--depth=1",
                "--filter=blob:none",
                &source,
                revision,
            ],
        ] {
            let mut command = git::plain_command(place)?;
            let done = command.args(&words).output();
            let done = done.map_err(|error| GitError(error.to_string()))?;
            if !done.status.success() {
                return Err(GitError(git::escaped(&done.stderr).trim().to_owned()));
            }
        }
        git::objects_at(place, "FETCH_HEAD")
    };
    read().map_err(|error| {
        InstallError::new(
            format!(
                "the files of the older version, commit {revision:?} of {SOURCE}, cannot be read, so it is not known which of them this project changed: {}.",
                error.0
            ),
            format!("get a connection to GitHub, and see that {RECORD} names that commit"),
        )
    })
}

fn source() -> String {
    #[cfg(debug_assertions)]
    if let Ok(given) = std::env::var("HARD_ENG_TEST_OLD_SOURCE") {
        return given;
    }
    SOURCE.into()
}

/// A workflow that starts the older version and does nothing else.
fn is_old_workflow(root: &Path, path: &str) -> bool {
    let Some(text) = path
        .strip_prefix(WORKFLOWS)
        .and_then(|_| text(root, path))
        .filter(|text| text.contains(".hooks"))
    else {
        return false;
    };
    let workflow = yaml_serde::from_str::<Value>(&text).unwrap_or_default();
    let jobs = workflow.get("jobs").and_then(Value::as_object);
    jobs.is_some_and(|jobs| jobs.keys().all(|job| JOBS.contains(&job.as_str())))
}

fn is_scan_rule(root: &Path, path: &str) -> bool {
    path.rsplit('/').next() == Some(".semgrepignore")
        && text(root, path)
            .is_some_and(|text| text.contains(SCAN_RULE) && text.lines().count() == 1)
}

/// The hooks of Git that hold a text of the older version.
fn launchers(root: &Path, is_in_tree: bool) -> Result<Vec<PathBuf>, InstallError> {
    let mut folders = vec![git::common_dir(root).map_err(failed)?.join("hooks")];
    if is_in_tree {
        folders.extend([".githooks", ".husky"].map(|name| root.join(name)));
    }
    let mut found = Vec::new();
    for folder in folders {
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(unreadable(&shown(&folder), &error)),
        };
        for entry in entries {
            let hook = entry
                .map_err(|error| unreadable(&shown(&folder), &error))?
                .path();
            let is_old = match fs::read_link(&hook) {
                Ok(target) => target.ends_with(".hooks/hard-eng.py"),
                Err(_) => fs::read(&hook)
                    .is_ok_and(|text| LAUNCHERS.contains(&sha256_hex(&text).as_str())),
            };
            if is_old {
                found.push(hook);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Where the older version put the project's own hook of the same name, which it started first.
fn beside(hook: &Path) -> PathBuf {
    let mut name = hook.as_os_str().to_owned();
    name.push(".project");
    name.into()
}

/// Removes the file, and each folder above it that is empty then or holds only compiled Python.
fn remove(root: &Path, name: &str) -> io::Result<()> {
    let path = root.join(name);
    fs::remove_file(&path)?;
    for folder in path
        .ancestors()
        .skip(1)
        .take_while(|folder| *folder != root)
    {
        let cache = folder.join("__pycache__");
        let is_last = fs::read_dir(folder)?.count() == 1;
        if name.starts_with(FOLDER) && is_last && cache.is_dir() {
            fs::remove_dir_all(cache)?;
        }
        if fs::remove_dir(folder).is_err() {
            break;
        }
    }
    Ok(())
}
