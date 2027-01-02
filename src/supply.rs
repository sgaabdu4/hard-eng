use crate::booking;
use crate::first_scan;
use crate::foreign::is_foreign;
use crate::git::{self, Added, Change, Passed};
use crate::install::pin::LOCK as PROGRAM_LOCK;
use crate::jobs;
use crate::other_locks;
use crate::owed::Why;
use crate::packages::{self, Advisory, List, Lock, Package, Scanner, Stored, Young};
use crate::reformatted::Reformatted;
use crate::registry;
use crate::report::{JsonType, Outcome};
use crate::rule_cache;
use crate::secrets;
use crate::store::{Lookup, Store};
use crate::tools::{self, Proof, sha256_hex};
use crate::work::{self, CheckError, Job, has_modules_folder, identity, io};
use serde_json::{Value, json};
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Error;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::SystemTime;

const SECRETS_TOOL: &str = "kingfisher";
const PACKAGES_TOOL: &str = "osv-scanner";
const LOCKS: [&str; 2] = ["bun.lock", "bun.lockb"];
const LOCK: &str = "bun.lock";
const SECRETS_REPORT: &str = "secrets.evidence.json";
const PACKAGES_REPORT: &str = "packages.evidence.json";

pub(crate) struct Run<'a> {
    pub(crate) root: &'a Path,
    pub(crate) dir: &'a Path,
    pub(crate) base: &'a str,
    /// The state that is judged.
    pub(crate) tree: &'a str,
    pub(crate) added: &'a Added,
    pub(crate) separate: &'a BTreeSet<String>,
    pub(crate) store: Option<&'a Store>,
    /// The key of the record of the secrets job, when it can be named before the job.
    pub(crate) key: Option<String>,
    pub(crate) changes: &'a [Change],
    pub(crate) passed: &'a [Passed],
    /// The project folder as it was named, for the commands that are shown.
    pub(crate) named_root: &'a Path,
    pub(crate) is_turn_end: bool,
}

pub(crate) enum Answer {
    Done {
        job: Job,
        /// No tool started.
        hit: bool,
        note: Option<String>,
    },
    Owed {
        name: &'static str,
        why: Why,
        said: String,
        command: String,
    },
}

pub(crate) struct Owed {
    why: Why,
    pub(crate) said: String,
    pub(crate) command: String,
}

/// `passed`: what the commits of the branch wrote and changed again.
pub(crate) fn has_new_text(changes: &[Change], passed: &[Passed]) -> bool {
    !passed.is_empty() || changes.iter().any(|change| !change.deleted)
}

/// A lock file of any language that this job reads.
pub(crate) fn is_any_lock(path: &str) -> bool {
    is_lock(path) || other_locks::format(path).is_some()
}

pub(crate) fn has_package_file(changes: &[Change]) -> bool {
    changes.iter().any(|change| is_of_packages(&change.path))
}

pub(crate) fn is_of_packages(path: &str) -> bool {
    is_package_file(path) || is_any_lock(path)
}

/// The lock of the root holds the packages of each workspace folder.
fn is_package_file(path: &str) -> bool {
    LOCKS.contains(&path)
        || (path.rsplit('/').next() == Some("package.json") && !has_modules_folder(path))
}

/// A lock of this project or of one in a folder of it, which `bun install` there writes.
pub(crate) fn is_lock(path: &str) -> bool {
    let name = path.rsplit('/').next();
    name.is_some_and(|name| LOCKS.contains(&name)) && !has_modules_folder(path)
}

/// The folders whose lock answers for the change, from the root, which is the empty name.
pub(crate) fn lock_folders(
    root: &Path,
    listed: &BTreeSet<String>,
    changes: &[Change],
) -> BTreeSet<String> {
    let changed = || changes.iter().map(|change| change.path.as_str());
    let inner = changed().filter(|path| is_lock(path));
    let mut folders: BTreeSet<String> = inner
        .filter_map(|path| Some(path.rsplit_once('/')?.0))
        // A folder with no lock left joined the workspace of the root, or is gone.
        .filter(|folder| {
            let is_there = |name| fs::symlink_metadata(root.join(folder).join(name)).is_ok();
            LOCKS.into_iter().any(is_there)
        })
        .map(str::to_owned)
        .collect();
    // A folder of `packages` answers for its own manifest. Each other package file is one of the root.
    let mut own = listed.clone();
    own.insert(String::new());
    let files = changed().filter(|path| is_package_file(path));
    folders.extend(files.map(|path| {
        let is_manifest = path.rsplit('/').next() == Some("package.json");
        let folder = is_manifest
            .then(|| crate::graph::owner(own.iter(), path))
            .flatten();
        folder.cloned().unwrap_or_default()
    }));
    folders
}

/// A place whose packages the job judges.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    /// The folder of a `bun.lock`.
    Bun(String),
    /// A lock file of another language.
    Other(String),
}

impl Place {
    fn of(path: &str) -> Option<Place> {
        if is_lock(path) {
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            return Some(Place::Bun(folder.to_owned()));
        }
        other_locks::format(path).map(|_| Place::Other(path.to_owned()))
    }

    /// A link to another lock of the project holds the packages of that one, so that one is judged.
    fn at(root: &Path, path: &str) -> Option<Place> {
        match Place::of(path)? {
            Place::Other(link) => {
                Some(linked_lock(root, &link).map_or(Place::Other(link), Place::Other))
            }
            bun @ Place::Bun(_) => Some(bun),
        }
    }

    fn list(&self) -> List {
        match self {
            Place::Bun(_) => List::Npm,
            Place::Other(path) => other_locks::format(path).map_or(List::Npm, |one| one.list()),
        }
    }

    fn file(&self) -> String {
        match self {
            Place::Bun(folder) if folder.is_empty() => LOCK.to_owned(),
            Place::Bun(folder) => format!("{folder}/{LOCK}"),
            Place::Other(path) => path.clone(),
        }
    }

    /// The lock and the text that the scanner gets. `None`: there is none, or it cannot be read.
    fn known(&self, root: &Path) -> Option<(Lock, String)> {
        match self {
            Place::Bun(folder) => {
                let root = folder_at(root, folder);
                let text = packages::head_lock(&root).ok()??;
                Some((packages::lock(&root, &text).ok()?, text))
            }
            Place::Other(path) => {
                let text = git::project_text(root, path)?;
                let lock = other_locks::read(path, other_locks::format(path)?, &text).ok()?;
                let text = scanned_text(&lock);
                Some((lock, text))
            }
        }
    }
}

/// `None` for a target that the commit may not hold: nobody else would see its packages.
fn linked_lock(root: &Path, link: &str) -> Option<String> {
    let place = root.join(link);
    if !fs::symlink_metadata(&place).ok()?.is_symlink() {
        return None;
    }
    let target = fs::canonicalize(place).ok()?;
    let target = target.strip_prefix(fs::canonicalize(root).ok()?).ok()?;
    let target = target.to_str()?;
    let is_judged = other_locks::format(target) == other_locks::format(link)
        && git::is_project_file(root, target)
        && matches!(git::is_ignored(root, Path::new(target)), Ok(false));
    is_judged.then(|| target.to_owned())
}

fn scanned_text(lock: &Lock) -> String {
    let packages = lock.published.iter();
    let packages = packages.map(|one| (one.name.as_str(), one.version.as_str()));
    lock.list.lock_text(packages)
}

/// The places that the change touches.
fn changed_places(root: &Path, listed: &BTreeSet<String>, changes: &[Change]) -> BTreeSet<Place> {
    let bun = lock_folders(root, listed, changes)
        .into_iter()
        .map(Place::Bun);
    let others = changes.iter().filter(|change| !change.deleted);
    let others = others.filter_map(|change| match Place::at(root, &change.path) {
        Some(Place::Other(path)) => Some(Place::Other(path)),
        _ => None,
    });
    bun.chain(others).collect()
}

/// Each lock of the project. One in a folder of tests is made up, and one of an installed skill
/// is not of this project.
/// The one of the root counts also when Git ignores it.
fn all_places(root: &Path, files: &[String]) -> BTreeSet<Place> {
    let is_real = |path: &&String| !other_locks::is_made_up(path) && !is_foreign(root, path);
    let real = files.iter().filter(is_real);
    let own = root.join(LOCK).is_file().then(|| Place::Bun(String::new()));
    real.filter_map(|path| Place::of(path)).chain(own).collect()
}

/// The lists that the check of this project can use.
pub(crate) fn lists(
    root: &Path,
    listed: &BTreeSet<String>,
    changes: &[Change],
    files: &[String],
) -> BTreeSet<List> {
    let places = changed_places(root, listed, changes).into_iter();
    let places = places.chain(all_places(root, files));
    places.map(|place| place.list()).collect()
}

pub(crate) fn folder_at(root: &Path, folder: &str) -> PathBuf {
    if folder.is_empty() {
        root.to_owned()
    } else {
        root.join(folder)
    }
}

/// What cannot be read, with the folder when it is not the root.
pub(crate) fn in_folder(folder: &str, why: &str) -> String {
    if folder.is_empty() {
        why.to_owned()
    } else {
        format!("in {folder}: {why}")
    }
}

pub(crate) fn list_folder() -> Result<PathBuf, String> {
    tools::data_dir_from_env()
        .map(|data| data.join("advisories"))
        .map_err(|error| error.to_string())
}

/// The fault list that a check can use now.
fn list_state(of: List) -> Stored {
    list_folder().map_or(Stored::None, |list| {
        packages::stored(&list, of, SystemTime::now())
    })
}

/// It changes when an answer about packages can change with no change of a file.
pub(crate) fn list_word() -> String {
    let words = List::ALL.map(|list| match list_state(list) {
        Stored::None => "none".to_owned(),
        Stored::Old => "old".to_owned(),
        Stored::Fresh(sha256) => sha256,
    });
    words.join(" ")
}

pub(crate) fn packages_key(key: &str) -> String {
    sha256_hex(format!("{key} {}", list_word()).as_bytes())
}

/// The program of a tool. The error is the text for the person.
pub(crate) fn program(name: &str) -> Result<PathBuf, String> {
    program_by(name, Proof::Content)
}

pub(crate) fn program_by(name: &str, proof: Proof) -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("HARD_ENG_TEST_SCANNERS") {
        let program = PathBuf::from(dir).join(name);
        return program
            .is_file()
            .then_some(program)
            .ok_or_else(|| format!("{name} is not installed"));
    }
    installed_by(name, proof)
}

/// The pinned program of a tool in the data folder. The error is the text for the person.
pub(crate) fn installed(name: &str) -> Result<PathBuf, String> {
    installed_by(name, Proof::Content)
}

pub(crate) fn installed_by(name: &str, proof: Proof) -> Result<PathBuf, String> {
    let failed = |error: tools::ToolsError| match error {
        tools::ToolsError::NotInstalled { tool, version } => {
            format!("{tool} {version} is not installed")
        }
        tools::ToolsError::Damaged { tool, version } => {
            format!("the installed files of {tool} {version} do not match tools.lock.json")
        }
        other => other.to_string(),
    };
    let lock = tools::embedded_lock().map_err(failed)?;
    let platform = tools::platform().ok_or("this platform has no pinned tools")?;
    let data = tools::data_dir_from_env().map_err(failed)?;
    proof.path(&lock, name, platform, &data).map_err(failed)
}

/// Work that an installed tool needs one time on a machine.
pub(crate) fn prepare(name: &str, program: &Path) -> Result<(), String> {
    if name == SECRETS_TOOL {
        let data = tools::data_dir_from_env().map_err(|error| error.to_string())?;
        return secrets::compile_rules(program, &data);
    }
    Ok(())
}

fn scanner(name: &str, proof: Proof) -> Result<PathBuf, Owed> {
    program_by(name, proof).map_err(|said| Owed {
        why: Why::NoTool,
        said,
        command: format!("hard-eng tools install {name}"),
    })
}

fn answer_key(list: &str, lock: &str) -> String {
    let build = env!("PROGRAM_BUILD");
    let lock = sha256_hex(lock.as_bytes());
    sha256_hex(format!("package faults 2 {build} {list} {lock}").as_bytes())
}

fn answered(store: Option<&Store>, key: &str) -> Option<Vec<Advisory>> {
    match store?.lookup(key) {
        Lookup::Report(report) => serde_json::from_slice(&report).ok(),
        _ => None,
    }
}

/// A stored fault list is newer than the last answer for a lock of this project, or that answer
/// names a fault that must be repaired. Without a result store, as in CI, there is no last answer.
pub(crate) fn is_due(root: &Path, store: Option<&Store>) -> bool {
    let is_stored = |list| matches!(list_state(list), Stored::Fresh(_));
    if !List::ALL.into_iter().any(is_stored) {
        return false;
    }
    let Ok(files) = git::tree_files(root, ".") else {
        return false;
    };
    let start = Start::of(root);
    let is_open = |place: Place| {
        let Stored::Fresh(list) = list_state(place.list()) else {
            return false;
        };
        let Some((lock, text)) = place.known(root) else {
            return false;
        };
        !lock.published.is_empty()
            && answered(store, &answer_key(&list, &text))
                .is_none_or(|known| known.iter().any(|one| start.is_late(one)))
    };
    let mut places = all_places(root, &files).into_iter();
    places.any(is_open) && program(PACKAGES_TOOL).is_ok()
}

/// When the project started with this program. An urgent fault that became public later blocks.
struct Start<'a> {
    root: &'a Path,
    at: OnceCell<Option<i64>>,
}

impl Start<'_> {
    fn of(root: &Path) -> Start<'_> {
        Start {
            root,
            at: OnceCell::new(),
        }
    }

    fn is_late(&self, fault: &Advisory) -> bool {
        let published = fault.published.as_deref().filter(|_| fault.is_urgent());
        let Some(published) = published.and_then(packages::unix_seconds) else {
            return false;
        };
        let read = || {
            git::first_commit_time(self.root, PROGRAM_LOCK)
                .ok()
                .flatten()
        };
        self.at.get_or_init(read).is_some_and(|at| at < published)
    }
}

/// What the jobs read, held by their own threads.
pub(crate) struct Own {
    pub(crate) root: PathBuf,
    pub(crate) dir: PathBuf,
    pub(crate) base: String,
    pub(crate) tree: String,
    pub(crate) added: Arc<Added>,
    pub(crate) separate: BTreeSet<String>,
    pub(crate) store: Option<Store>,
    pub(crate) key: Option<String>,
    pub(crate) changes: Vec<Change>,
    pub(crate) passed: Vec<Passed>,
    pub(crate) expected: Vec<jobs::Expected>,
    pub(crate) named_root: PathBuf,
    pub(crate) is_turn_end: bool,
}

impl Own {
    fn run(&self) -> Run<'_> {
        Run {
            root: &self.root,
            dir: &self.dir,
            base: &self.base,
            tree: &self.tree,
            added: &self.added,
            separate: &self.separate,
            store: self.store.as_ref(),
            key: self.key.clone(),
            changes: &self.changes,
            passed: &self.passed,
            named_root: &self.named_root,
            is_turn_end: self.is_turn_end,
        }
    }
}

type Given<T> = Result<Result<T, Owed>, CheckError>;

/// A job beside the other ones. No return leaves it behind.
struct Beside<T>(Option<JoinHandle<Given<T>>>);

impl<T: Send + 'static> Beside<T> {
    fn start(own: &Arc<Own>, name: &str, job: fn(&Run<'_>) -> Given<T>) -> Self {
        let is_expected = own.expected.iter().any(|item| item.job == name);
        Beside(is_expected.then(|| {
            let own = Arc::clone(own);
            thread::spawn(move || job(&own.run()))
        }))
    }
}

impl<T> Beside<T> {
    fn ended(&mut self, name: &str) -> Option<Given<T>> {
        let stopped = |_| Err(CheckError(format!("{name}: the job stopped")));
        self.0.take().map(|job| job.join().unwrap_or_else(stopped))
    }
}

impl<T> Drop for Beside<T> {
    fn drop(&mut self) {
        if let Some(job) = self.0.take() {
            let _ = job.join();
        }
    }
}

/// The jobs `secrets` and `packages` beside the other ones.
pub(crate) struct Started {
    own: Arc<Own>,
    secrets: Beside<Secrets>,
    packages: Beside<Answer>,
}

impl Started {
    pub(crate) fn new(own: Own) -> Started {
        let own = Arc::new(own);
        Started {
            secrets: Beside::start(&own, jobs::SECRETS, first_scan_of_secrets),
            packages: Beside::start(&own, jobs::PACKAGES, packages_job),
            own,
        }
    }

    pub(crate) fn has_packages(&self) -> bool {
        self.packages.0.is_some()
    }

    /// `keep` stores the report of the secrets job.
    pub(crate) fn ended(
        mut self,
        reformatted: &Reformatted<'_>,
        keep: &dyn Fn(&Started, &[u8]),
    ) -> Result<Vec<Answer>, CheckError> {
        let answer = |name, given: Given<Answer>| {
            given.map(|given| {
                given.unwrap_or_else(|owed| Answer::Owed {
                    name,
                    why: owed.why,
                    said: owed.said,
                    command: owed.command,
                })
            })
        };
        let secrets = self.secrets.ended(jobs::SECRETS).map(|given| {
            let given = given.and_then(|given| match given {
                Ok(Secrets::Stored(answer)) => Ok(Ok(answer)),
                Ok(Secrets::Read(scan)) => {
                    let keep = |report: &[u8]| keep(&self, report);
                    judged(&self.own.run(), scan, reformatted, &keep).map(Ok)
                }
                Err(owed) => Ok(Err(owed)),
            });
            answer(jobs::SECRETS, given)
        });
        let packages = self.packages.ended(jobs::PACKAGES);
        let packages = packages.map(|given| answer(jobs::PACKAGES, given));
        secrets.into_iter().chain(packages).collect()
    }
}

enum Secrets {
    Stored(Answer),
    Read(Scan),
}

struct Scan {
    scanner: SecretScanner,
    earlier: Vec<git::Earlier>,
    outcome: Outcome,
    files: usize,
}

fn first_scan_of_secrets(run: &Run<'_>) -> Given<Secrets> {
    let name = jobs::SECRETS;
    if let (Some(store), Some(key)) = (run.store, &run.key)
        && let Lookup::Report(report) = store.lookup(key)
    {
        let job = placed(run, name, SECRETS_REPORT, &report)?;
        if !matches!(job.outcome, Outcome::Invalid(_)) {
            let (hit, note) = (true, None);
            return Ok(Ok(Secrets::Stored(Answer::Done { job, hit, note })));
        }
    }
    let scanner = match SecretScanner::find(run.is_turn_end, Proof::of(run.is_turn_end))? {
        Ok(scanner) => scanner,
        Err(owed) => return Ok(Err(owed)),
    };
    let earlier = git::earlier(run.root, run.base, run.passed, run.changes)?;
    let (outcome, files, _) =
        scanner.scan(run.root, (run.root, Some(run.tree)), (run.added, &earlier))?;
    Ok(Ok(Secrets::Read(Scan {
        scanner,
        earlier,
        outcome,
        files,
    })))
}

fn judged(
    run: &Run<'_>,
    scan: Scan,
    reformatted: &Reformatted<'_>,
    keep: &dyn Fn(&[u8]),
) -> Result<Answer, CheckError> {
    let name = jobs::SECRETS;
    let Scan {
        scanner,
        earlier,
        mut outcome,
        mut files,
    } = scan;
    // A line that only the format changed brings no secret, so those files are read once more.
    if let Outcome::Findings { locations, .. } = &outcome {
        let placed = locations.iter().filter(|place| place.line.is_some());
        let named = placed.map(|place| place.file.as_str()).collect();
        if let Some(narrowed) = reformatted.narrowed(run.added, &named)?
            && narrowed.added != *run.added
        {
            (outcome, files, _) = scanner.scan(
                run.root,
                (run.root, Some(run.tree)),
                (&narrowed.added, &earlier),
            )?;
        }
    }
    let (note, hit) = (None, false);
    let job = match outcome {
        Outcome::Invalid(why) => refused(run, name, SECRETS_REPORT, why)?,
        outcome => {
            let findings = match &outcome {
                Outcome::Findings { locations, .. } => locations.as_slice(),
                _ => &[],
            };
            let findings: Vec<Value> = findings
                .iter()
                .map(|place| {
                    json!({
                        "file": place.file,
                        "line": place.line.unwrap_or(1),
                        "rule": place.rule,
                    })
                })
                .collect();
            let report = json!({ "files": files, "findings": findings }).to_string();
            let job = placed(run, name, SECRETS_REPORT, report.as_bytes())?;
            // Stored at once, so a turn end that is cut during the next scan does not lose it.
            if !matches!(job.outcome, Outcome::Invalid(_)) {
                keep(report.as_bytes());
            }
            job
        }
    };
    Ok(Answer::Done { job, hit, note })
}

/// The pinned secret scanner with the folder of its compiled rules.
pub(crate) struct SecretScanner {
    program: PathBuf,
    rules: PathBuf,
}

impl SecretScanner {
    /// With `needs_rules` it is owed while the rules are not compiled, which takes about a minute.
    pub(crate) fn find(needs_rules: bool, proof: Proof) -> Result<Result<Self, Owed>, CheckError> {
        let program = match scanner(SECRETS_TOOL, proof) {
            Ok(program) => program,
            Err(owed) => return Ok(Err(owed)),
        };
        let data = tools::data_dir_from_env().map_err(|error| CheckError(error.to_string()))?;
        let rules = secrets::rules_folder(&data, &program);
        if needs_rules && !rule_cache::has_rules(&rules) {
            return Ok(Err(Owed {
                why: Why::NoRules,
                said: "the secret scanner has no compiled rules on this machine, and they take about a minute".into(),
                command: format!("hard-eng tools install {SECRETS_TOOL}"),
            }));
        }
        Ok(Ok(Self { program, rules }))
    }

    /// Scans the added lines of files under `files` and those of earlier commits, in a booking of the project `booked`. The second
    /// value is the number of copies that the scanner read.
    pub(crate) fn scan(
        &self,
        booked: &Path,
        state: (&Path, Option<&str>),
        changes: (&Added, &[git::Earlier]),
    ) -> Result<(Outcome, usize, secrets::Texts), CheckError> {
        let stopped = RefCell::new(None);
        let found = booking::run(booked, jobs::SECRETS, BTreeSet::<&str>::new(), |lease| {
            let output = |command| {
                let done = lease.output(command);
                done.map_err(|error| not_run(&stopped, SECRETS_TOOL, error))
            };
            Ok(secrets::scan_by(
                state,
                changes,
                || first_scan::rules(&self.program, Some(&self.rules), output),
                |folder, args| {
                    let mut command = work::tool_command(&self.program, folder);
                    command.args(args);
                    rule_cache::with_rules(&self.rules, folder, |rules| {
                        command.arg(rule_cache::flag(rules));
                        Ok(output(command)?.status.code())
                    })
                },
            ))
        })?;
        match stopped.into_inner() {
            Some(error) => Err(error),
            None => Ok(found),
        }
    }

    /// Searches the Git history of the project folder for keys that no file of `now` holds and no one revoked.
    pub(crate) fn history(
        &self,
        root: &Path,
        now: &[String],
        revoked: &[String],
    ) -> Result<Outcome, CheckError> {
        let store = git::common_dir(root).map_err(|error| CheckError(error.0))?;
        let stopped = RefCell::new(None);
        let found = booking::run(root, jobs::SECRETS, BTreeSet::<&str>::new(), |lease| {
            Ok(secrets::history_by(
                (root, &store),
                (now, revoked),
                |folder, args| {
                    let mut command = work::tool_command(&self.program, folder);
                    command.args(args);
                    rule_cache::with_rules(&self.rules, folder, |rules| {
                        command.arg(rule_cache::flag(rules));
                        let done = lease.output(command);
                        let done = done.map_err(|error| not_run(&stopped, SECRETS_TOOL, error))?;
                        Ok(done.status.code())
                    })
                },
            ))
        })?;
        match stopped.into_inner() {
            Some(error) => Err(error),
            None => Ok(found),
        }
    }
}

/// A stopped tool ends the whole run, as it does for each other job.
fn not_run(stopped: &RefCell<Option<CheckError>>, tool: &str, error: Error) -> String {
    let error = if error.kind() == std::io::ErrorKind::Interrupted {
        CheckError(format!("{tool} was interrupted"))
    } else {
        io(error)
    };
    let said = error.0.clone();
    stopped.replace(Some(error));
    said
}

fn packages_job(run: &Run<'_>) -> Result<Result<Answer, Owed>, CheckError> {
    let (mut hit, mut packages) = (true, 0);
    let (mut old_faults, mut findings) = (BTreeSet::new(), Vec::new());
    let start = Start::of(run.root);
    let changed = changed_places(run.root, run.separate, run.changes);
    let mut places = changed.clone();
    if !run.is_turn_end {
        // The other locks change nothing, so they need a list that is there, and a form that is known.
        let files = git::tree_files(run.root, ".").map_err(|error| CheckError(error.0))?;
        places.extend(all_places(run.root, &files).into_iter().filter(|place| {
            matches!(list_state(place.list()), Stored::Fresh(_)) && place.known(run.root).is_some()
        }));
    }
    for place in places {
        let (folder, part) = match &place {
            Place::Bun(folder) => {
                let root = folder_at(run.root, folder);
                let is_changed = changed.contains(&place);
                (folder.as_str(), judge_lock(run, &start, &root, is_changed)?)
            }
            Place::Other(path) => ("", judge_other(run, &start, path)?),
        };
        let part = match part {
            Ok(part) => part,
            Err(Unread::Owed(owed)) => return Ok(Err(owed)),
            Err(Unread::Refused(why)) => {
                let why = in_folder(folder, &why);
                let job = refused(run, jobs::PACKAGES, PACKAGES_REPORT, why)?;
                let (hit, note) = (true, None);
                return Ok(Ok(Answer::Done { job, hit, note }));
            }
        };
        hit &= part.is_hit;
        packages += part.packages;
        old_faults.extend(part.judged.old);
        let line = |id: &str| match &place {
            Place::Bun(_) => line_of(&part.text, id),
            Place::Other(_) => {
                let name = id.rsplit_once('@').map_or(id, |(name, _)| name);
                other_locks::line_of(&part.text, place.list(), name)
            }
        };
        for (id, rule) in &part.judged.found {
            findings.push(json!({ "file": place.file(), "line": line(id), "rule": rule }));
        }
    }
    let report = json!({
        "packages": packages,
        "old": old_faults.len(),
        "old_faults": old_faults,
        "findings": findings,
    });
    let job = placed(
        run,
        jobs::PACKAGES,
        PACKAGES_REPORT,
        report.to_string().as_bytes(),
    )?;
    let note = (!old_faults.is_empty()).then(|| {
        let word = if old_faults.len() == 1 {
            "fault"
        } else {
            "faults"
        };
        format!(
            "{}: {} old {word} in packages that the base has too, listed in {PACKAGES_REPORT}",
            jobs::PACKAGES,
            old_faults.len()
        )
    });
    Ok(Ok(Answer::Done { job, hit, note }))
}

/// What one lock says about the change.
struct Part {
    text: String,
    packages: usize,
    judged: Judged,
    /// No tool started.
    is_hit: bool,
}

/// The list, when the lock needs one that is not there.
fn needed_list(run: &Run<'_>, of: List) -> Result<String, Unread> {
    match list_state(of) {
        Stored::Fresh(list) => Ok(list),
        Stored::Old => {
            let said = "the list of known faults is older than 24 hours";
            Err(Unread::Owed(refresh_owed(run, Why::OldList, said.into())))
        }
        Stored::None => {
            let said = "there is no list of known faults on this machine";
            Err(Unread::Owed(refresh_owed(run, Why::NoList, said.into())))
        }
    }
}

/// The locks of the base that this change made a link to `target`. A package that one of them lacks
/// is new at that place.
fn replaced_locks(
    run: &Run<'_>,
    target: &str,
    format: other_locks::Format,
) -> Result<Vec<Lock>, String> {
    let said = |error: git::GitError| error.0;
    let mut found = Vec::new();
    for change in run.changes.iter().filter(|change| !change.deleted) {
        let link = change.path.as_str();
        if linked_lock(run.root, link).as_deref() != Some(target) {
            continue;
        }
        let from = git::compared(run.root, run.base).map_err(said)?.from;
        if git::is_link_at(run.root, &from, link).map_err(said)? {
            continue;
        }
        if let Some(text) = packages::base_text(run.root, run.base, link)? {
            // One that cannot be read excuses nothing.
            found.push(other_locks::read(link, format, &text).unwrap_or_default());
        }
    }
    Ok(found)
}

/// The known faults in a lock of another language. The age of a release is not asked there.
fn judge_other(
    run: &Run<'_>,
    start: &Start<'_>,
    path: &str,
) -> Result<Result<Part, Unread>, CheckError> {
    let refuse = |why: String| Ok(Err(Unread::Refused(why)));
    let Some(format) = other_locks::format(path) else {
        return refuse(format!("{path} is no lock that the program knows"));
    };
    let text = git::project_text(run.root, path);
    let Some(text) = text else {
        return refuse(format!("{path} is not a regular UTF-8 file"));
    };
    let head = match other_locks::read(path, format, &text) {
        Ok(lock) => lock,
        Err(why) => return refuse(why),
    };
    // With no readable base every package counts as new.
    let base = match packages::base_text(run.root, run.base, path) {
        Ok(text) => text.and_then(|text| other_locks::read(path, format, &text).ok()),
        Err(why) => return refuse(why),
    };
    let mut base = base.unwrap_or_default();
    match replaced_locks(run, path, format) {
        Ok(replaced) => {
            for lock in replaced {
                base.published
                    .retain(|package| lock.published.contains(package));
            }
        }
        Err(why) => return refuse(why),
    }
    let mut part = Part {
        text,
        packages: head.published.len(),
        judged: Judged::default(),
        is_hit: true,
    };
    let brings_new = !head.published.is_subset(&base.published);
    let is_stored = matches!(list_state(format.list()), Stored::Fresh(_));
    if head.published.is_empty() || !brings_new && !is_stored {
        return Ok(Ok(part));
    }
    let list = match needed_list(run, format.list()) {
        Ok(list) => list,
        Err(unread) => return Ok(Err(unread)),
    };
    let after = match faults(run, &list, &scanned_text(&head), &head)? {
        Ok((found, started)) => {
            part.is_hit = !started;
            found
        }
        Err(unread) => return Ok(Err(unread)),
    };
    let before = if after.is_empty() {
        Vec::new()
    } else {
        match faults(run, &list, &scanned_text(&base), &base)? {
            Ok((found, _)) => found,
            Err(unread) => return Ok(Err(unread)),
        }
    };
    part.judged.faults(&after, &before, start);
    Ok(Ok(part))
}

/// `root` holds the lock: the project folder or a folder in it.
fn judge_lock(
    run: &Run<'_>,
    start: &Start<'_>,
    root: &Path,
    is_changed: bool,
) -> Result<Result<Part, Unread>, CheckError> {
    let refuse = |why: String| Ok(Err(Unread::Refused(why)));
    let known = |text: &str| packages::lock(root, text);
    let (text, head) = match packages::head_lock(root) {
        Ok(None) => (String::new(), Lock::default()),
        Ok(Some(text)) => match known(&text) {
            Ok(lock) => (text, lock),
            Err(why) => return refuse(why),
        },
        Err(why) => return refuse(why),
    };
    // A lock that Git ignores is in no change, so the base is asked each time. A change with no
    // package file brings no package, and only a newer fault list is the reason for this job.
    let base_text = if is_changed {
        match packages::base_lock(root, run.base) {
            Ok(text) => text.unwrap_or_default(),
            Err(why) => return refuse(why),
        }
    } else {
        text.clone()
    };
    // With no readable base every package counts as new.
    let (base_text, base) = match known(&base_text) {
        Ok(lock) => (base_text, lock),
        Err(_) => (String::new(), Lock::default()),
    };
    let mut judged = Judged::default();
    let mut is_hit = true;
    let state = list_state(List::Npm);
    // The same name and version on another host is another package.
    let is_new = |package: &Package| {
        !base.published.contains(package)
            || head.elsewhere.get(package) != base.elsewhere.get(package)
    };
    let brings_new = head.published.iter().any(is_new);
    let needs_list = brings_new || matches!(state, Stored::Fresh(_));
    if !head.published.is_empty() && needs_list {
        let list = match needed_list(run, List::Npm) {
            Ok(list) => list,
            Err(unread) => return Ok(Err(unread)),
        };
        let mut faults_of = |text: &str, lock: &Lock| -> Result<_, CheckError> {
            Ok(faults(run, &list, text, lock)?.map(|(found, started)| {
                is_hit &= !started;
                found
            }))
        };
        let after = match faults_of(&text, &head)? {
            Ok(found) => found,
            Err(unread) => return Ok(Err(unread)),
        };
        let (young, unknown) = match young(run, root, &head, &base) {
            Ok(young) => young,
            Err(why) => return refuse(why),
        };
        // The base only excuses, so a clean lock needs no scan of it.
        let before = if after.is_empty() && young.is_empty() {
            Vec::new()
        } else {
            match faults_of(&base_text, &base)? {
                Ok(found) => found,
                Err(unread) => return Ok(Err(unread)),
            }
        };
        judged.faults(&after, &before, start);
        judged.young(young, &packages::fixed(&base, &before, &head, &after));
        if judged.found.is_empty() && !unknown.is_empty() {
            let said = format!(
                "the release time of {} new packages is not known here, the first is {}",
                unknown.len(),
                unknown.first().map_or("", String::as_str)
            );
            let owed = refresh_owed(run, Why::NoReleaseTime, said);
            return Ok(Err(Unread::Owed(owed)));
        }
    }
    for (name, source) in head.other.difference(&base.other) {
        judged.found.insert((
            format!("{name}@{source}"),
            format!("{name}@{source} is not from a package registry, so no fault list covers it"),
        ));
    }
    let packages = head.published.len();
    Ok(Ok(Part {
        text,
        packages,
        judged,
        is_hit,
    }))
}

/// A run over a whole project compares with the empty tree, so no package of it is new.
fn is_whole(run: &Run<'_>) -> bool {
    run.base == git::EMPTY_TREE
}

fn refresh_owed(run: &Run<'_>, why: Why, said: String) -> Owed {
    let word = |path: &Path| git::shell_word(path);
    let mut command = "hard-eng packages refresh".to_owned();
    if is_whole(run) {
        return Owed { why, said, command };
    }
    command.push_str(&format!(" --base {}", word(Path::new(&run.base))));
    if run.named_root != Path::new(".") {
        command.push_str(&format!(" --root {}", word(run.named_root)));
    }
    Owed { why, said, command }
}

enum Unread {
    Owed(Owed),
    Refused(String),
}

/// The known faults of the packages in a lock, from the store or from the scanner, and whether the
/// scanner started. The answer is stored at once, so a run that is stopped later keeps it.
fn faults(
    run: &Run<'_>,
    list: &str,
    text: &str,
    lock: &Lock,
) -> Result<Result<(Vec<Advisory>, bool), Unread>, CheckError> {
    if lock.published.is_empty() {
        return Ok(Ok((Vec::new(), false)));
    }
    let key = answer_key(list, text);
    if let Some(answer) = answered(run.store, &key) {
        return Ok(Ok((answer, false)));
    }
    let program = match scanner(PACKAGES_TOOL, Proof::of(run.is_turn_end)) {
        Ok(program) => program,
        Err(owed) => return Ok(Err(Unread::Owed(owed))),
    };
    let folder = list_folder().map_err(CheckError)?;
    if let Err(why) = packages::usable(&folder, lock.list, SystemTime::now()) {
        return Ok(Err(Unread::Owed(refresh_owed(run, Why::NoList, why))));
    }
    let scanner = Scanner {
        program: &program,
        list: &folder,
    };
    let stopped = RefCell::new(None);
    let scan = booking::run(run.root, jobs::PACKAGES, BTreeSet::<&str>::new(), |lease| {
        Ok(scanner.faults(text, lock, |command| {
            lease
                .output(command)
                .map_err(|error| not_run(&stopped, PACKAGES_TOOL, error))
        }))
    })?;
    if let Some(error) = stopped.into_inner() {
        return Err(error);
    }
    if packages::stored(&folder, lock.list, SystemTime::now()) != Stored::Fresh(list.to_owned()) {
        let why = "the list of known faults changed during the run. Next step: run the same command again.";
        return Ok(Err(Unread::Refused(why.into())));
    }
    let answer = match scan {
        Ok(answer) => answer,
        Err(why) => return Ok(Err(Unread::Refused(why))),
    };
    if let (Some(store), Ok(report)) = (run.store, serde_json::to_vec(&answer)) {
        let _ = store.save_report(&key, &report);
    }
    Ok(Ok((answer, true)))
}

fn late(fault: &Advisory) -> String {
    let day = fault.published.as_deref().and_then(|time| time.get(..10));
    let step = match &fault.release {
        Some(release) => format!(
            "move {} to {release} or later, also when only another package asks for it",
            fault.package
        ),
        None => format!("take {} out", fault.package),
    };
    format!(
        "{fault}. It is public since {}, after this project started with hard-eng, so it stops each change. Next step: {step}",
        day.unwrap_or("a later day")
    )
}

#[derive(Default)]
struct Judged {
    /// The package and what is wrong with it.
    found: BTreeSet<(String, String)>,
    old: BTreeSet<String>,
}

impl Judged {
    /// A fault is old when the base has the same advisory for as many versions of the package. A
    /// version that is new and can be malware is never old, and neither is an urgent fault that
    /// became public after the project started with this program.
    fn faults(&mut self, after: &[Advisory], before: &[Advisory], start: &Start<'_>) {
        type Versions<'a> = BTreeMap<(&'a str, &'a str), Vec<&'a Advisory>>;
        fn grouped(all: &[Advisory]) -> Versions<'_> {
            let mut groups = Versions::new();
            for one in all {
                let group = (one.package.as_str(), one.id.as_str());
                groups.entry(group).or_default().push(one);
            }
            groups
        }
        let before = grouped(before);
        for (group, now) in grouped(after) {
            let had = before.get(&group).map_or(&[][..], Vec::as_slice);
            let is_more = now.len() > had.len();
            for one in now {
                let is_new = !had.iter().any(|old| old.version == one.version);
                let id = || format!("{}@{}", one.package, one.version);
                if is_new && (is_more || one.malware) {
                    self.found.insert((id(), one.to_string()));
                } else if start.is_late(one) {
                    self.found.insert((id(), late(one)));
                } else {
                    self.old.insert(one.to_string());
                }
            }
        }
    }

    /// A young version that ends a known fault of the base passes.
    fn young(&mut self, young: Vec<Young>, fixes: &BTreeSet<(String, String)>) {
        let is_fix = |one: &Young| fixes.contains(&(one.package.clone(), one.version.clone()));
        let held = young.into_iter().filter(|one| !is_fix(one)).collect();
        for one in Young::joined(held) {
            let id = format!("{}@{}", one.package, one.version);
            self.found.insert((id, one.to_string()));
        }
    }
}

/// The new packages that are too young, and those whose release time is not stored.
fn young(
    run: &Run<'_>,
    root: &Path,
    head: &Lock,
    base: &Lock,
) -> Result<(Vec<Young>, Vec<String>), String> {
    let (mut found, mut unknown) = (Vec::new(), Vec::new());
    // The age is a condition for a new package. A run over a whole project has none.
    if is_whole(run) {
        return Ok((found, unknown));
    }
    let added: Vec<&Package> = head.published.difference(&base.published).collect();
    if added.is_empty() {
        return Ok((found, unknown));
    }
    let list = list_folder()?;
    let age = packages::setting(root)?;
    for package in added {
        let Some(published) = release_time(&list, root, package) else {
            unknown.push(format!("{}@{}", package.name, package.version));
            continue;
        };
        let required = packages::required(age.as_ref(), package);
        let now = SystemTime::now();
        if let Some(young) = packages::judge_age(package, &published, required, now)? {
            found.push(young);
        }
    }
    Ok((found, unknown))
}

/// One file for each package, because a release time never changes. `by` is the public registry,
/// whose answer counts for every project, or the project whose settings chose another one.
fn release_file(list: &Path, package: &Package, by: &[u8]) -> PathBuf {
    let Package {
        name,
        version,
        integrity,
    } = package;
    let mut id = format!("{name}\n{version}\n{integrity}\n").into_bytes();
    id.extend(by);
    list.join("releases").join(sha256_hex(&id))
}

pub(crate) fn release_time(list: &Path, root: &Path, package: &Package) -> Option<String> {
    let time = |by: &[u8]| fs::read_to_string(release_file(list, package, by)).ok();
    time(registry::PUBLIC.as_bytes()).or_else(|| {
        let root = root.canonicalize().ok()?;
        time(root.as_os_str().as_bytes())
    })
}

/// `root` is canonical.
pub(crate) fn keep_release_time(
    list: &Path,
    root: &Path,
    package: &Package,
    registry: &str,
    time: &str,
) -> Result<(), String> {
    let by = if registry == registry::PUBLIC {
        registry.as_bytes()
    } else {
        root.as_os_str().as_bytes()
    };
    Store::save_stats(&release_file(list, package, by), time.as_bytes())
        .map_err(|error| format!("a release time cannot be stored: {error}"))
}

/// Only the place that is shown: the lock was read by its own reader.
fn line_of(text: &str, id: &str) -> usize {
    let entry = format!("[\"{id}\"");
    let line = text.lines().position(|line| line.contains(&entry));
    line.map_or(1, |at| at + 1)
}

fn placed(run: &Run<'_>, name: &'static str, file: &str, report: &[u8]) -> Result<Job, CheckError> {
    let required: &[_] = if name == jobs::SECRETS {
        &[("files", JsonType::Number)]
    } else {
        &[
            ("packages", JsonType::Number),
            ("old", JsonType::Number),
            ("old_faults", JsonType::Array),
        ]
    };
    let text = String::from_utf8(report.to_vec()).unwrap_or_default();
    let inputs = identity(run.root, name, &[text], &[]);
    work::placed_job(run.dir.join(file), name, required, report, inputs)
}

/// A job with no answer that can be trusted.
fn refused(run: &Run<'_>, name: &'static str, file: &str, why: String) -> Result<Job, CheckError> {
    work::refused_job(run.root, name, run.dir.join(file), why)
}
