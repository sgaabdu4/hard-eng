use crate::booking;
use crate::git::{Added, Change};
use crate::jobs;
use crate::owed::Why;
use crate::packages::{self, Advisory, Lock, Package, Scanner, Stored};
use crate::report::{self, Format, JsonPlaces, JsonSpec, JsonType, Outcome};
use crate::secrets;
use crate::store::{Lookup, Store};
use crate::tools::{self, sha256_hex};
use crate::work::{self, CheckError, Job, has_modules_folder, identity, io};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Error;
use std::path::{Path, PathBuf};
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
    pub(crate) added: &'a Added,
    pub(crate) changes: &'a [Change],
    pub(crate) store: Option<&'a Store>,
    /// The key of the record of the secrets job, when it can be named.
    pub(crate) key: Option<String>,
    pub(crate) expected: &'a [jobs::Expected],
    pub(crate) options: &'a crate::check::Options,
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

struct Owed {
    why: Why,
    said: String,
    command: String,
}

pub(crate) fn has_new_text(changes: &[Change]) -> bool {
    changes.iter().any(|change| !change.deleted)
}

pub(crate) fn has_package_file(changes: &[Change]) -> bool {
    changes.iter().any(|change| {
        let path = change.path.as_str();
        LOCKS.contains(&path)
            || (path.rsplit('/').next() == Some("package.json") && !has_modules_folder(path))
    })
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
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("HARD_ENG_TEST_SCANNERS") {
        let program = PathBuf::from(dir).join(name);
        return program
            .is_file()
            .then_some(program)
            .ok_or_else(|| format!("{name} is not installed"));
    }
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
    tools::binary_path(&lock, name, platform, &data).map_err(failed)
}

fn scanner(name: &str) -> Result<PathBuf, Owed> {
    program(name).map_err(|said| Owed {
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

pub(crate) fn run(run: &Run<'_>) -> Result<Vec<Answer>, CheckError> {
    let mut answers = Vec::new();
    let is_expected = |name: &str| run.expected.iter().any(|item| item.job == name);
    for (name, start) in [
        (jobs::SECRETS, secrets_job as fn(&Run<'_>) -> _),
        (jobs::PACKAGES, packages_job),
    ] {
        if !is_expected(name) {
            continue;
        }
        let answer: Result<Result<Answer, Owed>, CheckError> = start(run);
        answers.push(answer?.unwrap_or_else(|owed| Answer::Owed {
            name,
            why: owed.why,
            said: owed.said,
            command: owed.command,
        }));
    }
    Ok(answers)
}

fn secrets_job(run: &Run<'_>) -> Result<Result<Answer, Owed>, CheckError> {
    let name = jobs::SECRETS;
    if let (Some(store), Some(key)) = (run.store, &run.key)
        && let Lookup::Report(report) = store.lookup(key)
    {
        let job = placed(run, name, SECRETS_REPORT, &report)?;
        if !matches!(job.outcome, Outcome::Invalid(_)) {
            let (hit, note) = (true, None);
            return Ok(Ok(Answer::Done { job, hit, note }));
        }
    }
    let program = match scanner(SECRETS_TOOL) {
        Ok(program) => program,
        Err(owed) => return Ok(Err(owed)),
    };
    let stopped = RefCell::new(None);
    let (outcome, files) = booking::run(run.root, name, BTreeSet::<&str>::new(), |lease| {
        Ok(secrets::scan_by(run.root, run.added, |folder, args| {
            let mut command = work::tool_command(&program, folder);
            command.args(args);
            let done = lease
                .output(command)
                .map_err(|error| not_run(&stopped, SECRETS_TOOL, error))?;
            Ok(done.status.code())
        }))
    })?;
    if let Some(error) = stopped.into_inner() {
        return Err(error);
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
            placed(run, name, SECRETS_REPORT, report.as_bytes())?
        }
    };
    Ok(Ok(Answer::Done { job, hit, note }))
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
    let refuse = |why: String| {
        let job = refused(run, jobs::PACKAGES, PACKAGES_REPORT, why)?;
        let (hit, note) = (true, None);
        Ok(Ok(Answer::Done { job, hit, note }))
    };
    let known = |text: &str| packages::lock(run.root, text);
    let (text, head) = match packages::head_lock(run.root) {
        Ok(None) => (String::new(), Lock::default()),
        Ok(Some(text)) => match known(&text) {
            Ok(lock) => (text, lock),
            Err(why) => return refuse(why),
        },
        Err(why) => return refuse(why),
    };
    let base_text = if run.changes.iter().any(|change| change.path == LOCK) {
        match packages::base_lock(run.root, run.base) {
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
    let mut hit = true;
    if !head.published.is_empty() {
        let list = match list_state() {
            Stored::Fresh(list) => list,
            Stored::Old => {
                let said = "the list of known faults is older than 24 hours";
                return Ok(Err(refresh_owed(run, Why::OldList, said.into())));
            }
            Stored::None => {
                let said = "there is no list of known faults on this machine";
                return Ok(Err(refresh_owed(run, Why::NoList, said.into())));
            }
        };
        let [after, before] = match faults(run, &list, [(&text, &head), (&base_text, &base)])? {
            Ok(Faults { found, started }) => {
                hit = !started;
                found
            }
            Err(Unread::Owed(owed)) => return Ok(Err(owed)),
            Err(Unread::Refused(why)) => return refuse(why),
        };
        judged.faults(&after, &before);
        let unknown = match judged.young(run, (&head, &after), (&base, &before)) {
            Ok(unknown) => unknown,
            Err(why) => return refuse(why),
        };
        if judged.found.is_empty() && !unknown.is_empty() {
            let said = format!(
                "the release time of {} new packages is not known here, the first is {}",
                unknown.len(),
                unknown.first().map_or("", String::as_str)
            );
            return Ok(Err(refresh_owed(run, Why::NoReleaseTime, said)));
        }
    }
    for (name, source) in head.other.difference(&base.other) {
        judged.found.insert((
            format!("{name}@{source}"),
            format!("{name}@{source} is not from a package registry, so no fault list covers it"),
        ));
    }
    let findings: Vec<Value> = judged
        .found
        .iter()
        .map(|(id, rule)| json!({ "file": LOCK, "line": line_of(&text, id), "rule": rule }))
        .collect();
    let report = json!({
        "packages": head.published.len(),
        "old": judged.old.len(),
        "old_faults": judged.old,
        "findings": findings,
    });
    let job = placed(
        run,
        jobs::PACKAGES,
        PACKAGES_REPORT,
        report.to_string().as_bytes(),
    )?;
    let note = (!judged.old.is_empty()).then(|| {
        let word = if judged.old.len() == 1 {
            "fault"
        } else {
            "faults"
        };
        format!(
            "{}: {} old {word} in packages that the base has too, listed in {PACKAGES_REPORT}",
            jobs::PACKAGES,
            judged.old.len()
        )
    });
    Ok(Ok(Answer::Done { job, hit, note }))
}

fn refresh_owed(run: &Run<'_>, why: Why, said: String) -> Owed {
    let word = |path: &Path| crate::git::shell_word(path);
    let mut command = format!(
        "hard-eng packages refresh --base {}",
        word(Path::new(&run.base))
    );
    if run.options.root != Path::new(".") {
        command.push_str(&format!(" --root {}", word(&run.options.root)));
    }
    Owed { why, said, command }
}

struct Faults {
    found: [Vec<Advisory>; 2],
    started: bool,
}

enum Unread {
    Owed(Owed),
    Refused(String),
}

/// The known faults of the packages in each lock, from the store or from the scanner.
fn faults(
    run: &Run<'_>,
    list: &str,
    locks: [(&String, &Lock); 2],
) -> Result<Result<Faults, Unread>, CheckError> {
    let mut found = BTreeMap::new();
    let mut open = BTreeMap::new();
    for (text, lock) in locks {
        let key = answer_key(list, text);
        if lock.published.is_empty() {
            found.insert(text, Vec::new());
        } else if let Some(answer) = answered(run.store, &key) {
            found.insert(text, answer);
        } else {
            open.insert(text, (lock, key));
        }
    }
    let started = !open.is_empty();
    if started {
        let program = match scanner(PACKAGES_TOOL) {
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
        let scans = booking::run(run.root, jobs::PACKAGES, BTreeSet::<&str>::new(), |lease| {
            Ok(open
                .into_iter()
                .map(|(text, (lock, key))| {
                    let start = |command| {
                        lease
                            .output(command)
                            .map_err(|error| not_run(&stopped, PACKAGES_TOOL, error))
                    };
                    Ok((text, key, scanner.faults(text, lock, start)?))
                })
                .collect::<Result<Vec<_>, String>>())
        })?;
        if let Some(error) = stopped.into_inner() {
            return Err(error);
        }
        if packages::stored(&folder, SystemTime::now()) != Stored::Fresh(list.to_owned()) {
            let why = "the list of known faults changed during the run. Next step: run the same command again.";
            return Ok(Err(Unread::Refused(why.into())));
        }
        let scans = match scans {
            Ok(scans) => scans,
            Err(why) => return Ok(Err(Unread::Refused(why))),
        };
        for (text, key, answer) in scans {
            if let (Some(store), Ok(report)) = (run.store, serde_json::to_vec(&answer)) {
                let _ = store.save_report(&key, &report);
            }
            found.insert(text, answer);
        }
    }
    let found = locks.map(|(text, _)| found.get(text).cloned().unwrap_or_default());
    Ok(Ok(Faults { found, started }))
}

#[derive(Default)]
struct Judged {
    /// The package and what is wrong with it.
    found: BTreeSet<(String, String)>,
    old: BTreeSet<String>,
}

type Known<'a> = (&'a Lock, &'a [Advisory]);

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

    /// Gives the new packages whose release time is not stored.
    fn young(
        &mut self,
        run: &Run<'_>,
        (head, after): Known<'_>,
        (base, before): Known<'_>,
    ) -> Result<Vec<String>, String> {
        let added: Vec<&Package> = head.published.difference(&base.published).collect();
        let mut unknown = Vec::new();
        if added.is_empty() {
            return Ok(unknown);
        }
        let list = list_folder()?;
        let age = packages::setting(run.root)?;
        let fixes = packages::fixed(base, before, head, after);
        for package in added {
            let id = format!("{}@{}", package.name, package.version);
            let Some(published) = release_time(&list, package) else {
                unknown.push(id);
                continue;
            };
            let required = packages::required(age.as_ref(), package);
            let now = SystemTime::now();
            if let Some(young) = packages::judge_age(package, &published, required, now)?
                && !fixes.contains(&(package.name.clone(), package.version.clone()))
            {
                self.found.insert((id, young.to_string()));
            }
        }
        Ok(unknown)
    }
}

/// One file for each package, because a release time never changes.
fn release_file(list: &Path, package: &Package) -> PathBuf {
    let Package {
        name,
        version,
        integrity,
    } = package;
    let id = format!("{name}\n{version}\n{integrity}");
    list.join("releases").join(sha256_hex(id.as_bytes()))
}

pub(crate) fn release_time(list: &Path, package: &Package) -> Option<String> {
    fs::read_to_string(release_file(list, package)).ok()
}

pub(crate) fn keep_release_time(list: &Path, package: &Package, time: &str) -> Result<(), String> {
    Store::save_stats(&release_file(list, package), time.as_bytes())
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
