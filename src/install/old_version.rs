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
pub(super) const OLDER: &str = ".hooks/hard-eng.py";
/// It names the commit of the older version that is installed, and its skills.
const RECORD: &str = ".hooks/hard-eng-source.json";
pub(crate) const GATES: &str = "hard-eng.gates.json";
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
/// The further jobs of its workflow in a project with many tests.
const SHARDS: [&str; 2] = ["checks", "tests"];
/// The files of its own repository that hold each line it ever wrote into a workflow or a rule file.
const TEMPLATES: [&str; 4] = [
    ".github/hard-eng.yml",
    ".github/workflows/hard-eng.yml",
    ".github/workflows/pr-text.yml",
    RULES,
];
const RULES: &str = "AGENTS.md";
const RULE_FILES: [&str; 2] = [RULES, "CLAUDE.md"];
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
/// The starts of the commands that the older version wrote for each project. A job of this version does their work.
const COMMON: [&str; 26] = [
    "actionlint",
    "biome",
    "bun install",
    "bun outdated",
    "bun test",
    "dart analyze",
    "dart format",
    "dart pub",
    "dart test",
    "dart-decimate",
    "fallow",
    "flutter analyze",
    "flutter pub",
    "flutter test",
    "gitleaks",
    "osv-scanner",
    "pyrefly",
    "pytest",
    "react-doctor",
    "ruff",
    "semgrep",
    "shellcheck",
    "tsc",
    "uv lock",
    "uv sync",
    "zizmor",
];

/// Read by line, or filled in by the older version for each project.
const FILLED: [&str; 5] = [
    "steps.run",
    "steps.uses",
    "on.push.branches",
    "env.SDK_TOOLS",
    "env.EXTRA_SDK_TOOLS",
];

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
    /// The commands with a list of allowed licences, whole.
    licences: Vec<String>,
    checks: Vec<String>,
    revision: Option<String>,
    top: PathBuf,
}

/// What the older version published at the commit that is installed.
struct Published {
    /// By path, the object of each file.
    objects: BTreeMap<String, String>,
    /// The lines of its templates.
    lines: BTreeSet<String>,
    /// The settings of its workflows.
    settings: BTreeSet<String>,
}

impl Published {
    fn holds(&self, line: &str) -> bool {
        let line = line.trim();
        line.is_empty() || self.lines.contains(line)
    }

    /// The steps and the settings of a workflow that the older version did not write.
    fn own_parts(&self, workflow: &str) -> Vec<String> {
        let workflow = parsed_workflow(workflow);
        let jobs = workflow.get("jobs").and_then(Value::as_object);
        let jobs: Vec<&Value> = jobs.into_iter().flat_map(|jobs| jobs.values()).collect();
        let steps = jobs.iter().filter_map(|job| job.get("steps")?.as_array());
        let all = jobs.iter().copied().chain(steps.flatten());
        let mut own = Vec::new();
        for step in all {
            let word = |name: &str| step.get(name).and_then(Value::as_str).unwrap_or_default();
            own.extend(Some(word("uses")).filter(|uses| !self.holds(uses)));
            own.extend(word("run").lines().filter(|line| !self.holds(line)));
        }
        let mut own: Vec<String> = own.into_iter().map(|line| short(line.trim())).collect();
        let mut settings = settings_of(&workflow);
        settings.retain(|setting| !self.settings.contains(setting));
        own.extend(settings.iter().map(|setting| short(setting)));
        own
    }
}

/// `None` where nothing of the older version is left. A clone can hold its Git hooks after the project moved.
pub(super) fn find(root: &Path) -> Result<Option<Old>, InstallError> {
    let Ok(place) = root.canonicalize() else {
        return Ok(None);
    };
    let Ok(top) = git::repository(&place) else {
        return Ok(None);
    };
    // The project above this folder still uses the hooks of Git.
    if top != place && top.join(OLDER).is_file() {
        return Ok(None);
    }
    let paths = git::tree_paths(&place, "").map_err(failed)?;
    let workflows: Vec<&String> = paths
        .iter()
        .filter(|path| is_old_workflow(&place, path))
        .collect();
    let is_there = |name: &str| paths.iter().any(|path| path == name);
    let is_in_tree = !workflows.is_empty() || [RECORD, OLDER, GATES].into_iter().any(is_there);
    let git_hooks = launchers(&top, is_in_tree)?;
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
                || of_skill(path, SKILL_LINKS) == Some(true) && is_skill_link(root, path)
                || is_scan_rule(root, path)
            {
                self.files.push(path.clone());
            }
        }
        let revision = record.as_ref().and_then(|record| record.get("revision"));
        self.revision = revision.and_then(Value::as_str).map(str::to_owned);
    }

    /// Leaves each file that is not, byte for byte, the one of the installed older version, and each line of the project in a file of both.
    fn keep_own(&mut self, root: &Path) -> Result<(), InstallError> {
        let theirs = published(self.revision.as_deref().unwrap_or_default())?;
        let ours = git::objects_at(root, "HEAD").map_err(failed)?;
        let is_copy = |path: &String| {
            [FOLDER, SKILLS]
                .iter()
                .any(|folder| path.starts_with(folder))
                || OWN.contains(&path.as_str())
        };
        for path in std::mem::take(&mut self.files) {
            let is_same = || {
                let own = ours.get(&path);
                own.is_some() && theirs.objects.get(&path) == own
            };
            if path.starts_with(WORKFLOWS) {
                let own = theirs.own_parts(&text(root, &path).unwrap_or_default());
                if let Some(first) = own.first() {
                    self.named.push(format!(
                        "{path}: it differs from the older version, first at `{first}`. Move what you need into a workflow of its own, then take this one out"
                    ));
                    continue;
                }
            } else if is_copy(&path) && !STATE.contains(&path.as_str()) && !is_same() {
                self.changed.push(path);
                continue;
            }
            self.files.push(path);
        }
        // A skill whose guide the project changed is its own now: all of its files stay, so it still runs.
        let stays = |path: &String| {
            let skill = [SKILL_LINKS, SKILLS]
                .iter()
                .find_map(|folder| path.strip_prefix(folder)?.split('/').next());
            let text = skill.map(|skill| format!("{SKILLS}{skill}/SKILL.md"));
            text.is_some_and(|text| self.changed.contains(&text))
        };
        let (_, files) = std::mem::take(&mut self.files)
            .into_iter()
            .partition::<Vec<_>, _>(stays);
        self.files = files;
        for name in RULE_FILES {
            let held = text(root, name).unwrap_or_default();
            let Some((before, block, after)) = block_of(&held) else {
                continue;
            };
            let own: String = block
                .split_inclusive('\n')
                .filter(|line| !theirs.holds(line))
                .collect();
            let Some(first) = own.lines().next() else {
                continue;
            };
            self.named.push(format!(
                "{name}: this project wrote rules into the older block, and they stay, first `{}`",
                short(first.trim())
            ));
            self.files.retain(|path| path != name);
            self.edits
                .insert(name.to_owned(), format!("{before}{own}\n{after}"));
        }
        self.files.sort();
        // Reading them took a while, and the person can have worked in that time.
        refuse_open_work(root)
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
        let words = |value: &Value| value.as_str().map(str::to_owned);
        let delivery = list(&shipping, "delivery");
        let base = shipping.get("base").and_then(Value::as_str);
        let is_kept = !has_settings && base.is_some();
        if let Some(base) = base.filter(|_| !has_settings) {
            let environments = list(&shipping, "environments");
            let names: Vec<String> = environments.iter().filter_map(words).collect();
            self.edits.insert(
                project::FILE.to_owned(),
                pin::settings_with(base, &names, &delivery),
            );
        }
        self.checks = list(&shipping, "checks").iter().filter_map(words).collect();
        let whole = serde_json::json!({ "path": ".", "checks": list(&gates, "shared") });
        for package in [whole].into_iter().chain(list(&gates, "packages")) {
            let folder = package.get("path").and_then(Value::as_str).unwrap_or(".");
            for check in list(&package, "checks") {
                let command: Vec<String> =
                    list(&check, "command").iter().filter_map(words).collect();
                let command = command.join(" ");
                let is_common = COMMON.iter().any(|start| {
                    let rest = command.strip_prefix(start);
                    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
                });
                if is_common && checks_licences(&command) {
                    self.licences.push(format!("{folder}: {command}"));
                } else if !command.is_empty() && !is_common && !command.contains(OLDER) {
                    self.commands.push(format!("{folder}: {}", short(&command)));
                }
            }
        }
        if !delivery.is_empty() && !is_kept {
            self.commands
                .push(format!("after a merge: {}", Value::Array(delivery)));
        }
        Ok(())
    }

    fn plan_edits(&mut self, root: &Path, paths: &[String]) -> Result<(), InstallError> {
        for name in [hooks::CLAUDE, hooks::CODEX, hooks::ANTIGRAVITY] {
            if !root.join(name).is_symlink()
                && let Some(text) = text(root, name)
                && let Some(new) = hooks::without_old(name, &text)?
            {
                self.edits.insert(name.to_owned(), new);
            }
        }
        for name in RULE_FILES.into_iter().chain([".gitignore", ROLES]) {
            let is_file = !root.join(name).is_symlink() && paths.iter().any(|path| path == name);
            let Some(old) = text(root, name).filter(|_| is_file) else {
                continue;
            };
            let new = match name {
                ".gitignore" => old
                    .split_inclusive('\n')
                    .filter(|line| line.trim() != ".git/")
                    .collect(),
                ROLES => between(&old, OVERLAY, ")").unwrap_or_else(|| old.clone()),
                _ => block_of(&old).map_or_else(
                    || old.clone(),
                    |(before, _, after)| format!("{before}{after}"),
                ),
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
                "on a branch with no open change, run `{command} {FLAG}`. It takes these out, installs this version, and names what is left for you. A file whose text this project changed stays. The revert of that one commit brings the older version back, and a push from a branch that holds it starts it."
            ),
        }
    }

    /// Reads what must stay. Changes nothing, and refuses where no revert could bring the older version back.
    pub(super) fn weigh(&mut self, root: &Path) -> Result<(), InstallError> {
        if !self.is_in_tree() {
            return Ok(());
        }
        refuse_open_work(root)?;
        self.keep_own(root)
    }

    /// Takes each piece out. Gives what the person must know.
    pub(super) fn take_out(&self, root: &Path) -> Result<String, InstallError> {
        let failed = |name: &str, error: &io::Error| {
            InstallError::new(
                format!("cannot take out {name}: {error}."),
                "repair that fault".into(),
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
                _ if own.is_file() && !self.git_hooks.contains(&own) => fs::rename(&own, hook),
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
                "\nLeft for you, because you wrote it or it still names the older version:{}",
                listed(&left)
            ));
        }
        if !self.licences.is_empty() {
            said.push_str(&format!(
                "\nThe older version also checked the licences of packages with the commands below. This version does not: a package with a licence that you do not allow would pass. Known holes are still checked. Next step: to keep the licence check, run each command in a workflow of your own, with osv-scanner installed, in the folder before the colon (`.` is the top of the project):{}",
                listed(&self.licences)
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

/// The job `packages` looks for known holes only, and no job reads a list of licences.
fn checks_licences(command: &str) -> bool {
    let mut words = command.split(' ');
    words.next() == Some("osv-scanner")
        && words.any(|word| {
            let name = word.split('=').next().unwrap_or(word);
            matches!(name, "--licenses" | "-licenses")
                || name.starts_with("--experimental-licenses")
        })
}

fn refuse_open_work(root: &Path) -> Result<(), InstallError> {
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
    Ok(())
}

fn listed(lines: &[String]) -> String {
    lines.iter().map(|line| format!("\n- {line}")).collect()
}

/// The base branch that this text of the older settings names.
pub(crate) fn named_base(text: &str) -> Option<String> {
    let gates: Value = serde_json::from_str(text).ok()?;
    let base = gates.pointer("/shipping/base")?;
    base.as_str().map(str::to_owned)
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

/// The text before the block of the older version, the block, and the text after it.
fn block_of(text: &str) -> Option<(&str, &str, &str)> {
    let (before, rest) = text.split_once(START)?;
    let (block, after) = rest.split_once(END)?;
    Some((before, block, after.trim_start()))
}

fn short(line: &str) -> String {
    let mut short: String = line.chars().take(LONGEST).collect();
    if short.len() < line.len() {
        short.push_str(" ...");
    }
    short
}

/// The files of the older version at this commit of it.
fn published(revision: &str) -> Result<Published, InstallError> {
    let read = || -> Result<Published, GitError> {
        let folder = TempFolder::create("hard-eng-old").map_err(|error| GitError(error.0))?;
        let place = folder.path();
        let start = |words: &[&str]| -> Result<(), GitError> {
            let mut command = git::plain_command(place)?;
            // A server that says nothing for this time ends the wait.
            command.args(["-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=30"]);
            let done = command.args(words).output();
            let done = done.map_err(|error| GitError(error.to_string()))?;
            if done.status.success() {
                return Ok(());
            }
            Err(GitError(git::escaped(&done.stderr).trim().to_owned()))
        };
        start(&["init", "--quiet"])?;
        start(&["remote", "add", "origin", &source()])?;
        let few = ["--quiet", "--depth=1", "--filter=blob:none"];
        start(&[&["fetch"], few.as_slice(), &["origin", revision]].concat())?;
        let objects = git::objects_at(place, "FETCH_HEAD")?;
        let there: Vec<&str> = TEMPLATES
            .into_iter()
            .filter(|name| objects.contains_key(*name))
            .collect();
        if !there.is_empty() {
            start(
                &[
                    &["checkout", "--quiet", "FETCH_HEAD", "--"],
                    there.as_slice(),
                ]
                .concat(),
            )?;
        }
        let texts: Vec<String> = there.iter().filter_map(|name| text(place, name)).collect();
        // A step stands as `- run: text` or `uses: action # version` in the file, and as its value in the parsed workflow.
        let value = |line: &str| -> Option<String> {
            let line = line.strip_prefix("- ").unwrap_or(line);
            let words = ["run: ", "uses: "];
            let value = words.iter().find_map(|word| line.strip_prefix(word))?;
            Some(value.split(" # v").next().unwrap_or(value).to_owned())
        };
        let all = texts.iter().flat_map(|text| text.lines()).map(str::trim);
        let lines = all.flat_map(|line| [Some(line.to_owned()), value(line)]);
        let workflows = texts.iter().map(|text| parsed_workflow(text));
        Ok(Published {
            settings: workflows.flat_map(|one| settings_of(&one)).collect(),
            lines: lines.flatten().collect(),
            objects,
        })
    };
    let is_commit = revision.len() == 40 && revision.bytes().all(|byte| byte.is_ascii_hexdigit());
    let read = if is_commit {
        read()
    } else {
        Err(GitError("it is no commit".into()))
    };
    read.map_err(|error| {
        InstallError::new(
            format!(
                "the files of the older version, commit {revision:?} of {SOURCE}, cannot be read, so it is not known what this project wrote itself: {}.",
                error.0
            ),
            format!("get a connection to GitHub, and see that {RECORD} is there and names that commit"),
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

/// A workflow with no other jobs than those of the older version.
fn is_old_workflow(root: &Path, path: &str) -> bool {
    let Some(text) = path
        .strip_prefix(WORKFLOWS)
        .and_then(|_| text(root, path))
        .filter(|text| text.contains(".hooks"))
    else {
        return false;
    };
    let workflow = parsed_workflow(&text);
    let jobs = workflow.get("jobs").and_then(Value::as_object);
    jobs.is_some_and(|jobs| {
        let mut names = jobs.keys().map(String::as_str);
        names.clone().any(|job| JOBS.contains(&job))
            && names.all(|job| JOBS.contains(&job) || SHARDS.contains(&job))
    })
}

fn parsed_workflow(text: &str) -> Value {
    yaml_serde::from_str(text).unwrap_or_default()
}

/// Each value of a workflow with the names above it, but for the steps, which `own_parts` reads by line, and for what the older version filled in for each project.
fn settings_of(workflow: &Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut open = vec![(String::new(), workflow)];
    while let Some((name, value)) = open.pop() {
        if FILLED.iter().any(|filled| name.ends_with(filled)) {
            continue;
        }
        match value {
            Value::Object(parts) if !parts.is_empty() => {
                open.extend(parts.iter().map(|(part, value)| {
                    // A job that runs in shards has another name with the same settings.
                    let part = if name == "jobs" { "*" } else { part };
                    let above = if name.is_empty() { "" } else { "." };
                    (format!("{name}{above}{part}"), value)
                }));
            }
            Value::Array(parts) if !parts.is_empty() => {
                open.extend(parts.iter().map(|value| (name.clone(), value)));
            }
            Value::String(text) => {
                found.insert(format!("{name}: {}", text.trim()));
            }
            _ => {
                found.insert(format!("{name}: {value}"));
            }
        }
    }
    found
}

/// A link of the older version from this name to its own skill of the same name.
fn is_skill_link(root: &Path, path: &str) -> bool {
    let skill = path.strip_prefix(SKILL_LINKS).unwrap_or(path);
    fs::read_link(root.join(path))
        .is_ok_and(|target| target.ends_with(Path::new(SKILLS).join(skill)))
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
        let set = git::hooks_path(root).map_err(failed)?;
        let set = set.map(|set| root.join(set));
        folders.extend(set.filter(|set| set.starts_with(root)));
        folders.sort();
        folders.dedup();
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

/// How the project gets back what `take_out` took and what `apply` wrote, when this version cannot be installed.
pub(super) struct WayBack {
    /// The hooks of Git and the ones of the project beside them, then the files of the project. `None`: no such file.
    held: Vec<(PathBuf, Option<Held>)>,
    /// How a message names the older push hook, when an own one stands beside it.
    own_push: Option<String>,
}

enum Held {
    Link(PathBuf),
    File(Vec<u8>, fs::Permissions),
}

impl WayBack {
    pub(super) fn of(old: &Old, root: &Path) -> Result<WayBack, InstallError> {
        let hooks = old.git_hooks.iter();
        let mut paths: Vec<PathBuf> = hooks
            .flat_map(|hook| [hook.clone(), beside(hook)])
            .collect();
        if old.is_in_tree() {
            let taken = old.files.iter().chain(old.edits.keys()).map(String::as_str);
            let written = super::FILES
                .into_iter()
                .chain(pin::FILES)
                .chain([super::gitlab::TOP]);
            let names: BTreeSet<&str> = taken.chain(written).chain([project::FILE]).collect();
            paths.extend(names.into_iter().map(|name| root.join(name)));
        }
        let mut held = Vec::new();
        for path in paths {
            let read = || -> io::Result<Option<Held>> {
                let found = match fs::symlink_metadata(&path) {
                    Ok(found) => found,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
                    Err(error) => return Err(error),
                };
                if found.is_symlink() {
                    return fs::read_link(&path).map(|to| Some(Held::Link(to)));
                }
                fs::read(&path).map(|text| Some(Held::File(text, found.permissions())))
            };
            let was = read().map_err(|error| unreadable(&shown(&path), &error))?;
            held.push((path, was));
        }
        let mut hooks = old.git_hooks.iter();
        let own_push = hooks
            .find(|hook| {
                let own = beside(hook);
                hook.ends_with("pre-push") && own.is_file() && !old.git_hooks.contains(&own)
            })
            .map(|hook| old.shown(hook));
        Ok(WayBack { held, own_push })
    }

    /// The fault, with word on what is back.
    pub(super) fn go(self, root: &Path, error: InstallError) -> InstallError {
        let failed: Vec<String> = self.held.iter().filter_map(put_back).collect();
        let said = match failed.first() {
            None => "Nothing is changed: the older version is there as before.".to_owned(),
            Some(why) => format!(
                "Bringing the older version back failed too: {why}. `git -C {} restore .` brings its files back.",
                git::shell_word(root)
            ),
        };
        // The launcher of the older version stands at this name again, and starts the own hook beside it.
        let next = match &self.own_push {
            Some(name) => [":", " "].iter().fold(error.next, |next, end| {
                next.replace(&format!(" {name}{end}"), &format!(" {name}.project{end}"))
            }),
            None => error.next,
        };
        InstallError {
            reason: format!("{} {said}", error.reason.trim_end()),
            next,
        }
    }
}

/// Makes one file as it was. Gives the fault, so that the others still come back.
fn put_back((path, held): &(PathBuf, Option<Held>)) -> Option<String> {
    let write = || -> io::Result<()> {
        match fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let Some(held) = held else {
            return Ok(());
        };
        if let Some(above) = path.parent() {
            fs::create_dir_all(above)?;
        }
        match held {
            Held::Link(to) => std::os::unix::fs::symlink(to, path),
            Held::File(text, mode) => {
                fs::write(path, text)?;
                fs::set_permissions(path, mode.clone())
            }
        }
    };
    write().err().map(|why| format!("{}: {why}", shown(path)))
}
