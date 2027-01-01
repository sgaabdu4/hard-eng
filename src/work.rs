use crate::bunfig;
use crate::documents;
use crate::foreign;
use crate::git::{self, Change, Passed};
use crate::graph::{self, Cause, Pick};
use crate::languages;
use crate::record::{Evidence, Kind, Outcome as Verdict, Record, Subject, Writer};
use crate::report::{self, Format, JsonType, Outcome};
use crate::store::Store;
use crate::tools::sha256_hex;
use crate::tsc;
use crate::unjudged::{self, Untyped};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::JoinHandle;

pub const INSTALL_STEPS: &str = "run hard-eng tools install, then bun install --frozen-lockfile";
const BUNFIG: &str = "bunfig.toml";
pub(crate) const MANIFEST: &str = "package.json";
pub const KEPT_ENV: [&str; 3] = ["PATH", "HOME", "TMPDIR"];
pub const TOOL_ENV: [(&str, &str); 3] = [
    ("DO_NOT_TRACK", "1"),
    ("BUN_ENABLE_CRASH_REPORTING", "0"),
    ("NO_COLOR", "1"),
];
pub const TEST_ENV: [(&str, &str); 1] = [("CI", "true")];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckError(pub String);

impl fmt::Display for CheckError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}", self.0)
    }
}

impl std::error::Error for CheckError {}

impl From<git::GitError> for CheckError {
    fn from(error: git::GitError) -> Self {
        CheckError(error.0)
    }
}

/// A time limit of a job is told as it is, not as a fault of a file or of Bun.
fn time_limit(error: &std::io::Error) -> Option<CheckError> {
    error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<crate::limits::Reached>())
        .map(|reached| CheckError(reached.to_string()))
}

pub fn io(error: std::io::Error) -> CheckError {
    if let Some(reached) = time_limit(&error) {
        return reached;
    }
    CheckError(format!("a file operation failed: {error}"))
}

pub(crate) fn bun_error(error: std::io::Error) -> CheckError {
    if let Some(reached) = time_limit(&error) {
        return reached;
    }
    if error.kind() == std::io::ErrorKind::Interrupted {
        return CheckError("Bun was interrupted".into());
    }
    if error.kind() == std::io::ErrorKind::ArgumentListTooLong {
        return CheckError(
            "the list of files is too long for one start of Bun, so this job judged nothing. A change with fewer files can be judged.".into(),
        );
    }
    CheckError(format!(
        "bun cannot start: {error}. Next step: {INSTALL_STEPS}."
    ))
}

pub fn absolute(path: &Path) -> Result<PathBuf, CheckError> {
    std::path::absolute(path).map_err(io)
}

type Resolve<T> = Box<dyn Fn() -> Result<T, String> + Send + Sync>;

pub struct Tool {
    resolve: Resolve<PathBuf>,
    pinned: Option<Resolve<String>>,
    cached: Mutex<Option<PathBuf>>,
}

impl Tool {
    pub fn lazy(resolve: impl Fn() -> Result<PathBuf, String> + Send + Sync + 'static) -> Tool {
        Tool {
            resolve: Box::new(resolve),
            pinned: None,
            cached: Mutex::new(None),
        }
    }

    pub fn pinned(
        resolve: impl Fn() -> Result<PathBuf, String> + Send + Sync + 'static,
        hash: impl Fn() -> Result<String, String> + Send + Sync + 'static,
    ) -> Tool {
        Tool {
            pinned: Some(Box::new(hash)),
            ..Tool::lazy(resolve)
        }
    }

    fn cached(&self) -> MutexGuard<'_, Option<PathBuf>> {
        self.cached.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn content_hash(&self) -> Result<String, CheckError> {
        if let Some(hash) = &self.pinned {
            return hash().map_err(CheckError);
        }
        let path = self.path()?;
        fs::read(&path).map(|bytes| sha256_hex(&bytes)).map_err(io)
    }

    pub fn path(&self) -> Result<PathBuf, CheckError> {
        let mut cached = self.cached();
        if let Some(path) = cached.as_ref() {
            return Ok(path.clone());
        }
        let path = (self.resolve)().map_err(CheckError)?;
        *cached = Some(path.clone());
        Ok(path)
    }

    pub fn fresh_path(&self) -> Result<PathBuf, CheckError> {
        *self.cached() = None;
        self.path()
    }
}

impl From<PathBuf> for Tool {
    fn from(path: PathBuf) -> Tool {
        Tool::lazy(move || Ok(path.clone()))
    }
}

pub struct Options<T> {
    pub root: PathBuf,
    pub base: String,
    pub records: PathBuf,
    pub tools: T,
}

/// The folder of the records that `check` and `verify` write for the project at `root` when the
/// person names none. A project below the top has its own: a tree is that of the whole repository,
/// so the records of two projects in it would have the same names.
pub(crate) fn own_records(data: &Path, root: &Path) -> PathBuf {
    let records = data.join("records");
    let below = || {
        let top = git::repository(root).ok()?.canonicalize().ok()?;
        let root = root.canonicalize().ok()?;
        root.strip_prefix(top).ok().map(Path::to_owned)
    };
    match below() {
        Some(below) if below.as_os_str().is_empty() => records,
        Some(below) => {
            let name = sha256_hex(below.as_os_str().as_encoded_bytes());
            records.join(format!("in-{name}"))
        }
        // The run says what is wrong with the folder. Its records count for no project.
        None => records.join("in-no-repository"),
    }
}

/// Whether another folder of the repository than the one of `own` has records of this tree.
pub(crate) fn has_records_elsewhere(data: &Path, own: &Path, tree: &str) -> bool {
    let records = data.join("records");
    let below = fs::read_dir(&records).into_iter().flatten().flatten();
    let below = below.filter(|entry| entry.file_name().as_encoded_bytes().starts_with(b"in-"));
    let mut folders = below.map(|entry| entry.path()).chain([records]);
    folders.any(|folder| folder != own && folder.join(tree).is_dir())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub passed: bool,
    pub lines: Vec<String>,
}

pub struct Loaded {
    pub diff_identity: String,
    /// What the commits of the branch wrote and changed again.
    pub(crate) passed: Vec<Passed>,
    pub root: PathBuf,
    /// The commit that a record names.
    pub asked_base: String,
    /// The commit that the files are compared with.
    pub base: String,
    pub changes: Vec<Change>,
    pub pick: Pick,
    pub(crate) own_names: graph::OwnNames,
    /// The `.json` files that the pick read.
    pub(crate) texts: graph::Texts,
    pub head_packages: BTreeSet<String>,
    /// The folders of `packages` in hard-eng.json.
    pub(crate) separate: BTreeSet<String>,
    pub listed: BTreeSet<String>,
    pub base_packages: BTreeSet<String>,
    pub(crate) base_files: Vec<String>,
    pub bunfigs: Vec<String>,
    test_settings: BTreeMap<String, String>,
    /// False for a project in other languages: no package is picked, and no type job and no test runs.
    pub(crate) has_package: bool,
    pub(crate) untyped: Vec<Untyped>,
    /// The changed tool settings that owe no test.
    pub tool_configs: BTreeSet<String>,
    names_playwright: OnceLock<bool>,
    /// The text at the base commit of each changed source and `.json` file.
    base_texts: OnceLock<BTreeMap<String, String>>,
    untested: OnceLock<crate::covered::Untested>,
    /// What the change asks of the Swift code, worked out once.
    pub(crate) apple: OnceLock<Option<crate::apple::Asked>>,
    pub(crate) dart: crate::dart_jobs::Scope,
    /// The packages that name React.
    pub(crate) react: BTreeSet<String>,
    /// The code whose database calls are counted while the tests run.
    pub(crate) counting: OnceLock<Result<crate::db_calls::Counting, String>>,
}

impl Loaded {
    pub(crate) fn project(&self) -> crate::docs::Project<'_> {
        crate::docs::Project {
            root: &self.root,
            changes: &self.changes,
            listed: &self.listed,
            base_files: &self.base_files,
        }
    }

    /// A branch can send text that no file holds any more.
    pub(crate) fn is_unchanged(&self) -> bool {
        self.changes.is_empty() && self.passed.is_empty()
    }

    /// The files that are as in the base on the disk, while HEAD or the staged state holds another text, which a push or the next commit sends.
    pub(crate) fn unheld(&self) -> Option<String> {
        let is_changed = |path: &str| self.changes.iter().any(|change| change.path == path);
        let is_other = |one: &&git::Passed| {
            let here = git::read_project_file(&self.root, &one.path);
            one.commit == git::STAGED
                || git::file_at(&self.root, "HEAD", &one.path).is_ok_and(|text| text != here)
        };
        let files: BTreeSet<&str> = self
            .passed
            .iter()
            .filter(|one| !is_changed(&one.path))
            .filter(is_other)
            .map(|one| one.path.as_str())
            .collect();
        let shown = unjudged::places("", &files.into_iter().collect::<Vec<_>>())?;
        Some(format!(
            "{}{}: HEAD or what is staged holds another text than the file on the disk, {}. Next step: commit the file, or bring its text back",
            unjudged::START,
            unjudged::NO_JOB,
            shown.replacen("  ", " ", 1)
        ))
    }

    /// The files that a changed script imports and that Git ignores. The jobs here find them on the disk, and a clone does not have them.
    fn uncommittable(&self) -> Option<String> {
        let mut open: Vec<(&str, String)> = Vec::new();
        for change in &self.changes {
            let path = change.path.as_str();
            if change.deleted || !crate::tsc::is_source(path) || has_modules_folder(path) {
                continue;
            }
            let text = self.text(path).unwrap_or_default();
            for (_, spec) in graph::quoted(&text) {
                let is_relative = spec.starts_with("./") || spec.starts_with("../");
                let is_open = |found: BTreeSet<String>| found.is_empty();
                if is_relative && graph::relative(&self.listed, path, spec).is_some_and(is_open) {
                    open.push((path, spec.to_owned()));
                }
            }
        }
        if open.is_empty() {
            return None;
        }
        let ignored = git::ignored_files(&self.root).ok()?.into_iter().collect();
        let found: BTreeSet<String> = open
            .iter()
            .filter_map(|(path, spec)| graph::relative(&ignored, path, spec))
            .flatten()
            .collect();
        let shown = unjudged::places(
            "ignored",
            &found.iter().map(String::as_str).collect::<Vec<_>>(),
        )?;
        Some(format!(
            "{}{}: a changed file imports what Git ignores, {shown}. A clone does not have it, unless a step of the project makes it",
            unjudged::START,
            unjudged::NO_JOB
        ))
    }

    pub(crate) fn text(&self, file: &str) -> Option<String> {
        git::project_text(&self.root, file)
    }

    /// The text of a changed file at the base commit. One start of Git reads the sources of all changed files, because a release changes thousands.
    pub(crate) fn base_text(&self, file: &str) -> Option<String> {
        let is_kept = |file: &str| crate::tsc::is_source(file) || file.ends_with(".json");
        let texts = self.base_texts.get_or_init(|| {
            let there: BTreeSet<&str> = self.base_files.iter().map(String::as_str).collect();
            let changed: BTreeSet<&str> = self
                .changes
                .iter()
                .map(|change| change.path.as_str())
                .filter(|path| is_kept(path) && there.contains(path))
                .collect();
            let names: Vec<&str> = changed.into_iter().collect();
            // Without the texts each file is read by itself, so one that cannot be read hides no other.
            let all = git::bytes_at(&self.root, &self.base, &names).unwrap_or_default();
            let texts = names.into_iter().zip(all);
            texts
                .filter_map(|(name, bytes)| Some((name.to_owned(), String::from_utf8(bytes).ok()?)))
                .collect()
        });
        if let Some(text) = texts.get(file) {
            return Some(text.clone());
        }
        if is_kept(file) && !self.base_files.iter().any(|path| path == file) {
            return None;
        }
        let bytes = git::file_at(&self.root, &self.base, file).ok()??;
        String::from_utf8(bytes).ok()
    }

    /// The files of `tests` that Playwright runs. A project whose manifests do not name it has none.
    pub(crate) fn played<'a>(&self, tests: impl Iterator<Item = &'a String>) -> BTreeSet<String> {
        if !self.names_playwright() {
            return BTreeSet::new();
        }
        graph::played(&self.listed, tests, |file| self.text(file))
    }

    pub(crate) fn names_playwright(&self) -> bool {
        *self
            .names_playwright
            .get_or_init(|| graph::names_playwright(&self.listed, |file| self.text(file)))
    }

    pub(crate) fn names(&self, package: &str) -> bool {
        graph::names(&self.listed, |file| self.text(file), package)
    }

    pub(crate) fn untested(&self) -> &crate::covered::Untested {
        self.untested.get_or_init(|| crate::covered::untested(self))
    }

    /// One line for each cause that frees changed scripts from a test.
    pub(crate) fn freed(&self) -> impl Iterator<Item = String> {
        self.untested().iter().filter_map(|(why, files)| {
            if [crate::covered::HELPERS, crate::covered::PLAYED].contains(why) {
                return None;
            }
            let shown = unjudged::places("changed", files)?;
            Some(format!("{}tests: {why}, {shown}", unjudged::START))
        })
    }

    pub(crate) fn known_packages(&self) -> BTreeSet<String> {
        let both = self.head_packages.union(&self.base_packages);
        both.cloned().collect()
    }

    pub(crate) fn has_types(&self) -> bool {
        let picked = self.pick.packages();
        let is_judged = |package: &&str| self.untyped.iter().all(|one| one.package != **package);
        self.has_package
            && !self.changes.is_empty()
            && (picked.is_empty() && !self.pick.removed().is_empty()
                || self.is_emptied()
                || picked.iter().any(is_judged))
    }

    /// Whether the tests of this package start in its folder, with its own settings and packages.
    pub(crate) fn starts_in(&self, package: &str) -> bool {
        self.separate.contains(package) || self.bunfigs.contains(&format!("{package}/{BUNFIG}"))
    }

    /// A test start in the root or in a package folder reads no other `bunfig.toml`.
    pub(crate) fn unread_bunfigs(&self) -> Option<String> {
        let mut unread = self.listed.iter().filter(|file| {
            let dir = file
                .strip_suffix(BUNFIG)
                .map(|dir| dir.strip_suffix('/').unwrap_or(dir));
            dir.is_some_and(|dir| !dir.is_empty() && !self.head_packages.contains(dir))
                && base_name(file) == BUNFIG
                && !has_modules_folder(file)
        });
        let first = unread.next()?;
        Some(format!(
            "{}{first}, {} more, because a bunfig.toml counts only at the project root and in a package folder",
            unjudged::UNREAD,
            unread.count()
        ))
    }

    pub(crate) fn unowned(&self) -> Option<String> {
        unjudged::unowned(&self.root, &self.changes, &self.known_packages())
    }

    pub(crate) fn unjudged(&self) -> Vec<String> {
        let mut lines = foreign::lines(&self.root, &self.changes, &self.base_files);
        lines.extend(unjudged::lines(
            &self.root,
            &self.changes,
            &self.known_packages(),
            &self.untyped,
            &self.dart,
            &languages::untested(self),
            &crate::apple::judged(self),
        ));
        lines.extend(self.unheld());
        lines.extend(crate::weaker::lines(self));
        lines.extend(self.uncommittable());
        lines.extend(self.freed());
        lines.extend(self.unread_bunfigs());
        lines.extend(self.dart_unjudged());
        lines
    }

    pub(crate) fn dart_unjudged(&self) -> Vec<String> {
        let mut lines = self.dart.unjudged(&self.changes);
        if self.dart.needs_sdk_for_check() || self.dart.has_tests() {
            lines.extend(crate::analyzer::other_dart(&self.root));
        }
        lines
    }

    /// The project is one package and its last source file is gone, also from the disk, where Git can ignore it.
    pub(crate) fn is_emptied(&self) -> bool {
        let moved = foreign::moved(&self.root, &self.changes, &self.base_files);
        let is_left = |file: &str| is_own_source(&self.root, file) || moved.contains(file);
        self.head_packages.contains(graph::ONE_PACKAGE)
            && !self.listed.iter().any(|file| is_left(file))
            && !self
                .base_files
                .iter()
                .any(|file| is_left(file) && fs::symlink_metadata(self.root.join(file)).is_ok())
    }
}

/// Each refusal of the project also names the listed folders that are not installed, so none waits for the next run.
pub fn load(root: &Path, base: &str) -> Result<Loaded, CheckError> {
    read(root, base).map_err(|CheckError(told)| {
        let separate = graph::separate(root);
        match not_installed(&bare_folders(root, &separate)) {
            Some(line) if !told.contains(&line) => CheckError(format!("{told}\n{line}")),
            _ => CheckError(told),
        }
    })
}

fn read(root: &Path, base: &str) -> Result<Loaded, CheckError> {
    let root = root.canonicalize().map_err(io)?;
    let project = crate::project::Project::optional(&root)
        .map_err(|error| CheckError(format!("{error}. Next step: correct hard-eng.json.")))?;
    let separate: BTreeSet<String> = project.into_iter().flat_map(|one| one.packages).collect();
    let git::Compared {
        asked: asked_base,
        from: base,
        has_commits,
    } = git::compared(&root, base)?;
    let (working, passed) = std::thread::scope(|scope| {
        let passed = scope.spawn(|| git::passed(&root, &base, has_commits));
        let working = git::Working::read(&root, &base);
        (working, git::joined(passed))
    });
    let (working, passed) = (working?, passed?);
    let (changes, diff_identity) = working.changes();
    let paths: Vec<String> = changes.iter().map(|change| change.path.clone()).collect();
    let head_packages = graph::packages_of(&root, &separate);
    let listed = working.listed.into_iter().collect();
    refuse_listed(&root, &separate)?;
    let bunfigs = counted_bunfigs(&root, &head_packages, &listed)?;
    refuse_nested_settings(&head_packages, &bunfigs)?;
    let test_settings = supported_settings(&root, &bunfigs)?;
    let forced = test_setup_causes(&root, &paths, &bunfigs)?;
    let Picked {
        pick,
        base_packages,
        base_files,
        own_names,
        texts,
    } = pick_packages(
        &root,
        &base,
        &paths,
        forced,
        (&head_packages, &listed, &separate),
    )?;
    let faults = folder_faults(&root, &separate, &listed, pick.causes());
    if !faults.is_empty() {
        return Err(CheckError(faults.join("\n")));
    }
    let has_package = holds_package(&root, &head_packages, &listed, &base_files, &changes)?;
    let dart = crate::dart_jobs::Scope::of(&crate::dart_jobs::Files {
        root: &root,
        listed: &listed,
        base: &base_files,
        changes: &changes,
        commit: &base,
    })?;
    let react = crate::react_doctor::packages(&root, listed.iter());
    let (pick, own_names, head_packages, base_packages, untyped, tool_configs) = if has_package {
        refuse_unsure(&pick)?;
        let moved = foreign::moved(&root, &changes, &base_files);
        refuse_orphans(&root, &head_packages, &base_packages, &moved)?;
        let untyped = unjudged::untyped(&unjudged::Project {
            root: &root,
            pick: &pick,
            packages: &head_packages,
            listed: &listed,
            base_files: &base_files,
            changes: &changes,
            base: &base,
        })?;
        let tool_configs = crate::covered::unnamed_configs(
            &root,
            &pick.packages(),
            &head_packages,
            paths.iter().map(String::as_str),
            &listed,
        );
        (
            pick,
            own_names,
            head_packages,
            base_packages,
            untyped,
            tool_configs,
        )
    } else {
        let pick = Pick::All {
            causes: vec![Cause::NoPackage],
            known: BTreeSet::new(),
            removed: BTreeSet::new(),
        };
        let none = BTreeSet::new;
        (pick, None, none(), none(), Vec::new(), none())
    };
    Ok(Loaded {
        tool_configs,
        diff_identity,
        passed,
        root,
        asked_base,
        base,
        changes,
        pick,
        own_names,
        texts,
        head_packages,
        separate,
        listed,
        base_packages,
        base_files,
        bunfigs,
        test_settings,
        has_package,
        untyped,
        names_playwright: OnceLock::new(),
        base_texts: OnceLock::new(),
        untested: OnceLock::new(),
        apple: OnceLock::new(),
        counting: OnceLock::new(),
        dart,
        react,
    })
}

fn read_settings(root: &Path, file: &str) -> Result<String, CheckError> {
    let bytes = fs::read(root.join(file)).map_err(io)?;
    String::from_utf8(bytes).map_err(|_| {
        CheckError(format!(
            "{file} is not UTF-8 text, so its settings cannot be read. Next step: save {file} as UTF-8."
        ))
    })
}

/// For each file that holds a key that the test start leaves out, the settings without it.
fn supported_settings(
    root: &Path,
    bunfigs: &[String],
) -> Result<BTreeMap<String, String>, CheckError> {
    let mut kept = BTreeMap::new();
    for file in bunfigs {
        let text = read_settings(root, file)?;
        let issue = bunfig::test_table_issue(&text).map_err(|why| {
            CheckError(format!(
                "{file} cannot be checked: {why}. The keys of its [test] table must be known. Next step: fix the file."
            ))
        })?;
        let key = bunfig::TEST_KEY;
        let known = bunfig::test_keys();
        match issue {
            None => {}
            Some(bunfig::TestIssue::Key(name)) => {
                return Err(CheckError(format!(
                    "{file} holds the key {name} in its [test] table. The program owns the test and coverage reports, so the [test] table of a counted bunfig.toml may hold only these keys: {known}. Next step: remove {name} from {file}."
                )));
            }
            Some(bunfig::TestIssue::IgnoredTimeout) => {
                return Err(CheckError(format!(
                    "{file} holds the key timeout in its [test] table. The pinned Bun ignores that key, and the [test] table of a counted bunfig.toml may hold only these keys: {known}. Next step: remove timeout from {file}."
                )));
            }
            Some(bunfig::TestIssue::PreloadValue(what)) => {
                return Err(CheckError(format!(
                    "{file} holds a {key} value in its [test] table that is {what}. The value must be one string or an array of strings. Next step: write {key} as one path string or an array of path strings in {file}."
                )));
            }
        }
        refuse_fixed_env_defines(file, &text)?;
        let settings = bunfig::for_tests(&text)
            .map_err(|why| CheckError(format!("{file} cannot be read: {why}")))?;
        kept.extend(settings.map(|settings| (file.clone(), settings)));
    }
    Ok(kept)
}

fn refuse_fixed_env_defines(file: &str, text: &str) -> Result<(), CheckError> {
    let names = bunfig::define_names(text).map_err(|why| {
        CheckError(format!(
            "{file} cannot be checked: {why}. Next step: fix the file."
        ))
    })?;
    for name in names {
        if name == "process.env" || name.starts_with("process.env.") {
            return Err(CheckError(format!(
                "{file} defines {name}. The program fixes the environment of the test run, so a define entry may not be named process.env or process.env.<NAME>. Next step: remove {name} from the define table of {file}."
            )));
        }
    }
    Ok(())
}

/// A folder of `packages` that cannot be judged is refused, so it is never passed over.
fn refuse_listed(root: &Path, separate: &BTreeSet<String>) -> Result<(), CheckError> {
    if separate.is_empty() {
        return Ok(());
    }
    let Some(manifest) = git::read_project_file(root, MANIFEST) else {
        return Err(CheckError(
            "hard-eng.json lists packages, but there is no package.json at the project root. Next step: add one, or remove packages from hard-eng.json.".into(),
        ));
    };
    let manifest = serde_json::from_slice::<serde_json::Value>(&manifest);
    if manifest.is_ok_and(|manifest| manifest.get("workspaces").is_some()) {
        return Err(CheckError(
            "package.json has workspaces and hard-eng.json has packages: use one of the two. Next step: remove packages from hard-eng.json, or add those folders to workspaces.".into(),
        ));
    }
    Ok(())
}

/// Each fault of each folder of `packages` at once, so no folder waits for the next run.
fn folder_faults(
    root: &Path,
    separate: &BTreeSet<String>,
    listed: &BTreeSet<String>,
    causes: &[Cause],
) -> Vec<String> {
    let mut faults = Vec::new();
    let mut unmatched = Vec::new();
    for folder in separate {
        let own = git::read_project_file(root, &graph::join(folder, MANIFEST));
        let own = own.and_then(|own| serde_json::from_slice::<serde_json::Value>(&own).ok());
        if own.is_some_and(|own| own.get("workspaces").is_some()) {
            faults.push(format!(
                "{folder}/package.json has workspaces, and a folder of packages in hard-eng.json is one package. Next step: remove workspaces from {folder}/package.json, or list those folders in packages instead of {folder}."
            ));
        }
        let missing: Vec<String> = [MANIFEST, "bun.lock"]
            .into_iter()
            .map(|name| graph::join(folder, name))
            .filter(|file| !listed.contains(file))
            .collect();
        for file in &missing {
            faults.push(format!(
                "{file} is not a file of the project: it is missing, or Git ignores it. Next step: run bun install in {folder} and commit {folder}/bun.lock, or remove {folder} from packages in hard-eng.json."
            ));
        }
        let is_unmatched = causes
            .iter()
            .any(|cause| matches!(cause, Cause::SeparateLock { folder: other } if other == folder));
        if missing.is_empty() && is_unmatched {
            unmatched.push(folder.as_str());
        }
    }
    faults.extend(unmatched_locks(&unmatched));
    faults
}

fn unmatched_locks(folders: &[&str]) -> Option<String> {
    let first = folders.first()?;
    let locks: Vec<String> = folders
        .iter()
        .map(|folder| format!("{folder}/bun.lock"))
        .collect();
    let (which, verb) = if folders.len() == 1 {
        (format!("{first}/package.json"), "does")
    } else {
        ("the package.json beside it".to_owned(), "do")
    };
    Some(format!(
        "{} {verb} not match {which}, or cannot be read, so the packages that the tests depend on are not known. Next step: run bun install in {}.",
        locks.join(", "),
        folders.join(" and in ")
    ))
}

fn bare_folders<'a>(root: &Path, separate: &'a BTreeSet<String>) -> Vec<&'a String> {
    let bare = |folder: &&String| {
        let place = root.join(folder);
        !place.join("node_modules").is_dir() && !crate::key::installs_nothing(&place)
    };
    separate.iter().filter(bare).collect()
}

fn not_installed(folders: &[&String]) -> Option<String> {
    let names: Vec<&str> = folders.iter().map(|folder| folder.as_str()).collect();
    let (named, each) = (names.join(", "), names.join(" and in "));
    let it = if names.len() == 1 { "it" } else { "they" };
    (!names.is_empty()).then(|| {
        format!(
            "no packages are installed in {named}, so {it} cannot be judged. Next step: run bun install in {each}."
        )
    })
}

/// The install of the root does not count for a folder of `packages`.
pub(crate) fn uninstalled(loaded: &Loaded) -> Vec<&String> {
    bare_folders(&loaded.root, &loaded.separate)
}

/// One refusal for every missing install: that of the root, when the caller found one, and that of each listed folder.
pub(crate) fn refuse_uninstalled(loaded: &Loaded, root: Option<String>) -> Result<(), CheckError> {
    let lines: Vec<String> = root
        .into_iter()
        .chain(not_installed(&uninstalled(loaded)))
        .collect();
    if lines.is_empty() {
        Ok(())
    } else {
        Err(CheckError(lines.join("\n")))
    }
}

fn refuse_nested_settings(
    packages: &BTreeSet<String>,
    bunfigs: &[String],
) -> Result<(), CheckError> {
    for file in bunfigs {
        let Some(inner) = file.strip_suffix(&format!("/{BUNFIG}")) else {
            continue;
        };
        let outer = packages
            .iter()
            .find(|outer| inner.starts_with(&format!("{outer}/")));
        if let Some(outer) = outer {
            return Err(CheckError(format!(
                "the package {inner} holds its own bunfig.toml and lies inside the package {outer}. One supported layout: a package with its own bunfig.toml does not lie inside another package, because one start cannot give each of them its own settings. Next step: move the settings of {inner} into the bunfig.toml of the project root, or move {inner} out of {outer}."
            )));
        }
        let held = packages
            .iter()
            .find(|held| held.starts_with(&format!("{inner}/")));
        if let Some(held) = held {
            return Err(CheckError(format!(
                "the package {held} lies inside the package {inner}, which holds its own bunfig.toml. A package with its own bunfig.toml may not hold another package, because one start must own each test file. Next step: move {held} out of {inner}, or move the settings of {inner} into the bunfig.toml of the project root."
            )));
        }
    }
    Ok(())
}

/// The packages in a folder below the root.
fn named(packages: &BTreeSet<String>) -> impl Iterator<Item = &String> {
    packages
        .iter()
        .filter(|package| package.as_str() != graph::ONE_PACKAGE)
}

/// Writes the settings of a test start in `folder` to `place`, when the project has some that the start leaves out.
pub fn test_settings_file(
    loaded: &Loaded,
    folder: &str,
    place: PathBuf,
) -> Result<Option<PathBuf>, CheckError> {
    let Some(settings) = loaded.test_settings.get(&graph::join(folder, BUNFIG)) else {
        return Ok(None);
    };
    fs::write(&place, settings).map_err(io)?;
    Ok(Some(place))
}

fn counted_bunfigs(
    root: &Path,
    packages: &BTreeSet<String>,
    listed: &BTreeSet<String>,
) -> Result<Vec<String>, CheckError> {
    let mut found = Vec::new();
    let places = std::iter::once(BUNFIG.to_owned())
        .chain(named(packages).map(|package| format!("{package}/{BUNFIG}")));
    for path in places {
        match fs::symlink_metadata(root.join(&path)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(io(error)),
            Ok(_) => {}
        }
        if !git::is_project_file(root, &path) {
            return Err(CheckError(format!(
                "{path} is a link, or it lies behind a link, or it is not a regular file. Bun would read it, and the program never follows a link. Next step: replace it with a regular file in the folder, or delete it."
            )));
        }
        if !listed.contains(&path) {
            return Err(CheckError(format!(
                "{path} is a bunfig.toml that git ignores, so no check would see it, but Bun reads it. Next step: stop ignoring the file, or delete it."
            )));
        }
        found.push(path);
    }
    Ok(found)
}

fn is_there(root: &Path, file: &str) -> Result<bool, CheckError> {
    match fs::symlink_metadata(root.join(file)) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(io(error)),
    }
}

/// A file that Git ignores now and that the base held is left too.
fn is_left(
    root: &Path,
    listed: &BTreeSet<String>,
    base_files: &[String],
    is_one: impl Fn(&str) -> bool,
) -> bool {
    listed.iter().any(|file| is_one(file))
        || base_files
            .iter()
            .any(|file| is_one(file) && is_there(root, file).unwrap_or(true))
}

/// True too when the root should be a package and is none, so that the refusal of that fault stays.
fn holds_package(
    root: &Path,
    packages: &BTreeSet<String>,
    listed: &BTreeSet<String>,
    base_files: &[String],
    changes: &[Change],
) -> Result<bool, CheckError> {
    let moved = foreign::moved(root, changes, base_files);
    let is_code = |file: &str| is_own_source(root, file) || moved.contains(file);
    if is_there(root, MANIFEST)? {
        let is_one = packages.iter().map(String::as_str).eq([graph::ONE_PACKAGE]);
        let mut files = listed.iter().chain(base_files);
        return Ok(!is_one || files.any(|file| is_code(file)));
    }
    let had = base_files.iter().any(|file| file == MANIFEST);
    Ok(had && is_left(root, listed, base_files, is_code))
}

pub(crate) fn is_own_source(root: &Path, file: &str) -> bool {
    tsc::is_source(file) && !has_modules_folder(file) && !foreign::is_foreign(root, file)
}

/// A tool reads such a file at the root of a workspace too, for example `eslint.config.js`.
pub(crate) fn is_root_settings(file: &str) -> bool {
    !file.contains('/') && file.contains(".config.") && !crate::verify::is_test_file(file)
}

fn refuse_orphans(
    root: &Path,
    head: &BTreeSet<String>,
    base: &BTreeSet<String>,
    moved: &BTreeSet<&str>,
) -> Result<(), CheckError> {
    for dir in base.difference(head) {
        if dir == graph::ONE_PACKAGE {
            let left = git::tree_files(root, dir)?.into_iter().find(|file| {
                (is_own_source(root, file) || moved.contains(file.as_str()))
                    && !is_root_settings(file)
                    && graph::owner(head.iter(), file).is_none()
            });
            if let Some(file) = left {
                return Err(CheckError(format!(
                    "the project root was one package and now has workspaces, but no package owns {file}, so its checks and tests would vanish. Next step: move it into a package folder, or delete it."
                )));
            }
            continue;
        }
        let left = git::tree_files(root, dir)?
            .into_iter()
            .any(|file| !has_modules_folder(&file) && graph::owner(head.iter(), &file).is_none());
        if left {
            return Err(CheckError(format!(
                "the folder {dir} is no longer a package, but files that no package owns remain in it, so their checks and tests would vanish. Next step: restore {dir}/package.json, or delete the files that remain."
            )));
        }
    }
    Ok(())
}

pub(crate) fn refuse_unsure(pick: &Pick) -> Result<(), CheckError> {
    for cause in pick.causes() {
        match cause {
            Cause::UnsupportedWorkspacePattern { side, pattern } => {
                return Err(CheckError(format!(
                    "the workspace pattern {pattern} ({side:?}) is not understood, so the packages are not known. Next step: list the package folders in the workspaces field, or use only literal folders, * and ** segments."
                )));
            }
            Cause::UnreadableFolder { side, path } => {
                return Err(CheckError(format!(
                    "the folder {path} ({side:?}) cannot be read, so the packages are not known. Next step: make the folder readable, or list the package folders in the workspaces field."
                )));
            }
            Cause::OldLock { path } => {
                return Err(CheckError(format!(
                    "bun.lock does not match {path}, so the packages that the tests depend on are not known. Next step: run bun install, so that bun.lock matches each package.json."
                )));
            }
            Cause::SeparateLock { .. } => {
                let folders: Vec<&str> = pick
                    .causes()
                    .iter()
                    .filter_map(|cause| match cause {
                        Cause::SeparateLock { folder } => Some(folder.as_str()),
                        _ => None,
                    })
                    .collect();
                return Err(CheckError(unmatched_locks(&folders).unwrap_or_default()));
            }
            Cause::LinkedPackage { path } => {
                return Err(CheckError(format!(
                    "bun.lock names the workspace package {path}, but that folder is a link or lies behind a link, so its files are not known. Next step: list the real folder in the workspaces field and remove the link, then run bun install."
                )));
            }
            _ => {}
        }
    }
    if pick.is_all() && pick.packages().is_empty() {
        return Err(CheckError(
            "no package was found, so the program cannot choose what to run. Next step: list the package folders in the workspaces field of the root package.json.".into(),
        ));
    }
    Ok(())
}

pub fn has_modules_folder(path: &str) -> bool {
    path.split('/').any(|part| part == "node_modules")
}

pub(crate) fn is_yaml(path: &str) -> bool {
    path.ends_with(".yml") || path.ends_with(".yaml")
}

/// Bun looks for tests in no folder below the package that starts with a dot.
pub(crate) fn has_dot_folder(package: &str, file: &str) -> bool {
    let inside = file.strip_prefix(package).unwrap_or(file);
    let folder = inside.rsplit_once('/').map_or("", |(folder, _)| folder);
    folder.split('/').any(|part| part.starts_with('.'))
}

pub fn lintable(root: &Path, changes: &[Change]) -> Vec<String> {
    changes
        .iter()
        .filter(|change| {
            !change.deleted
                && is_own_source(root, &change.path)
                && git::is_project_file(root, &change.path)
        })
        .map(|change| change.path.clone())
        .collect()
}

/// A run beside the others. No return leaves it behind: the end of the value waits for it.
pub(crate) struct Joined<T>(Option<JoinHandle<Result<T, CheckError>>>);

impl<T: Send + 'static> Joined<T> {
    pub(crate) fn start(run: impl FnOnce() -> Result<T, CheckError> + Send + 'static) -> Self {
        Joined(Some(std::thread::spawn(run)))
    }
}

impl<T> Joined<T> {
    pub(crate) fn is_over(&self) -> bool {
        self.0.as_ref().is_none_or(JoinHandle::is_finished)
    }

    pub(crate) fn ended(mut self, name: &str) -> Result<T, CheckError> {
        let stopped = || CheckError(format!("{name} stopped"));
        let thread = self.0.take().ok_or_else(stopped)?;
        thread.join().map_err(|_| stopped())?
    }
}

impl<T> Drop for Joined<T> {
    fn drop(&mut self) {
        if let Some(thread) = self.0.take() {
            let _ = thread.join();
        }
    }
}

/// The lock says that the run lives, also to a run that cannot see its process.
pub struct TempFolder {
    path: PathBuf,
    _lock: Option<fs::File>,
}

impl TempFolder {
    pub fn create(prefix: &str) -> Result<TempFolder, CheckError> {
        let parent = git::temp_dir();
        fs::create_dir_all(&parent).map_err(io)?;
        for _ in 0..100 {
            let path = parent.join(format!("{prefix}-{}-{}", std::process::id(), unique()));
            fs::create_dir(&path).map_err(io)?;
            // Another start can take the folder for an abandoned one before the lock holds.
            if let Ok(folder) = fs::File::open(&path)
                && let Some(lock) = crate::private::locked(folder, &path)
            {
                return Ok(TempFolder {
                    path,
                    _lock: Some(lock),
                });
            }
            let _ = fs::remove_dir(&path);
        }
        Err(CheckError("no temporary folder can be locked".into()))
    }

    pub(crate) fn create_at(path: PathBuf) -> Result<Self, CheckError> {
        // Only this account may look into it.
        let made = fs::DirBuilder::new().mode(0o700).create(&path);
        made.map_err(io)?;
        Ok(TempFolder { path, _lock: None })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn a_temp_folder_cannot_take_over_an_existing_directory() -> Result<(), CheckError> {
    let owner = TempFolder::create("already-held")?;
    let marker = owner.path().join("owned");
    fs::write(&marker, "live").map_err(io)?;
    assert!(
        TempFolder::create_at(owner.path().to_owned()).is_err(),
        "a second holder took over a live folder"
    );
    assert_eq!(fs::read_to_string(marker).map_err(io)?, "live");
    Ok(())
}

#[test]
fn concurrent_temp_folders_with_one_prefix_have_independent_lifetimes() -> Result<(), CheckError> {
    let start = std::sync::Barrier::new(32);
    let mut folders = std::thread::scope(|scope| {
        let tasks: Vec<_> = (0..32)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    TempFolder::create("concurrent")
                })
            })
            .collect();
        tasks
            .into_iter()
            .map(|task| {
                task.join()
                    .map_err(|_| CheckError("folder worker failed".into()))?
            })
            .collect::<Result<Vec<_>, CheckError>>()
    })?;
    let paths: BTreeSet<_> = folders.iter().map(TempFolder::path).collect();
    assert_eq!(paths.len(), folders.len(), "shared a live temporary folder");
    while let Some(folder) = folders.pop() {
        assert!(folder.path().is_dir());
        let path = folder.path().to_owned();
        drop(folder);
        assert!(!path.exists());
    }
    Ok(())
}

pub(crate) fn base_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn test_setup_causes(
    root: &Path,
    paths: &[String],
    bunfigs: &[String],
) -> Result<Vec<Cause>, CheckError> {
    let mut causes: Vec<Cause> = paths
        .iter()
        .filter(|path| base_name(path) == BUNFIG)
        .map(|path| Cause::TestSetup { path: path.clone() })
        .collect();
    for file in bunfigs {
        let file = file.clone();
        let dir = file
            .strip_suffix(BUNFIG)
            .unwrap_or("")
            .trim_end_matches('/');
        let text = read_settings(root, &file)?;
        let found = bunfig::preloads(&text)
            .map_err(|why| CheckError(format!("{file} cannot be checked: {why}.")))?;
        for item in found {
            match item
                .path
                .as_deref()
                .and_then(|value| preload_target(root, dir, value))
            {
                Some(name) => causes.extend(
                    paths
                        .iter()
                        .filter(|path| **path == name)
                        .map(|path| Cause::TestSetup { path: path.clone() }),
                ),
                None => causes.push(Cause::UnsupportedPreload {
                    file: file.clone(),
                    place: item.place,
                    value: item.value,
                }),
            }
        }
    }
    Ok(causes)
}

fn literal_components(value: &str) -> Option<(usize, Vec<&str>)> {
    let mut rest = value;
    let mut ups = 0;
    while let Some(inner) = rest.strip_prefix("../") {
        rest = inner;
        ups += 1;
    }
    if ups == 0 {
        rest = value.strip_prefix("./")?;
    }
    let parts: Vec<&str> = rest.split('/').collect();
    parts
        .iter()
        .all(|part| !part.is_empty() && *part != "." && *part != ".." && !part.contains('\\'))
        .then_some((ups, parts))
}

/// A preload may leave its package, but not the project.
pub fn preload_target(root: &Path, dir: &str, value: &str) -> Option<String> {
    let (ups, parts) = literal_components(value)?;
    let mut names: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
    names.truncate(names.len().checked_sub(ups)?);
    names.extend(parts);
    let target = names.join("/");
    git::is_project_file(root, &target).then_some(target)
}

struct Picked {
    pick: Pick,
    base_packages: BTreeSet<String>,
    base_files: Vec<String>,
    own_names: graph::OwnNames,
    texts: graph::Texts,
}

fn pick_packages(
    root: &Path,
    base: &str,
    paths: &[String],
    forced: Vec<Cause>,
    (packages, listed, separate): (&BTreeSet<String>, &BTreeSet<String>, &BTreeSet<String>),
) -> Result<Picked, CheckError> {
    let folder = TempFolder::create("hard-eng-base")?;
    let files = git::write_base_manifests(root, base, folder.path())?;
    let at_base = graph::packages_of(folder.path(), separate);
    let (by_path, texts) = graph::by_path(root, &[packages, &at_base], listed);
    let paths = documents::as_read(root, paths, [packages, &at_base], listed);
    let (pick, own_names) =
        graph::pick_with(folder.path(), root, &paths, forced, by_path, separate);
    Ok(Picked {
        pick,
        base_packages: at_base,
        base_files: files,
        own_names,
        texts,
    })
}

pub(crate) fn store_reason(dir: &Path, reason: Option<&str>) -> Result<(), CheckError> {
    let path = dir.join("result-store.txt");
    if let Some(why) = reason {
        return fs::write(path, why.replace(['\n', '\r'], " ")).map_err(io);
    }
    remove(&path)
}

pub fn unique() -> u128 {
    let (nanos, counter) = unique_parts();
    (nanos << u64::BITS) | u128::from(counter)
}

pub(crate) fn unique_parts() -> (u128, u64) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    (nanos, NEXT.fetch_add(1, Ordering::Relaxed))
}

/// A test counts the programs that a command starts. A line that is not written makes its exact count fail.
#[cfg(debug_assertions)]
fn write_start(list: &Path, program: &Path) {
    use std::io::Write as _;
    let name = program.file_name().unwrap_or_default();
    let line = format!("{}\n", git::shown(Path::new(name)));
    let opened = std::fs::OpenOptions::new().append(true).open(list);
    if let Err(error) = opened.and_then(|mut file| file.write_all(line.as_bytes())) {
        eprintln!("hard-eng: no start is counted: {error}");
    }
}

pub fn tool_command(program: &Path, root: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(root).env_clear();
    for name in KEPT_ENV {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    #[cfg(debug_assertions)]
    for name in ["HARD_ENG_TEST_GUARD", "HARD_ENG_TEST_DATA_HOME"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    #[cfg(debug_assertions)]
    if let Some(list) = std::env::var_os("HARD_ENG_TEST_STARTS") {
        write_start(Path::new(&list), program);
    }
    if std::env::var_os("TMPDIR").is_some() {
        command.env("TMPDIR", git::temp_dir());
    }
    command.envs(TOOL_ENV);
    command
}

pub fn path_args(paths: &[String]) -> Vec<OsString> {
    let mut args = vec![OsString::from("--")];
    args.extend(paths.iter().map(OsString::from));
    args
}

pub fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

pub fn identity(root: &Path, job: &str, parts: &[String], files: &[String]) -> String {
    let mut text = format!(
        "hard-eng-check 1\njob {job}\nprogram {}\n",
        env!("CARGO_PKG_VERSION")
    );
    for part in parts {
        text.push_str(&format!("part {}\n", sha256_hex(part.as_bytes())));
    }
    for file in files {
        let digest = git::read_project_file(root, file)
            .map_or_else(|| "missing".to_owned(), |bytes| sha256_hex(&bytes));
        text.push_str(&format!("file {file} {digest}\n"));
    }
    sha256_hex(text.as_bytes())
}

pub struct Job {
    pub name: &'static str,
    pub outcome: Outcome,
    pub skipped: bool,
    pub evidence: PathBuf,
    pub inputs: String,
}

pub struct Stamp<'a> {
    pub writer: &'a Writer,
    pub dir: &'a Path,
    pub tree: &'a str,
    pub base: &'a str,
    pub changes: &'a [Change],
    /// False when the run says that its results count for nothing.
    pub counts: bool,
    /// The whole branch, when the run judges only a later part of it.
    pub(crate) branch: Option<&'a Branch>,
}

/// The branch of a turn end that judges only what its session changed.
#[derive(Clone)]
pub struct Branch {
    root: PathBuf,
    dir: PathBuf,
    base: String,
    bases: Arc<OnceLock<BTreeSet<String>>>,
}

impl Branch {
    /// `base` is the base commit of the whole branch, and `dir` holds the records of the tree. The search runs beside the caller.
    pub(crate) fn find(root: &Path, dir: PathBuf, base: &str) -> Branch {
        let branch = Branch {
            root: root.to_owned(),
            dir,
            base: base.to_owned(),
            bases: Arc::default(),
        };
        let beside = branch.clone();
        std::thread::spawn(move || beside.bases().len());
        branch
    }

    /// The other commits of the base branch that a stored pass of the whole branch names.
    fn bases(&self) -> &BTreeSet<String> {
        self.bases.get_or_init(|| {
            let is_whole = |base: &String| {
                git::compared(&self.root, base).is_ok_and(|named| named.from == self.base)
            };
            let passes = crate::jobs::ALL
                .iter()
                .filter_map(|job| read_record(&self.dir, job)?.ok())
                .filter(|record| record.result == Verdict::Success);
            let bases: BTreeSet<String> = passes.map(|record| record.subject.base).collect();
            let others = bases.into_iter().filter(|base| *base != self.base);
            others.filter(is_whole).collect()
        })
    }

    pub(crate) fn is_base(&self, base: &str) -> bool {
        base == self.base || self.bases().contains(base)
    }

    /// Whether the stored result of the job is a pass of the whole branch that this build wrote for these files.
    fn has_pass(&self, stamp: &Stamp<'_>, job: &str) -> bool {
        is_of_this_build(stamp.dir, job)
            && read_record(stamp.dir, job).is_some_and(|found| {
                found.is_ok_and(|record| {
                    record.result == Verdict::Success
                        && record.subject.tree == stamp.tree
                        && record.subject.base != stamp.base
                        && matches!(&record.kind, Kind::CheckJob { job: name } if name == job)
                        && self.is_base(&record.subject.base)
                })
            })
    }
}

impl<'a> Stamp<'a> {
    pub(crate) fn of(writer: &'a Writer, dir: &'a Path, tree: &'a str, loaded: &'a Loaded) -> Self {
        Stamp {
            writer,
            dir,
            tree,
            base: &loaded.asked_base,
            changes: &loaded.changes,
            counts: true,
            branch: None,
        }
    }
}

pub(crate) fn open_store(dir: Option<&Path>, in_ci: bool) -> Result<Option<Store>, CheckError> {
    match dir {
        Some(dir) if !in_ci => Ok(Some(Store::new(absolute(dir)?))),
        _ => Ok(None),
    }
}

pub(crate) fn record_folder(records: &Path, tree: &str) -> Result<PathBuf, CheckError> {
    let dir = absolute(records)?.join(tree);
    fs::create_dir_all(&dir).map_err(io)?;
    // A run uses the records, so the clean-up of old ones passes them over.
    let used = fs::File::open(&dir).and_then(|dir| dir.set_modified(std::time::SystemTime::now()));
    used.map_err(io)?;
    fs::canonicalize(dir).map_err(io)
}

pub(crate) fn placed_job(
    evidence: PathBuf,
    name: &'static str,
    required: &'static [(&'static str, JsonType)],
    report: &[u8],
    inputs: String,
) -> Result<Job, CheckError> {
    fs::write(&evidence, report).map_err(io)?;
    Ok(Job {
        name,
        outcome: report::read(&Format::Json(required), Some(0), &evidence),
        skipped: false,
        inputs,
        evidence,
    })
}

pub(crate) fn refused_job(
    root: &Path,
    name: &'static str,
    evidence: PathBuf,
    why: String,
) -> Result<Job, CheckError> {
    let body = serde_json::json!({ "refused": why });
    fs::write(&evidence, body.to_string()).map_err(io)?;
    Ok(Job {
        name,
        inputs: identity(root, name, std::slice::from_ref(&why), &[]),
        outcome: Outcome::Invalid(why),
        skipped: false,
        evidence,
    })
}

pub fn write_record(stamp: &Stamp<'_>, job: &Job, is_stored: bool) -> Result<Record, CheckError> {
    let path = crate::git::shown(&job.evidence);
    let evidence = if is_stored {
        Evidence::StoreHit {
            path,
            key: job.inputs.clone(),
        }
    } else {
        Evidence::ToolReport { path }
    };
    let result = match (&job.outcome, job.skipped) {
        (_, true) => Verdict::Skipped,
        (Outcome::Pass, false) => Verdict::Success,
        _ => Verdict::Failure,
    };
    let mut paths: Vec<String> = stamp
        .changes
        .iter()
        .map(|change| change.path.clone())
        .collect();
    paths.sort();
    let record = Record {
        kind: Kind::CheckJob {
            job: job.name.to_owned(),
        },
        writer: stamp.writer.clone(),
        subject: Subject {
            tree: stamp.tree.to_owned(),
            base: stamp.base.to_owned(),
            paths,
        },
        inputs: job.inputs.clone(),
        result,
        evidence,
    };
    let text = record
        .to_json()
        .map_err(|error| CheckError(format!("a record cannot be written: {error}")))?;
    let beside = stamp.dir.join(format!("{}.json", beside(job.name)));
    let is_later_part = stamp.counts && record.result != Verdict::Failure;
    if let Some(branch) = stamp.branch.filter(|_| is_later_part)
        && branch.has_pass(stamp, job.name)
    {
        fs::write(beside, &text).map_err(io)?;
        end_kept(stamp.dir, job.name, &record)?;
        keep_pass(stamp.dir, job.name, &text)?;
        return Ok(record);
    }
    remove(&beside)?;
    if is_of_this_build(stamp.dir, job.name) {
        let last = fs::read_to_string(stamp.dir.join(format!("{}.json", job.name)));
        keep_pass(stamp.dir, job.name, &last.map_err(io)?)?;
    }
    end_kept(stamp.dir, job.name, &record)?;
    let mark = stamp.dir.join(build_file(job.name));
    fs::write(stamp.dir.join(format!("{}.json", job.name)), &text).map_err(io)?;
    if stamp.counts {
        fs::write(mark, build_mark(&text)).map_err(io)?;
    } else {
        remove(&mark)?;
    }
    Ok(record)
}

pub(crate) fn remove(path: &Path) -> Result<(), CheckError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(io(error)),
        _ => Ok(()),
    }
}

/// Keeps a pass under its base, so a result over another base does not take it away (#2096).
fn keep_pass(dir: &Path, job: &str, text: &str) -> Result<(), CheckError> {
    match Record::from_json(text) {
        Ok(record) if record.result == Verdict::Success => {
            let file = dir.join(format!(".{job}.{}.pass", record.subject.base));
            fs::write(file, format!("{}\n{text}", build_mark(text))).map_err(io)
        }
        _ => Ok(()),
    }
}

/// Removes what the new result ends: the kept pass over its base, and after a fault each one, because the fault can be theirs too.
/// Another version can have found a fault since then and told nobody, so its results end each one as well.
fn end_kept(dir: &Path, job: &str, new: &Record) -> Result<(), CheckError> {
    let is_ended = new.result == Verdict::Failure || !is_of_this_build(dir, job);
    for (file, kept) in kept_files(dir, job) {
        if is_ended || kept.is_none_or(|kept| kept.subject.base == new.subject.base) {
            remove(&file)?;
        }
    }
    Ok(())
}

/// Each kept pass of the job with its file. One that another build wrote, or that cannot be read, has no record.
fn kept_files(dir: &Path, job: &str) -> Vec<(PathBuf, Option<Record>)> {
    let start = format!(".{job}.");
    let is_kept = |name: &str| name.starts_with(&start) && name.ends_with(".pass");
    let files = fs::read_dir(dir).into_iter().flatten().flatten();
    files
        .filter(|file| file.file_name().to_str().is_some_and(is_kept))
        .map(|file| {
            let text = fs::read_to_string(file.path()).unwrap_or_default();
            let record = text.split_once('\n').and_then(|(mark, text)| {
                (mark == build_mark(text)).then(|| Record::from_json(text).ok())?
            });
            (file.path(), record)
        })
        .collect()
}

/// The kept passes, while the last result is one of this version, which ends them at a fault.
pub(crate) fn kept_passes(dir: &Path, job: &str) -> impl Iterator<Item = Record> {
    let kept = is_of_this_build(dir, job).then(|| kept_files(dir, job));
    kept.into_iter().flatten().filter_map(|(_, kept)| kept)
}

/// The last result of the job, or its kept pass over an asked base when the last one is over another.
pub(crate) fn record_over(
    dir: &Path,
    job: &str,
    is_asked: impl Fn(&str) -> bool,
) -> Option<Result<Record, String>> {
    let last = read_record(dir, job)?;
    if last
        .as_ref()
        .is_ok_and(|last| !is_asked(&last.subject.base))
        && let Some(pass) = kept_passes(dir, job).find(|pass| is_asked(&pass.subject.base))
    {
        return Some(Ok(pass));
    }
    Some(last)
}

/// The name of the result of a later part of the branch, beside the pass of the whole branch.
fn beside(job: &str) -> String {
    format!(".{job}.session")
}

// Beside the record and not in it, so the form of a record does not change. A host leaves hidden files out.
fn build_file(job: &str) -> String {
    format!(".{job}.build")
}

fn build_mark(record: &str) -> String {
    sha256_hex(format!("{}\n{record}", env!("PROGRAM_BUILD")).as_bytes())
}

/// Whether this build wrote the record that is there now, in a run whose results count.
pub(crate) fn is_of_this_build(dir: &Path, job: &str) -> bool {
    let read = |name: String| fs::read_to_string(dir.join(name)).ok();
    read(format!("{job}.json"))
        .is_some_and(|record| read(build_file(job)) == Some(build_mark(&record)))
}

/// Memory and time differ from run to run, so they are printed only on request.
pub(crate) fn stat(line: &str) {
    if std::env::var_os("HARD_ENG_STATS").is_some_and(|value| value == "1") {
        eprintln!("{line}");
    }
}

/// At 300, three of ten findings of 73 real changes lost a name or the repair at their end.
pub const LINE_BYTES: usize = 600;

/// The place stays whole, also when it alone is longer. The rule and its message are cut, and the record keeps the whole report.
pub fn finding_line(job: &str, place: &crate::report::Location) -> String {
    const CUT: &str = "...";
    let mut line = String::new();
    for c in place.file.chars() {
        if c.is_control() {
            line.extend(c.escape_default());
        } else {
            line.push(c);
        }
    }
    if let Some(number) = place.line {
        line.push_str(&format!(":{number}"));
    }
    let message = place
        .message
        .as_deref()
        .or_else(|| place.rule.as_deref().and_then(crate::rule_words::of));
    let parts = [place.rule.as_deref(), message];
    let parts: Vec<String> = parts.into_iter().flatten().map(one_line).collect();
    let said = parts.join(": ");
    let end = format!(" ({job})");
    let room = LINE_BYTES.saturating_sub(line.len() + 1 + end.len());
    if !said.is_empty() && room >= CUT.len() {
        line.push(' ');
        if said.len() <= room {
            line.push_str(&said);
        } else {
            let end = said.floor_char_boundary(room - CUT.len());
            line.push_str(said.get(..end).unwrap_or_default().trim_end());
            line.push_str(CUT);
        }
    }
    line + &end
}

fn one_line(text: &str) -> String {
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    words.join(" ")
}

pub fn describe(job: &Job) -> Vec<String> {
    match &job.outcome {
        Outcome::Pass => Vec::new(),
        Outcome::Invalid(reason) => vec![format!(
            "{}: the result cannot be trusted: {reason}",
            job.name
        )],
        Outcome::Findings { count, locations } => {
            let mut lines: Vec<String> = locations
                .iter()
                .map(|place| finding_line(job.name, place))
                .collect();
            if *count > locations.len() {
                lines.push(format!(
                    "{}: {} more findings with no place, see {}",
                    job.name,
                    count - locations.len(),
                    crate::git::shown(&job.evidence)
                ));
            }
            lines
        }
    }
}

/// What a run has told so far, for a caller that can stop it.
#[derive(Default)]
pub struct Told {
    /// The findings of the jobs that have ended.
    pub(crate) findings: Vec<String>,
    /// The run owes a job of Dart.
    pub(crate) has_dart: bool,
}

pub(crate) type Found = std::sync::Arc<std::sync::Mutex<Told>>;

/// The record of a job in the folder of a tree, or none when no run wrote one.
pub(crate) fn read_record(dir: &Path, name: &str) -> Option<Result<Record, String>> {
    let path = dir.join(format!("{name}.json"));
    Some(match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => Err(e.to_string()),
        Ok(m) if !m.is_file() => Err("not a regular record".into()),
        Ok(_) => fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| Record::from_json(&text).map_err(|e| e.to_string())),
    })
}

#[derive(Default)]
pub(crate) struct RunLedger {
    found: Found,
    base: String,
    expected: Vec<crate::jobs::Expected>,
    failed: std::collections::BTreeSet<&'static str>,
    pub(crate) outcomes: Vec<(&'static str, Outcome)>,
    records: std::collections::BTreeMap<String, Result<Record, String>>,
    keys: std::collections::BTreeMap<String, Option<String>>,
    steps: std::collections::BTreeMap<&'static str, (crate::owed::Why, String)>,
    /// The jobs that did not run, each with a step of its own.
    pub(crate) not_run: std::collections::BTreeSet<&'static str>,
    /// Lines that a run prints whether it passes or not.
    pub(crate) told: Vec<String>,
    /// If the check has to ask for the old findings when its jobs passed.
    pub(crate) asks_old: bool,
    /// The whole branch, when the run judges only a later part of it.
    pub(crate) branch: Option<Branch>,
}

/// The answer of a command whose own jobs pass on a tree where a job of another command failed.
pub(crate) const FAILED: &str = "a job of another command failed";

impl RunLedger {
    pub(crate) fn telling(found: Found, branch: Option<Branch>) -> RunLedger {
        RunLedger {
            found,
            branch,
            ..RunLedger::default()
        }
    }

    /// Forgets a run whose answers count for nothing, before the same run starts again.
    pub(crate) fn begin_again(&mut self) {
        let found = std::mem::take(&mut self.found);
        let mut told = found.lock().unwrap_or_else(PoisonError::into_inner);
        told.findings.clear();
        drop(told);
        *self = Self::telling(found, self.branch.take());
    }

    pub(crate) fn plan(&mut self, base: &str, expected: Vec<crate::jobs::Expected>) {
        let mut told = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        told.has_dart = expected.iter().any(|item| crate::jobs::is_dart(&item.job));
        drop(told);
        self.base = base.into();
        self.expected = expected;
    }

    pub(crate) fn plan_if_missing(&mut self, loaded: &Loaded) {
        if self.expected.is_empty()
            && let Ok(expected) = crate::jobs::expected(loaded)
        {
            self.plan(&loaded.asked_base, expected);
        }
    }

    pub(crate) fn note_failure(&mut self, job: &Job) {
        if !job.skipped {
            self.note_outcome(job.name, &job.outcome);
        }
    }

    pub(crate) fn note_outcome(&mut self, name: &'static str, outcome: &Outcome) {
        if *outcome != Outcome::Pass {
            self.failed.insert(name);
        }
        let mut told = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        let found = &mut told.findings;
        match outcome {
            Outcome::Pass => {}
            Outcome::Invalid(why) => {
                found.push(format!("{name}: the result cannot be trusted: {why}"))
            }
            Outcome::Findings { locations, .. } => {
                found.extend(locations.iter().map(|place| finding_line(name, place)));
            }
        }
        drop(told);
        self.outcomes.push((name, outcome.clone()));
    }

    pub(crate) fn stopped(
        &self,
        options: &crate::check::Options,
        error: CheckError,
    ) -> Result<Summary, CheckError> {
        let error = match crate::unwritable::told(&options.root, &options.records) {
            Some(why) => CheckError(format!("{error}\n{why}")),
            None => error,
        };
        if self.expected.is_empty() {
            return Err(error);
        }
        let mut lines = vec![format!("hard-eng: {error}")];
        lines.extend(
            self.found
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .findings
                .clone(),
        );
        lines.push(self.stopped_line(options));
        Ok(Summary {
            passed: false,
            lines,
        })
    }

    pub(crate) fn stopped_line(&self, options: &crate::check::Options) -> String {
        use crate::owed::{Line, State, Why, command};
        let (root, records) = Self::folders(options);
        let lines: Vec<_> = self
            .expected
            .iter()
            .map(|item| {
                let job = item.job.clone();
                let state = if self.failed.contains(job.as_str()) {
                    State::Failed
                } else if job == crate::jobs::APPLE {
                    crate::owed::on_mac()
                } else if let Some(command) = command(&job, &self.base, root, records) {
                    State::Owed {
                        why: Why::RunStopped,
                        command,
                    }
                } else {
                    State::Owed {
                        why: Why::NoHost,
                        command: "no command exists yet".into(),
                    }
                };
                Line { job, state }
            })
            .collect();
        crate::owed::end_line(&lines)
    }

    pub(crate) fn refused(&self, cause: &crate::key::Unnamed) -> (&'static str, String) {
        (
            "ran",
            crate::owed::refused(&self.expected, &self.failed, cause),
        )
    }

    /// The job could not run here before the command is run.
    pub(crate) fn owes(&mut self, job: &'static str, why: crate::owed::Why, command: String) {
        self.not_run.insert(job);
        self.steps.insert(job, (why, command));
    }

    pub(crate) fn ran(&mut self, job: &Job, record: Record) {
        self.keys.insert(job.name.into(), Some(job.inputs.clone()));
        self.records.insert(job.name.into(), Ok(record));
    }

    pub(crate) fn prior(&mut self, dir: &Path, name: &str, key: String) {
        self.keys.insert(name.into(), Some(key));
        let is_asked = |found: &Result<Record, String>| {
            let record = found.as_ref();
            record.is_ok_and(|record| record.subject.base == self.base)
        };
        let mut found = record_over(dir, name, |base| base == self.base);
        if !found.as_ref().is_some_and(is_asked)
            && let Some(later) = read_record(dir, &beside(name)).filter(is_asked)
        {
            found = Some(later);
        }
        if let Some(record) = found {
            self.records.insert(name.into(), record);
        }
    }

    fn folders(options: &crate::check::Options) -> (Option<&Path>, Option<&Path>) {
        let root = (options.root != Path::new(".")).then_some(options.root.as_path());
        let defaults = options
            .tools
            .store
            .as_deref()
            .and_then(Path::parent)
            .map(|data| own_records(data, &options.root));
        let records =
            (defaults.as_ref() != Some(&options.records)).then_some(options.records.as_path());
        (root, records)
    }

    pub(crate) fn command(
        options: &crate::check::Options,
        job: &str,
        base: &str,
    ) -> Option<String> {
        let (root, records) = Self::folders(options);
        crate::owed::command(job, base, root, records)
    }

    pub(crate) fn finish(
        &mut self,
        options: &crate::check::Options,
        tree: &str,
    ) -> (&'static str, String) {
        let (root, records) = Self::folders(options);
        let mut lines = crate::owed::ledger(
            &self.expected,
            &self.records,
            &self.keys,
            tree,
            &self.base,
            root,
            records,
        );
        for line in &mut lines {
            if let Some((why, command)) = self.steps.remove(line.job.as_str()) {
                line.state = crate::owed::State::Owed { why, command };
            }
        }
        let label = if lines
            .iter()
            .any(|line| line.state == crate::owed::State::Failed)
        {
            FAILED
        } else if lines
            .iter()
            .all(|line| line.state == crate::owed::State::Passed)
        {
            "pass"
        } else {
            "ran"
        };
        (label, crate::owed::end_line(&lines))
    }
}

#[cfg(test)]
mod prior_tests {
    use super::*;

    #[test]
    fn a_later_part_of_the_branch_takes_a_stored_pass_away_only_when_it_is_no_pass()
    -> Result<(), CheckError> {
        let folder = TempFolder::create("record-part")?;
        let dir = folder.path();
        let writer = Writer::DeveloperMachine {};
        let write = |base: &str, outcome: Outcome, skipped: bool, counts: bool| {
            let branch = Branch::find(dir, dir.to_owned(), "whole");
            let stamp = Stamp {
                writer: &writer,
                dir,
                tree: "tree",
                base,
                changes: &[],
                counts,
                branch: (base == "later").then_some(&branch),
            };
            let job = Job {
                name: crate::jobs::LINT,
                outcome,
                skipped,
                evidence: dir.join("report"),
                inputs: "key".into(),
            };
            write_record(&stamp, &job, false).map(|record| record.subject.base)
        };
        let prior = |base: &str| {
            let mut ledger = RunLedger {
                base: base.into(),
                ..RunLedger::default()
            };
            ledger.prior(dir, crate::jobs::LINT, "key".into());
            let found = ledger.records.remove(crate::jobs::LINT);
            found
                .and_then(Result::ok)
                .map(|record| (record.subject.base, record.result))
        };
        let passed = |base: &str| Some((base.to_owned(), Verdict::Success));
        let fault = || Outcome::Invalid("fault".into());

        for skipped in [false, true] {
            write("whole", Outcome::Pass, false, true)?;
            assert_eq!(write("later", Outcome::Pass, skipped, true)?, "later");
            assert_eq!(prior("whole"), passed("whole"), "skipped {skipped}");
            let later = if skipped {
                Verdict::Skipped
            } else {
                Verdict::Success
            };
            assert_eq!(prior("later"), Some(("later".into(), later)));
        }
        write("later", fault(), false, true)?;
        let failed = Some(("later".to_owned(), Verdict::Failure));
        assert_eq!((prior("whole"), prior("later")), (failed.clone(), failed));
        write("later", Outcome::Pass, false, true)?;
        assert_eq!(
            prior("whole"),
            passed("later"),
            "a repaired fault is no pass of the branch"
        );

        write("whole", Outcome::Pass, false, true)?;
        write("later", Outcome::Pass, false, true)?;
        write("whole", fault(), false, true)?;
        let failed = Some(("whole".to_owned(), Verdict::Failure));
        assert_eq!(prior("later"), failed, "an older pass came back");

        write("whole", Outcome::Pass, false, true)?;
        write("later", Outcome::Pass, false, false)?;
        assert_eq!(
            prior("whole"),
            passed("later"),
            "a result that does not count"
        );
        assert!(!is_of_this_build(dir, crate::jobs::LINT));
        write("older", Outcome::Pass, false, true)?;
        write("later", Outcome::Pass, false, true)?;
        for base in ["older", "later"] {
            assert_eq!(
                prior(base),
                passed(base),
                "each base keeps its pass (#2096)"
            );
        }
        assert_eq!(prior("other"), passed("later"), "a pass of another base");
        // A version that knows no kept passes finds a fault, passes over one base, and leaves the kept ones where they are.
        let kept = kept_files(dir, crate::jobs::LINT);
        let texts: Vec<_> = kept
            .into_iter()
            .map(|(file, _)| (fs::read(&file), file))
            .collect();
        assert!(!texts.is_empty());
        write("third", fault(), false, true)?;
        for (text, file) in texts {
            fs::write(file, text.map_err(io)?).map_err(io)?;
        }
        let mark = dir.join(build_file(crate::jobs::LINT));
        fs::write(&mark, "older").map_err(io)?;
        let failed = Some(("third".to_owned(), Verdict::Failure));
        assert_eq!((prior("older"), prior("later")), (failed.clone(), failed));
        let last = dir.join(format!("{}.json", crate::jobs::LINT));
        let text = fs::read_to_string(&last).map_err(io)?;
        fs::write(&last, text.replace("failure", "success")).map_err(io)?;
        assert_eq!(prior("older"), passed("third"), "a pass from before it");
        write("third", Outcome::Pass, false, true)?;
        assert_eq!(prior("older"), passed("third"), "nor after the next one");

        write("older", Outcome::Pass, false, true)?;
        write("later", Outcome::Pass, false, true)?;
        write("older", fault(), false, true)?;
        let failed = Some(("older".to_owned(), Verdict::Failure));
        assert_eq!((prior("older"), prior("later")), (failed.clone(), failed));
        write("other", Outcome::Pass, false, true)?;
        for base in ["older", "later"] {
            assert_eq!(prior(base), passed("other"), "a pass from before a fault");
        }
        Ok(())
    }

    #[test]
    fn a_non_regular_record_is_rejected_before_reading() -> Result<(), CheckError> {
        let folder = TempFolder::create("record-kind")?;
        fs::create_dir(folder.path().join("job.json")).map_err(io)?;
        let mut ledger = RunLedger::default();
        ledger.prior(folder.path(), "job", "current".into());
        assert_eq!(ledger.records["job"], Err("not a regular record".into()));
        Ok(())
    }

    #[test]
    fn metadata_errors_other_than_absence_are_unreadable() -> Result<(), CheckError> {
        let folder = TempFolder::create("record-read")?;
        let file = folder.path().join("file");
        fs::write(&file, "").map_err(io)?;
        let mut ledger = RunLedger::default();
        ledger.prior(&file, "job", "current".into());
        assert!(matches!(ledger.records.get("job"), Some(Err(_))));
        Ok(())
    }
}
