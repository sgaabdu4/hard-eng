use crate::booking;
use crate::first_scan;
use crate::git::{self, Added, Change, Passed};
use crate::jobs;
use crate::owed::Why;
use crate::packages::{self, Advisory, Lock, Package, Scanner, Stored};
use crate::reformatted::Reformatted;
use crate::registry;
use crate::report::{self, Format, JsonPlaces, JsonSpec, JsonType, Outcome};
use crate::rule_cache;
use crate::secrets;
use crate::store::{Lookup, Store};
use crate::tools::{self, Proof, sha256_hex};
use crate::work::{self, CheckError, Job, has_modules_folder, identity, io};
use serde_json::{Value, json};
use std::cell::RefCell;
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

pub(crate) fn has_package_file(changes: &[Change]) -> bool {
    changes.iter().any(|change| is_of_packages(&change.path))
}

pub(crate) fn is_of_packages(path: &str) -> bool {
    is_package_file(path) || is_lock(path)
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
pub(crate) fn lock_folders(root: &Path, changes: &[Change]) -> BTreeSet<String> {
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
    // With no package file in the change a newer fault list is the reason, and it is for the root.
    if !has_package_file(changes) || changed().any(is_package_file) {
        folders.insert(String::new());
    }
    folders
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
fn list_state() -> Stored {
    list_folder().map_or(Stored::None, |list| {
        packages::stored(&list, SystemTime::now())
    })
}

/// It changes when an answer about packages can change with no change of a file.
pub(crate) fn list_word() -> String {
    match list_state() {
        Stored::None => "none".to_owned(),
        Stored::Old => "old".to_owned(),
        Stored::Fresh(sha256) => sha256,
    }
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
    sha256_hex(format!("package faults 1 {build} {list} {lock}").as_bytes())
}

fn answered(store: Option<&Store>, key: &str) -> Option<Vec<Advisory>> {
    match store?.lookup(key) {
        Lookup::Report(report) => serde_json::from_slice(&report).ok(),
        _ => None,
    }
}

/// The stored fault list is newer than the last answer for the lock of this project. Without a
/// result store there is no last answer, so only a change of a lock file or package file counts.
pub(crate) fn is_due(root: &Path, store: Option<&Store>) -> bool {
    let (Some(store), Stored::Fresh(list)) = (store, list_state()) else {
        return false;
    };
    let Ok(Some(text)) = packages::head_lock(root) else {
        return false;
    };
    packages::lock(root, &text).is_ok_and(|lock| !lock.published.is_empty())
        && answered(Some(store), &answer_key(&list, &text)).is_none()
        && program(PACKAGES_TOOL).is_ok()
}

/// What the jobs read, held by their own threads.
pub(crate) struct Own {
    pub(crate) root: PathBuf,
    pub(crate) dir: PathBuf,
    pub(crate) base: String,
    pub(crate) tree: String,
    pub(crate) added: Arc<Added>,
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
    for folder in lock_folders(run.root, run.changes) {
        let part = match judge_lock(run, &folder_at(run.root, &folder))? {
            Ok(part) => part,
            Err(Unread::Owed(owed)) => return Ok(Err(owed)),
            Err(Unread::Refused(why)) => {
                let why = in_folder(&folder, &why);
                let job = refused(run, jobs::PACKAGES, PACKAGES_REPORT, why)?;
                let (hit, note) = (true, None);
                return Ok(Ok(Answer::Done { job, hit, note }));
            }
        };
        hit &= part.is_hit;
        packages += part.packages;
        old_faults.extend(part.judged.old);
        let file = if folder.is_empty() {
            LOCK.to_owned()
        } else {
            format!("{folder}/{LOCK}")
        };
        for (id, rule) in &part.judged.found {
            findings.push(json!({ "file": file, "line": line_of(&part.text, id), "rule": rule }));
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

/// `root` holds the lock: the project folder or a folder in it.
fn judge_lock(run: &Run<'_>, root: &Path) -> Result<Result<Part, Unread>, CheckError> {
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
    let base_text = if has_package_file(run.changes) {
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
    let state = list_state();
    // The same name and version on another host is another package.
    let is_new = |package: &Package| {
        !base.published.contains(package)
            || head.elsewhere.get(package) != base.elsewhere.get(package)
    };
    let brings_new = head.published.iter().any(is_new);
    let needs_list = brings_new || matches!(state, Stored::Fresh(_));
    if !head.published.is_empty() && needs_list {
        let list = match state {
            Stored::Fresh(list) => list,
            Stored::Old => {
                let said = "the list of known faults is older than 24 hours";
                let owed = refresh_owed(run, Why::OldList, said.into());
                return Ok(Err(Unread::Owed(owed)));
            }
            Stored::None => {
                let said = "there is no list of known faults on this machine";
                let owed = refresh_owed(run, Why::NoList, said.into());
                return Ok(Err(Unread::Owed(owed)));
            }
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
        judged.faults(&after, &before);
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
    if let Err(why) = packages::usable(&folder, SystemTime::now()) {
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
    if packages::stored(&folder, SystemTime::now()) != Stored::Fresh(list.to_owned()) {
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

#[derive(Default)]
struct Judged {
    /// The package and what is wrong with it.
    found: BTreeSet<(String, String)>,
    old: BTreeSet<String>,
}

impl Judged {
    /// A fault is old when the base has the same advisory for as many versions of the package. A
    /// version that is new and can be malware is never old.
    fn faults(&mut self, after: &[Advisory], before: &[Advisory]) {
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
                if is_new && (is_more || one.malware) {
                    let id = format!("{}@{}", one.package, one.version);
                    self.found.insert((id, one.to_string()));
                } else {
                    self.old.insert(one.to_string());
                }
            }
        }
    }

    /// A young version that ends a known fault of the base passes.
    fn young(&mut self, young: Young<'_>, fixes: &BTreeSet<(String, String)>) {
        for (package, why) in young {
            if !fixes.contains(&(package.name.clone(), package.version.clone())) {
                let id = format!("{}@{}", package.name, package.version);
                self.found.insert((id, why));
            }
        }
    }
}

type Young<'a> = Vec<(&'a Package, String)>;

/// The new packages that are too young, and those whose release time is not stored.
fn young<'a>(
    run: &Run<'_>,
    root: &Path,
    head: &'a Lock,
    base: &'a Lock,
) -> Result<(Young<'a>, Vec<String>), String> {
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
            found.push((package, young.to_string()));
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
    let evidence = run.dir.join(file);
    fs::write(&evidence, report).map_err(io)?;
    let required = if name == jobs::SECRETS {
        vec![("files".into(), JsonType::Number)]
    } else {
        vec![
            ("packages".into(), JsonType::Number),
            ("old".into(), JsonType::Number),
            ("old_faults".into(), JsonType::Array),
        ]
    };
    let spec = Format::Json(JsonSpec {
        required,
        findings: "findings".into(),
        places: Some(JsonPlaces {
            file: "file".into(),
            line: "line".into(),
            rule: Some("rule".into()),
        }),
    });
    let text = String::from_utf8(report.to_vec()).unwrap_or_default();
    Ok(Job {
        name,
        outcome: report::read(&spec, Some(0), &evidence),
        skipped: false,
        inputs: identity(run.root, name, &[text], &[]),
        evidence,
    })
}

/// A job with no answer that can be trusted.
fn refused(run: &Run<'_>, name: &'static str, file: &str, why: String) -> Result<Job, CheckError> {
    let evidence = run.dir.join(file);
    fs::write(&evidence, json!({ "refused": why }).to_string()).map_err(io)?;
    Ok(Job {
        name,
        inputs: identity(run.root, name, std::slice::from_ref(&why), &[]),
        outcome: Outcome::Invalid(why),
        skipped: false,
        evidence,
    })
}
