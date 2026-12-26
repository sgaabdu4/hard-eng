mod disk;
#[cfg(test)]
mod tests;
use crate::bunfig;
use crate::git;
use crate::graph::{self, DEPENDENCY_SECTIONS};
use crate::jobs;
use crate::store::Store;
use crate::tools::sha256_hex;
use crate::work::{self, KEPT_ENV, TEST_ENV, TOOL_ENV};
pub(crate) use disk::{Disk, Packages};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const FORMAT: &str = "hard-eng-store 1";
const BUNFIG: &str = "bunfig.toml";
const SETTINGS: [&str; 4] = [BUNFIG, "package.json", "tsconfig.json", "jsconfig.json"];
const ABOVE_ROOT: [&str; 4] = [
    "package.json",
    "tsconfig.json",
    "jsconfig.json",
    "node_modules",
];
const MODE_BITS: u32 = 0o7777;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unnamed(pub String, pub(crate) Repair, pub(crate) Part);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Digest,
    Settings,
}

impl Unnamed {
    fn in_settings(self) -> Self {
        Self(self.0, self.1, Part::Settings)
    }

    /// True when a file moved during the reading, so that another reading can settle it.
    pub(crate) fn is_moved(&self) -> bool {
        matches!(self.1, Repair::Changed)
    }

    /// The first line of a run whose jobs found nothing, but whose results count for no job.
    pub(crate) fn unsettled(&self, command: &str) -> String {
        format!(
            "hard-eng {command}: fail, the jobs ran and found nothing, but no result counts, because {}. {}",
            self.0,
            self.1.step()
        )
    }

    pub(crate) fn store_note(&self) -> String {
        format!("result store: not used ({}. {})", self.0, self.1.step())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Repair {
    Read,
    Records,
    Install,
    Repository,
    Retry,
    Ancestor,
    Nested,
    Link,
    Name,
    Special,
    Changed,
    ProjectFile,
    Path,
    Json,
    Relative,
    Extends,
    Circle,
    GitFolder,
    Chain,
    Graph,
    Text,
    Bunfig,
    Preload,
    Source,
    Tool,
}

impl Repair {
    pub(crate) fn step(self) -> &'static str {
        match self {
            Self::Records => "Move the store and records folders outside the project.",
            Self::Install => "Install the project packages.",
            Self::Repository => "Run from a project inside the repository.",
            Self::Retry => "Retry with the project files available and unchanged.",
            Self::Ancestor => "Move the project out from under that Bun input.",
            Self::Nested => "Move the nested repository outside the project.",
            Self::Link => "Fix the link so it resolves to a project file or folder outside .git.",
            Self::Name => "Use UTF-8 names for project files and links.",
            Self::Special => "Move special files outside the project.",
            Self::Changed => "Finish editing the file before retrying.",
            Self::Read => {
                "Fix the input error and make the project files readable before retrying."
            }
            Self::ProjectFile => "Use a regular project file with no links in its path.",
            Self::Path => {
                "Name a path inside the project and outside .git, with / and with .. only at the start."
            }
            Self::Json => "Fix the JSON in the settings file.",
            Self::Relative => "Name the settings file by a relative path.",
            Self::Extends => "Set extends to a single relative path.",
            Self::Circle => "Remove the extends value that makes the circle.",
            Self::GitFolder => "Name a settings file outside .git.",
            Self::Chain => "Reduce the settings chain to at most 64 files.",
            Self::Graph => "Fix the workspace package names and dependencies.",
            Self::Text => "Save the settings file as UTF-8 text.",
            Self::Bunfig => "Fix the TOML in the Bun settings file.",
            Self::Preload => "Use a plain ./ or ../ path to a project file for the preload.",
            Self::Source => "Add a test file to the package of the changed source file.",
            Self::Tool => "Make the pinned Bun executable readable.",
        }
    }

    pub(crate) fn refuse(self, why: impl Into<String>) -> Unnamed {
        Unnamed(crate::plain::one_line(&why.into()), self, Part::Digest)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub key: String,
    pub files: usize,
    packages: BTreeSet<String>,
    changed: Option<String>,
    fault: Option<Unnamed>,
    beside_disk: String,
}

impl Named {
    /// Whether the files on the disk are the only part that can differ.
    pub(crate) fn differs_on_disk_only(&self, other: &Self) -> bool {
        self.beside_disk == other.beside_disk
            && self.packages == other.packages
            && self.fault == other.fault
    }

    pub(crate) fn fault(&self) -> Option<&Unnamed> {
        self.fault.as_ref()
    }

    /// Why this run of the job is no hit: the first file, else the first other input that is not the one of the job's last run.
    pub(crate) fn change(
        &self,
        hit: bool,
        store: &Store,
        root: &Path,
        job: &str,
    ) -> Option<String> {
        let place = store.inputs(root, job);
        let last = fs::read_to_string(&place).ok();
        if last.as_ref() != Some(&self.beside_disk) {
            let _ = Store::save_stats(&place, self.beside_disk.as_bytes());
        }
        if hit {
            return None;
        }
        let why = match (&self.changed, last) {
            (Some(path), _) => format!("S2: {path}"),
            (None, None) => format!("no earlier run of {job}"),
            (None, Some(last)) => {
                let mut before = last.lines();
                let other = self
                    .beside_disk
                    .lines()
                    .map(|now| (now.trim(), before.next().map_or("nothing", str::trim)))
                    .find(|(now, was)| now != was);
                match other {
                    Some((now, was)) => format!("now {now}, before {was}"),
                    None => "a file of the repository, or the last run did not pass".to_owned(),
                }
            }
        };
        Some(format!("result store: miss ({why})"))
    }
}

pub struct Start<'a> {
    pub folder: &'a str,
    pub paths: &'a [String],
    pub expected: &'a BTreeSet<String>,
}

pub struct Inputs<'a> {
    pub root: &'a Path,
    pub base: &'a str,
    pub bun: &'a str,
    pub flags: &'a [&'a str],
    pub packages: &'a BTreeSet<String>,
    pub starts: Vec<Start<'a>>,
    pub left_out: &'a [PathBuf],
    /// The other programs of this machine that a test can start. A run in CI names none.
    pub programs: Vec<String>,
}

#[derive(Default)]
struct Text {
    body: String,
    files: usize,
    changed: Option<String>,
    beside_disk: String,
}

impl Text {
    fn disk(&mut self, disk: &Disk) {
        self.beside_disk.clone_from(&self.body);
        self.line(&["repository", &disk.digest]);
        self.files += disk.files;
        self.changed.clone_from(&disk.changed);
    }

    fn finish(self, packages: BTreeSet<String>) -> Named {
        Named {
            key: sha256_hex(self.body.as_bytes()),
            files: self.files,
            packages,
            changed: self.changed,
            fault: None,
            beside_disk: self.beside_disk,
        }
    }

    fn line(&mut self, words: &[&str]) {
        for word in words {
            self.body.push_str(&format!("{word:?} "));
        }
        self.body.push('\n');
    }
}

fn unnamed(why: impl Into<String>) -> Unnamed {
    Repair::Read.refuse(why)
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

fn text_of(path: &Path) -> Result<&str, Unnamed> {
    git::path_text(path).map_err(|error| Repair::Name.refuse(error.0))
}

pub struct Snapshot {
    text: Text,
    packages: BTreeSet<String>,
    disk: Disk,
    fault: Option<Unnamed>,
}

impl Snapshot {
    pub fn fault(&self) -> Option<&Unnamed> {
        self.fault.as_ref()
    }

    pub fn finish(self, tree: &str) -> Named {
        self.finish_with_disk(tree).0
    }

    pub(crate) fn finish_with_disk(mut self, tree: &str) -> (Named, Disk) {
        self.text.line(&["tree", tree]);
        let named = Named {
            fault: self.fault,
            ..self.text.finish(self.packages)
        };
        (named, self.disk)
    }
}

impl Disk {
    pub(crate) fn digest(&self) -> &str {
        &self.digest
    }
}

pub fn snapshot(inputs: &Inputs<'_>, store: Option<&Store>) -> Result<Snapshot, Unnamed> {
    let mut text = Text::default();
    header(inputs, &mut text);
    let closure = dependencies(inputs.root, inputs.packages).map_err(Unnamed::in_settings)?;
    let disk = Disk::read(inputs.root, true, store, inputs.left_out)?;
    text.disk(&disk);
    settings(
        inputs.root,
        inputs.starts.iter().map(|start| start.folder),
        &closure,
    )
    .map_err(Unnamed::in_settings)?;
    let packages = Packages {
        picked: &BTreeSet::new(),
        closure: &closure,
    };
    if let Some(cause) = disk.type_fault(&packages) {
        return Err(cause.clone());
    }
    let fault = disk.fault().cloned();
    Ok(Snapshot {
        text,
        packages: closure,
        disk,
        fault,
    })
}

pub fn coverage(
    loaded: &work::Loaded,
    test: &Named,
    reports: &[(String, PathBuf)],
) -> Result<String, Unnamed> {
    coverage_key(loaded, test, reports).map_err(Unnamed::in_settings)
}

fn coverage_key(
    loaded: &work::Loaded,
    test: &Named,
    reports: &[(String, PathBuf)],
) -> Result<String, Unnamed> {
    let mut text = Text::default();
    text.line(&[FORMAT, "job", jobs::COVERED, "rules", "2"]);
    text.line(&["test", &test.key]);
    text.line(&["base-to-tree", &loaded.base, &loaded.diff_identity]);
    text.line(&crate::covered::PROBE);
    for (folder, report) in reports {
        let digest = match fs::read(report) {
            Ok(bytes) => sha256_hex(&bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => "absent".to_owned(),
            Err(error) => return Err(unnamed(error.to_string())),
        };
        text.line(&["lcov", folder, &digest]);
    }
    coverage_sources(loaded, &test.packages, &mut text)?;
    Ok(sha256_hex(text.body.as_bytes()))
}

fn coverage_sources(
    loaded: &work::Loaded,
    owners: &BTreeSet<String>,
    text: &mut Text,
) -> Result<(), Unnamed> {
    let packages = loaded.pick.packages();
    for package in &packages {
        text.line(&["picked", package]);
    }
    let mut dirs = BTreeSet::new();
    for change in &loaded.changes {
        let path = &change.path;
        let is_foreign = crate::foreign::is_foreign(&loaded.root, path);
        let is_foreign = is_foreign || crate::languages::is_of_deno(&loaded.root, path);
        if change.deleted || is_foreign || !crate::covered::counted(&packages, path) {
            continue;
        }
        if !git::is_project_file(&loaded.root, path) {
            return Err(not_regular(path));
        }
        if graph::owner(owners.iter(), path).is_none() {
            return Err(Repair::Source.refuse(format!("{path} is outside the named source files")));
        }
        let (digest, mode) = digest_of(&loaded.root.join(path))?;
        text.line(&["source", path, &format!("{mode:o}"), &digest]);
        for parent in Path::new(path).ancestors().skip(1) {
            dirs.insert(text_of(parent)?.to_owned());
        }
    }
    let mut settings = config_paths(&loaded.root, &dirs);
    settings.extend(env_files(&loaded.root, "")?);
    regular_files(&loaded.root, &settings)
}

pub(crate) struct Check<'a> {
    pub root: &'a Path,
    pub tree: &'a str,
    pub base: &'a str,
    pub bun: &'a str,
    pub disk: &'a Disk,
    pub judged: &'a Judged,
    pub files: &'a [String],
}

pub(crate) fn check(
    inputs: &Check<'_>,
    job: &str,
    flags: &[&str],
    rules: &str,
) -> Result<Named, Unnamed> {
    let mut text = Text::default();
    text.line(&[FORMAT, "job", job, "rules", "1", rules]);
    tool_header(&mut text, inputs.bun, flags, &[]);
    text.line(&["base", inputs.base]);
    text.line(&["tree", inputs.tree]);
    text.disk(inputs.disk);
    check_settings(inputs, &mut text).map_err(Unnamed::in_settings)?;
    Ok(text.finish(BTreeSet::new()))
}

fn check_settings(inputs: &Check<'_>, text: &mut Text) -> Result<(), Unnamed> {
    let root = inputs.root;
    let mut dirs = BTreeSet::from([String::new()]);
    for path in inputs.files {
        text.line(&["path", path]);
        for dir in Path::new(path).ancestors().skip(1) {
            dirs.insert(text_of(dir)?.to_owned());
        }
    }
    inputs.judged.0.clone()?;
    let mut wanted = config_paths(root, &dirs);
    wanted.extend(env_files(root, "")?);
    wanted.extend(inputs.files.iter().cloned());
    regular_files(root, &wanted)
}

fn kept_value(name: &str) -> String {
    match std::env::var_os(name) {
        None => "unset".to_owned(),
        Some(_) if name == "TMPDIR" => git::shown(&git::temp_dir()),
        Some(value) => value.as_encoded_bytes().escape_ascii().to_string(),
    }
}

fn tool_header(text: &mut Text, bun: &str, flags: &[&str], extra: &[(&str, &str)]) {
    text.line(&["program", env!("CARGO_PKG_VERSION"), env!("PROGRAM_BUILD")]);
    text.line(&["platform", std::env::consts::OS, std::env::consts::ARCH]);
    text.line(&["tool", "bun", bun]);
    for flag in flags {
        text.line(&["flag", flag]);
    }
    for name in KEPT_ENV {
        text.line(&["kept", name, &kept_value(name)]);
    }
    for (name, value) in TOOL_ENV.iter().chain(extra) {
        text.line(&["fixed", name, value]);
    }
}

fn header(inputs: &Inputs<'_>, text: &mut Text) {
    text.line(&[FORMAT, "job", jobs::TEST]);
    tool_header(text, inputs.bun, inputs.flags, &TEST_ENV);
    for program in &inputs.programs {
        text.line(&["machine", program]);
    }
    text.line(&["base", inputs.base]);
    for (number, start) in inputs.starts.iter().enumerate() {
        text.line(&["start", &number.to_string(), start.folder]);
        for path in start.paths {
            text.line(&["path", path]);
        }
        for test in start.expected {
            text.line(&["test", test]);
        }
    }
}

fn above_root(root: &Path) -> Result<(), Unnamed> {
    let mut main = None;
    for dir in root.ancestors().skip(1) {
        for name in ABOVE_ROOT {
            let found = dir.join(name);
            if !matches!(fs::symlink_metadata(&found),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
                && !is_empty_folder(&found)
            {
                let main = main.get_or_insert_with(|| main_checkout(root));
                let own = root.join(name);
                if main.as_deref() == Some(dir) && fs::symlink_metadata(&own).is_ok() {
                    let lacked = match name {
                        MODULES => lacked(root, dir)?,
                        _ => None,
                    };
                    let Some(package) = lacked else { continue };
                    return Err(Repair::Install.refuse(format!(
                        "{package} is named in this worktree and not installed in it, so Bun would take the one of {}. When no package.json of this worktree lists it, add it there first",
                        git::shown(dir)
                    )));
                }
                return Err(Repair::Ancestor.refuse(format!(
                    "{} lies above the project root and Bun reads it",
                    git::shown(&found)
                )));
            }
        }
    }
    Ok(())
}

fn is_empty_folder(path: &Path) -> bool {
    let is_folder = fs::symlink_metadata(path).is_ok_and(|found| found.is_dir());
    is_folder && fs::read_dir(path).is_ok_and(|mut held| held.next().is_none())
}

/// The checkout that a worktree of the same repository belongs to.
fn main_checkout(root: &Path) -> Option<PathBuf> {
    let common = git::common_dir(root).ok()?.canonicalize().ok()?;
    let is_git = common.file_name().is_some_and(|name| name == ".git");
    is_git.then(|| common.parent().map(Path::to_owned))?
}

const MODULES: &str = "node_modules";

/// The packages of a `node_modules` folder, each with its name.
fn modules(folder: &Path) -> BTreeMap<String, PathBuf> {
    let entries = |folder: &Path| {
        let held = fs::read_dir(folder).into_iter().flatten().flatten();
        held.filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
            .filter(|(name, _)| !name.starts_with('.'))
            .collect::<Vec<_>>()
    };
    let mut found = BTreeMap::new();
    for (name, path) in entries(folder) {
        if name.starts_with('@') {
            let inner = entries(&path).into_iter();
            found.extend(inner.map(|(one, path)| (format!("{name}/{one}"), path)));
        } else {
            found.insert(name, path);
        }
    }
    found
}

/// A package that only the main checkout holds, when a source or an installed package of the worktree names it.
fn lacked(root: &Path, main: &Path) -> Result<Option<String>, Unnamed> {
    let own = modules(&root.join(MODULES));
    let mut extra: BTreeSet<String> = modules(&main.join(MODULES)).into_keys().collect();
    extra.retain(|name| !own.contains_key(name));
    if extra.is_empty() {
        return Ok(None);
    }
    let kept = fs::read_dir(root.join(MODULES).join(".bun"));
    let kept = kept.into_iter().flatten().flatten();
    let kept: Vec<(String, PathBuf)> = kept
        .flat_map(|entry| modules(&entry.path().join(MODULES)))
        .collect();
    let is_kept = |name: &str| kept.iter().any(|(one, _)| one == name);
    let manifest = |folder: PathBuf| -> Option<serde_json::Value> {
        serde_json::from_slice(&fs::read(folder.join("package.json")).ok()?).ok()
    };
    let folders = kept.iter().map(|(_, folder)| folder.clone());
    for manifest in own.into_values().chain(folders).filter_map(manifest) {
        let is_optional = |name: &str| {
            let about = manifest
                .get("peerDependenciesMeta")
                .and_then(|all| all.get(name));
            about.and_then(|one| one.get("optional")) == Some(&serde_json::Value::Bool(true))
        };
        let stated = ["dependencies", "optionalDependencies", "peerDependencies"]
            .into_iter()
            .filter_map(|section| manifest.get(section)?.as_object());
        if let Some(name) = stated
            .flat_map(|section| section.keys())
            .find(|name| extra.contains(*name) && !is_kept(name) && !is_optional(name))
        {
            return Ok(Some(name.clone()));
        }
    }
    let files = git::tree_files(root, ".").map_err(|error| unnamed(error.to_string()))?;
    for file in files {
        let is_script = crate::tsc::is_source(&file);
        if !is_script && !file.ends_with(".json") {
            continue;
        }
        // A tool takes a plug-in by its bare name from its settings.
        let name = file.rsplit('/').next().unwrap_or(&file);
        let is_settings = [".config.", "config.", "rc."]
            .iter()
            .any(|part| name.contains(part))
            || name == "package.json"
            || crate::tsc::is_settings(&file);
        if !is_script && !is_settings {
            continue;
        }
        let Some(bytes) = git::read_project_file(root, &file) else {
            continue;
        };
        let text = String::from_utf8(bytes).unwrap_or_default();
        let is_named = |name: &&String| {
            text.match_indices(name.as_str()).any(|(at, _)| {
                let before = text.get(..at).and_then(|text| text.chars().next_back());
                let after = text
                    .get(at + name.len()..)
                    .and_then(|text| text.chars().next());
                let is_quoted = matches!(before, Some('"' | '\'' | '`'))
                    && matches!(after, Some('"' | '\'' | '`' | '/'));
                let ahead = text.get(..at.saturating_sub(1)).unwrap_or_default();
                is_quoted
                    && (after == Some('/') || !graph::is_built_in(name))
                    && (is_settings || is_import(ahead))
            })
        };
        if let Some(name) = extra.iter().find(is_named) {
            return Ok(Some(name.clone()));
        }
    }
    Ok(None)
}

/// Whether the quoted text after `ahead` is the name of a module: after `from` or `import`, or in a call such as `import(`, `require(`, `mock.module(` or `import.meta.resolve(`.
fn is_import(ahead: &str) -> bool {
    let ahead = ahead.trim_end();
    let is_word = |text: &str, word: &str| {
        text.strip_suffix(word).is_some_and(|rest| {
            !rest.ends_with(|last: char| last.is_alphanumeric() || matches!(last, '_' | '$'))
        })
    };
    if is_word(ahead, "from")
        || is_word(ahead, "import")
        || ahead.ends_with("*/")
        || ahead.ends_with(" types=")
    {
        return true;
    }
    ahead.strip_suffix('(').is_some_and(|call| {
        [
            "import",
            "require",
            "resolve",
            "resolveSync",
            "module",
            "mock",
            "importActual",
        ]
        .iter()
        .any(|word| is_word(call.trim_end(), word))
    })
}

fn digest_of(path: &Path) -> Result<(String, u32), Unnamed> {
    let bytes = fs::read(path)
        .map_err(|error| unnamed(format!("{} cannot be read: {error}", git::shown(path))))?;
    let mode = fs::metadata(path)
        .map_err(|error| unnamed(format!("{} cannot be read: {error}", git::shown(path))))?
        .permissions()
        .mode()
        & MODE_BITS;
    Ok((sha256_hex(&bytes), mode))
}

fn dependencies(root: &Path, packages: &BTreeSet<String>) -> Result<BTreeSet<String>, Unnamed> {
    graph::with_dependencies(root, packages).map_err(|cause| graph_fault(cause.as_ref()))
}

fn graph_fault(cause: Option<&graph::Cause>) -> Unnamed {
    let (why, repair) = match cause {
        Some(graph::Cause::UnreadableManifest { path, .. }) => (
            format!(": {path} cannot be read as strict JSON, or a field in it has the wrong form"),
            Repair::Json,
        ),
        Some(graph::Cause::UnknownWorkspaceDependency {
            package,
            dependency,
            ..
        }) => (
            format!(
                ": the dependency {dependency} of {} is a path or a workspace value that names no workspace package",
                graph::shown(package)
            ),
            Repair::Graph,
        ),
        Some(graph::Cause::DuplicateName { name, .. }) => (
            format!(": two packages have the name {name}"),
            Repair::Graph,
        ),
        _ => (String::new(), Repair::Graph),
    };
    repair.refuse(format!(
        "the package graph cannot name the packages that the tests depend on{why}"
    ))
}

pub(crate) struct Judged(Result<(), Unnamed>);

impl Judged {
    pub(crate) fn fault(&self) -> Option<&Unnamed> {
        self.0.as_ref().err()
    }
}

pub(crate) fn judge(root: &Path, pick: &graph::Pick, disk: &Disk) -> Judged {
    Judged(settings_fault(root, pick, disk))
}

fn settings_fault(root: &Path, pick: &graph::Pick, disk: &Disk) -> Result<(), Unnamed> {
    let is_head = |cause: &&graph::Cause| {
        matches!(
            cause,
            graph::Cause::UnreadableManifest { side, .. }
            | graph::Cause::UnknownWorkspaceDependency { side, .. }
            | graph::Cause::DuplicateName { side, .. } if *side == graph::Side::Head
        )
    };
    if let Some(cause) = pick.causes().iter().find(is_head) {
        return Err(graph_fault(Some(cause)).in_settings());
    }
    if disk.fault().is_none() {
        return Ok(());
    }
    let picked = pick.packages().into_iter().map(str::to_owned).collect();
    let closure = dependencies(root, &picked).map_err(Unnamed::in_settings)?;
    let packages = Packages {
        picked: &picked,
        closure: &closure,
    };
    disk.type_fault(&packages)
        .map_or(Ok(()), |cause| Err(cause.clone()))
}

pub(crate) fn test_settings<'a>(
    loaded: &work::Loaded,
    packages: &BTreeSet<String>,
    starts: impl Iterator<Item = &'a str>,
) -> Result<(), Unnamed> {
    dependencies(&loaded.root, packages)
        .and_then(|closure| {
            let mut text = Text::default();
            settings(&loaded.root, starts, &closure)?;
            coverage_sources(loaded, &closure, &mut text)
        })
        .map_err(Unnamed::in_settings)
}

fn folders_of(closure: &BTreeSet<String>) -> BTreeSet<String> {
    let mut dirs: BTreeSet<String> = BTreeSet::from([String::new()]);
    for dir in closure {
        let mut walked = String::new();
        for part in dir.split('/') {
            walked = join(&walked, part);
            dirs.insert(walked.clone());
        }
    }
    dirs
}

fn settings<'a>(
    root: &Path,
    starts: impl Iterator<Item = &'a str>,
    closure: &BTreeSet<String>,
) -> Result<(), Unnamed> {
    let mut wanted = config_paths(root, &folders_of(closure));
    for folder in starts {
        wanted.extend(env_files(root, folder)?);
        wanted.extend(preloads(root, folder)?);
    }
    regular_files(root, &wanted)
}

fn config_paths(root: &Path, dirs: &BTreeSet<String>) -> BTreeSet<String> {
    dirs.iter()
        .flat_map(|dir| [BUNFIG, "package.json"].map(|name| join(dir, name)))
        .filter(|file| fs::symlink_metadata(root.join(file)).is_ok())
        .collect()
}

fn ends_in_a_file(root: &Path, relative: &str) -> bool {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    git::is_project_file(root, relative)
        || (SETTINGS.contains(&name) || name.starts_with(".env"))
            && git::repository(root).is_ok_and(|top| input(&top, &root.join(relative)).is_some())
}

pub(crate) fn input(top: &Path, file: &Path) -> Option<String> {
    let real = file.canonicalize().ok()?;
    let relative = real.strip_prefix(top).ok()?;
    (crate::plain::is_inside(relative) && real.is_file())
        .then(|| relative.to_str().map(str::to_owned))
        .flatten()
}

fn read_setting(root: &Path, relative: &str) -> Option<Vec<u8>> {
    ends_in_a_file(root, relative)
        .then(|| fs::read(root.join(relative)).ok())
        .flatten()
}

fn not_regular(path: &str) -> Unnamed {
    Repair::ProjectFile.refuse(format!(
        "{path} is a link, or lies behind a link, or is not a regular file"
    ))
}

fn regular_files(root: &Path, wanted: &BTreeSet<String>) -> Result<(), Unnamed> {
    match wanted.iter().find(|file| !ends_in_a_file(root, file)) {
        Some(file) => Err(not_regular(file)),
        None => Ok(()),
    }
}

fn env_files(root: &Path, folder: &str) -> Result<Vec<String>, Unnamed> {
    let listing = fs::read_dir(root.join(folder))
        .map_err(|error| unnamed(format!("the folder {folder} cannot be read: {error}")))?;
    let mut found = Vec::new();
    for entry in listing {
        let entry =
            entry.map_err(|error| unnamed(format!("the folder cannot be read: {error}")))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Repair::Name.refuse(format!("a file name in {folder} is not UTF-8")))?;
        if name.starts_with(".env") {
            found.push(join(folder, &name));
        }
    }
    Ok(found)
}

pub(crate) fn preloads(root: &Path, folder: &str) -> Result<Vec<String>, Unnamed> {
    let file = join(folder, BUNFIG);
    let Some(bytes) = read_setting(root, &file) else {
        return Ok(Vec::new());
    };
    let text = String::from_utf8(bytes)
        .map_err(|_| Repair::Text.refuse(format!("{file} is not UTF-8 text")))?;
    let found = bunfig::preloads(&text)
        .map_err(|why| Repair::Bunfig.refuse(format!("{file} cannot be read: {why}")))?;
    found
        .into_iter()
        .map(|item| {
            item.path
                .as_deref()
                .and_then(|value| work::preload_target(root, folder, value))
                .ok_or_else(|| {
                    Repair::Preload.refuse(format!(
                        "the preload {} in {file} is not a plain path to a project file",
                        item.value
                    ))
                })
        })
        .collect()
}

pub(crate) fn installed(root: &Path, top: &Path) -> bool {
    root.ancestors()
        .take_while(|dir| dir.starts_with(top))
        .any(|dir| dir.join("node_modules").is_dir())
        || installs_nothing(root)
}

/// Whether the root package has no dependency and no workspace, so that no install makes a folder.
pub(crate) fn installs_nothing(root: &Path) -> bool {
    let manifest = git::read_project_file(root, "package.json");
    let manifest = manifest.and_then(|text| serde_json::from_slice::<Value>(&text).ok());
    manifest.is_some_and(|manifest| {
        let mut parts = DEPENDENCY_SECTIONS.iter().chain(&["workspaces"]);
        manifest.is_object()
            && parts.all(|part| {
                manifest
                    .get(part)
                    .is_none_or(|part| part.as_object().is_some_and(serde_json::Map::is_empty))
            })
    })
}
