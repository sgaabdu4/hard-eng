use crate::covered::in_folder;
use crate::dart_format::resolved;
use crate::report::{CaseEnd, Ended, Location, Outcome};
use crate::work::{self, CheckError, io};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use url::Url;

pub(crate) mod together;

const KINDS: [&str; 10] = [
    "start",
    "allSuites",
    "suite",
    "debug",
    "group",
    "testStart",
    "print",
    "error",
    "testDone",
    "done",
];
const CUT: &str = "the report has no final done event, so the run did not finish";
const STATES_RETRY: u32 = 2;
const NO_RETRY_FIELD: &str =
    "a testDone event of protocol 0.1.2 does not say if the test was retried";
const ALL_HOOKS: [&str; 2] = ["(setUpAll)", "(tearDownAll)"];
pub(crate) const UNRESOLVED: &str =
    "has no resolved packages. Next step: run dart pub get or flutter pub get.";
pub const REPORT: &str = "dart-test.report.jsonl";
pub const LCOV: &str = "dart-test.lcov.info";
pub const LOG: &str = "dart-test.output.txt";

#[derive(Clone, Copy)]
pub enum Runner<'a> {
    Dart(&'a Path),
    Flutter(&'a Path),
}

pub struct Start<'a> {
    pub runner: Runner<'a>,
    pub package: &'a Path,
    pub out: &'a Path,
    /// The test files in the package, or none for all of them.
    pub files: &'a [String],
    pub workers: u64,
    pub coverage: bool,
    /// Flutter runs all files in one process, each one in an engine of its own. It writes no coverage then.
    pub together: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lines {
    Events,
    EventsAndText,
}

pub struct Ran {
    pub code: Option<i32>,
    pub report: Vec<u8>,
    pub lines: Lines,
    pub lcov: Option<Vec<u8>>,
}

pub fn uses_flutter(package: &Path) -> Result<bool, CheckError> {
    let file = package.join("pubspec.yaml");
    let unread = |why: String| {
        CheckError(format!(
            "{} cannot be read: {why}",
            crate::git::shown(&file)
        ))
    };
    let bytes = fs::read(&file).map_err(|error| unread(error.to_string()))?;
    let spec: Value = yaml_serde::from_slice(&bytes).map_err(|error| unread(error.to_string()))?;
    Ok(["dependencies", "dev_dependencies"].iter().any(|section| {
        ["flutter", "flutter_test"]
            .iter()
            .any(|name| spec[section][name]["sdk"] == "flutter")
    }))
}

fn joined(flag: &str, path: &Path) -> OsString {
    let mut argument = OsString::from(flag);
    argument.push(path);
    argument
}

fn command(start: &Start<'_>, report: &Path, lcov: &Path) -> Command {
    let (program, flutter) = match start.runner {
        Runner::Dart(program) => (program, false),
        Runner::Flutter(program) => (program, true),
    };
    let mut command = work::tool_command(program, start.package);
    command.envs(work::TEST_ENV).arg("--suppress-analytics");
    if let Some(cache) = std::env::var_os("PUB_CACHE") {
        command.env("PUB_CACHE", cache);
    }
    if flutter {
        command.args(["--no-version-check", "test", "--no-pub"]);
        command.arg("--machine");
        command.args(start.coverage.then_some("--coverage"));
        command.args(start.together.then_some(together::FLAG));
    } else {
        command.args(["test", "--reporter=expanded"]);
        command.arg(joined("--file-reporter=json:", report));
    }
    if start.coverage {
        command.arg("--branch-coverage");
        command.arg(joined("--coverage-path=", lcov));
    }
    command
        .arg(format!("--concurrency={}", start.workers))
        .args(start.files);
    command
}

fn read_if_written(path: &Path) -> Result<Option<Vec<u8>>, CheckError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io(error)),
    }
}

pub fn run(
    start: &Start<'_>,
    output: impl FnOnce(Command) -> std::io::Result<Output>,
) -> Result<Ran, CheckError> {
    if !resolved(start.package) {
        return Err(CheckError(format!(
            "{} {UNRESOLVED}",
            crate::git::shown(start.package)
        )));
    }
    let out = work::absolute(start.out)?;
    fs::create_dir_all(&out).map_err(io)?;
    let (report, lcov) = (out.join(REPORT), out.join(LCOV));
    for stale in [&report, &lcov] {
        if let Err(error) = fs::remove_file(stale)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(io(error));
        }
    }
    let done = output(command(start, &report, &lcov))
        .map_err(|error| CheckError(format!("dart test cannot start: {error}")))?;
    let lines = match start.runner {
        Runner::Dart(_) => Lines::Events,
        Runner::Flutter(_) => Lines::EventsAndText,
    };
    if lines == Lines::EventsAndText {
        fs::write(&report, &done.stdout).map_err(io)?;
    }
    let mut log = done.stdout;
    log.extend_from_slice(&done.stderr);
    fs::write(out.join(LOG), log).map_err(io)?;
    Ok(Ran {
        code: done.status.code(),
        report: read_if_written(&report)?.unwrap_or_default(),
        lines,
        lcov: read_if_written(&lcov)?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub file: String,
    pub line: Option<u32>,
    pub name: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Tally {
    pub passed: Vec<Case>,
    pub failed: Vec<Case>,
    pub skipped: Vec<Case>,
    pub errored: Vec<Case>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub tally: Tally,
    pub outcome: Outcome,
}

/// With coverage Dart sometimes loses the process of a test file before it starts. Seen in 3 of 45 runs of a small
/// package with four workers on a busy machine. The file did not run, so the report says nothing about it.
pub(crate) fn lost_a_process(report: &[u8]) -> bool {
    const LOST: [&str; 2] = [
        "Connection closed before full header was received",
        "Connection reset by peer",
    ];
    let is_lost = |line: &str| {
        line.contains(r#""error":"Failed to load "#)
            && line.contains("uri = http://127.0.0.1:")
            && LOST.iter().any(|words| line.contains(words))
    };
    std::str::from_utf8(report).is_ok_and(|text| text.lines().any(is_lost))
}

pub fn is_test_file(in_package: &str) -> bool {
    in_package.starts_with("test/") && in_package.ends_with("_test.dart")
}

/// Such a test fails on a busy machine, so nothing may run beside it.
pub(crate) fn measures_time(in_package: &str) -> bool {
    const FOLDERS: [&str; 4] = ["performance", "perf", "benchmark", "benchmarks"];
    const NAMES: [&str; 2] = ["performance_test.dart", "benchmark_test.dart"];
    let (folders, name) = in_package.rsplit_once('/').unwrap_or(("", in_package));
    folders.split('/').any(|part| FOLDERS.contains(&part))
        || NAMES.iter().any(|end| {
            name.strip_suffix(end)
                .is_some_and(|rest| rest.is_empty() || rest.ends_with('_'))
        })
}

pub fn read(
    root: &Path,
    folder: &str,
    report: (&[u8], Lines),
    code: Option<i32>,
    needed: &BTreeSet<String>,
) -> Report {
    read_beside(root, folder, report, code, (needed, &BTreeSet::new()))
}

/// As `read`, but nothing that the report says about the second files counts.
pub(crate) fn read_beside(
    root: &Path,
    folder: &str,
    report: (&[u8], Lines),
    code: Option<i32>,
    (needed, aside): (&BTreeSet<String>, &BTreeSet<String>),
) -> Report {
    let mut tally = Tally::default();
    let outcome = Run::parse(report.0, report.1)
        .and_then(|run| {
            let package = Package {
                dir: root.join(folder),
                folder,
            };
            judge(&run, &package, code, (needed, aside), &mut tally)
        })
        .unwrap_or_else(Outcome::Invalid);
    Report { tally, outcome }
}

#[derive(Deserialize)]
struct Suite {
    id: u64,
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    id: u64,
    #[serde(rename = "suiteID")]
    suite_id: u64,
    /// With the names of the groups around it.
    #[serde(default)]
    name: Option<String>,
    test_count: usize,
}

#[derive(Deserialize)]
struct Test {
    id: u64,
    name: String,
    #[serde(rename = "suiteID")]
    suite_id: u64,
    #[serde(rename = "groupIDs")]
    group_ids: Vec<u64>,
    url: Option<String>,
    line: Option<u32>,
    root_url: Option<String>,
    root_line: Option<u32>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Verdict {
    Success,
    Failure,
    Error,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Event {
    Start {
        #[serde(rename = "protocolVersion")]
        protocol: String,
    },
    AllSuites {
        count: usize,
    },
    Suite {
        suite: Suite,
    },
    Group {
        group: Group,
    },
    TestStart {
        test: Test,
    },
    Error {
        #[serde(rename = "testID")]
        id: u64,
        error: String,
        #[serde(rename = "isFailure")]
        failure: bool,
    },
    TestDone {
        #[serde(rename = "testID")]
        id: u64,
        result: Verdict,
        hidden: bool,
        skipped: bool,
        retried: Option<bool>,
    },
    Done {
        success: Option<bool>,
    },
    Debug {},
    Print {
        #[serde(rename = "testID")]
        id: u64,
        message: String,
    },
}

struct End {
    result: Verdict,
    hidden: bool,
    skipped: bool,
    retried: bool,
}

struct Entry {
    test: Test,
    end: Option<End>,
    error: Option<String>,
    late: Option<Verdict>,
    again: bool,
    /// For each exception that Flutter printed, whether it is a failed `expect`.
    printed: Vec<bool>,
}

/// A failed `expect` of a widget test ends in the report as an error like any other. Only the printed text tells them apart.
fn printed_exception(line: &str) -> Option<bool> {
    let (kind, _) = line
        .strip_prefix("The following ")?
        .split_once(" was thrown")?;
    Some(kind.strip_suffix(" object").unwrap_or(kind) == "TestFailure")
}

#[derive(Default)]
struct Run {
    protocol: Option<u32>,
    suites: BTreeMap<u64, String>,
    announced: Option<usize>,
    groups: BTreeMap<u64, Group>,
    tests: BTreeMap<u64, Entry>,
    done: Option<Option<bool>>,
}

fn event(line: &str, lines: Lines) -> Result<Option<Event>, String> {
    let value = serde_json::from_str::<Value>(line).unwrap_or_default();
    let Some(kind) = value
        .get("type")
        .and_then(Value::as_str)
        .filter(|_| value.get("time").is_some_and(Value::is_u64))
    else {
        return match lines {
            Lines::Events => Err("is not an event".into()),
            Lines::EventsAndText => Ok(None),
        };
    };
    if !KINDS.contains(&kind) {
        return Err(format!("has an unknown event type {kind}"));
    }
    let kind = kind.to_owned();
    serde_json::from_value(value)
        .map(Some)
        .map_err(|error| format!("holds a {kind} event that cannot be read: {error}"))
}

impl Run {
    fn parse(report: &[u8], lines: Lines) -> Result<Run, String> {
        let text = std::str::from_utf8(report).map_err(|_| "the report is not UTF-8 text")?;
        let mut run = Run::default();
        for (number, line) in (1..).zip(text.lines()) {
            match event(line, lines) {
                Ok(Some(event)) => run.take(event)?,
                Ok(None) => {}
                Err(_) if run.protocol.is_none() => break,
                Err(_)
                    if run.done.is_none()
                        && !text.ends_with('\n')
                        && number == text.lines().count() =>
                {
                    break;
                }
                Err(why) => return Err(format!("line {number} of the report {why}: {line}")),
            }
        }
        if run.protocol.is_none() {
            return Err("the report holds no start event".into());
        }
        let open = run.tests.values().find(|entry| entry.end.is_none());
        let open = open.map(|entry| format!("{} has no result", entry.test.name));
        match (run.done, open) {
            (None, Some(open)) => Err(format!("{CUT}; {open}")),
            (None, None) => Err(CUT.into()),
            (Some(_), Some(open)) => Err(open),
            (Some(_), None) => Ok(run),
        }
    }

    fn take(&mut self, event: Event) -> Result<(), String> {
        if self.done.is_some() {
            return Err("the report holds an event after the done event".into());
        }
        if self.protocol.is_some() == matches!(event, Event::Start { .. }) {
            return Err("the report does not hold one start event, first".into());
        }
        match event {
            Event::Start { protocol } => {
                let patch = protocol
                    .strip_prefix("0.1.")
                    .and_then(|patch| patch.parse().ok());
                let unknown = || format!("protocol version {protocol} is not supported");
                self.protocol = Some(patch.ok_or_else(unknown)?);
            }
            Event::AllSuites { count } => self.announced = Some(count),
            Event::Suite { suite } => {
                if self.suites.insert(suite.id, suite.path).is_some() {
                    return Err(format!("suite {} is listed twice", suite.id));
                }
            }
            Event::Group { group } => {
                let id = group.id;
                if self.groups.insert(id, group).is_some() {
                    return Err(format!("group {id} is listed twice"));
                }
            }
            Event::TestStart { test } => {
                if !self.suites.contains_key(&test.suite_id) {
                    return Err(format!(
                        "a test names suite {}, which the report does not list",
                        test.suite_id
                    ));
                }
                if let Some(group) = test
                    .group_ids
                    .iter()
                    .find(|id| !self.groups.contains_key(id))
                {
                    return Err(format!(
                        "{} names group {group}, which the report does not list",
                        test.name
                    ));
                }
                let id = test.id;
                let entry = Entry {
                    test,
                    end: None,
                    error: None,
                    late: None,
                    again: false,
                    printed: Vec::new(),
                };
                if self.tests.insert(id, entry).is_some() {
                    return Err(format!("test {id} starts twice"));
                }
            }
            Event::Error { id, error, failure } => {
                let entry = self.entry(id)?;
                if entry.end.is_some() && entry.late != Some(Verdict::Error) {
                    entry.late = Some(if failure {
                        Verdict::Failure
                    } else {
                        Verdict::Error
                    });
                }
                entry.error.get_or_insert(error);
            }
            Event::TestDone {
                id,
                result,
                hidden,
                skipped,
                retried,
            } => {
                let states_retry = self.protocol >= Some(STATES_RETRY);
                let entry = self.entry(id)?;
                let retried = if states_retry {
                    retried.ok_or(NO_RETRY_FIELD)?
                } else {
                    entry.again
                };
                let is_hook = ALL_HOOKS.iter().any(|hook| entry.test.name.ends_with(hook));
                let end = End {
                    result,
                    hidden: hidden || !states_retry && retried && is_hook,
                    skipped,
                    retried,
                };
                if entry.end.replace(end).is_some() {
                    return Err(format!("{} has two results", entry.test.name));
                }
            }
            Event::Done { success } => self.done = Some(success),
            Event::Print { id, message } => {
                let entry = self.entry(id)?;
                entry.again |= entry.error.is_some()
                    && message.strip_prefix("Retry: ") == Some(entry.test.name.as_str());
                entry
                    .printed
                    .extend(message.lines().filter_map(printed_exception));
            }
            Event::Debug {} => {}
        }
        Ok(())
    }

    fn entry(&mut self, id: u64) -> Result<&mut Entry, String> {
        self.tests
            .get_mut(&id)
            .ok_or_else(|| format!("an event names test {id}, which did not start"))
    }
}

/// Each test of the report with the titles of its groups, and how it ended.
pub(crate) fn ended(report: &[u8], lines: Lines) -> Result<Vec<Ended>, String> {
    let run = Run::parse(report, lines)?;
    let mut cases = Vec::new();
    for entry in run.tests.values() {
        let Some(end) = &entry.end else { continue };
        let kind = |name: &str| CaseEnd::Failed(Some(name.to_owned()));
        let end = match entry.late.unwrap_or(end.result) {
            Verdict::Success if end.hidden => continue,
            Verdict::Success if end.skipped => CaseEnd::Skipped,
            Verdict::Success => CaseEnd::Passed,
            Verdict::Failure => kind("AssertionError"),
            Verdict::Error => {
                let is_late = |error: &String| error.starts_with("TimeoutException");
                if entry.error.as_ref().is_some_and(is_late) {
                    kind("TimeoutError")
                } else if !entry.printed.is_empty() && entry.printed.iter().all(|check| *check) {
                    kind("AssertionError")
                } else {
                    CaseEnd::Failed(None)
                }
            }
        };
        let mut around = "";
        let mut groups = Vec::new();
        let named = entry.test.group_ids.iter();
        for name in named.filter_map(|id| run.groups.get(id)?.name.as_deref()) {
            if !name.is_empty() {
                groups.push(own_part(name, around).to_owned());
                around = name;
            }
        }
        cases.push(Ended {
            file: None,
            groups,
            suite: String::new(),
            said: None,
            name: own_part(&entry.test.name, around).to_owned(),
            line: entry.test.line,
            end,
        });
    }
    Ok(cases)
}

/// The name of a test or a group starts with the one of the group around it.
fn own_part<'a>(name: &'a str, around: &str) -> &'a str {
    let rest = name.strip_prefix(around).unwrap_or(name);
    rest.strip_prefix(' ')
        .filter(|_| !around.is_empty())
        .unwrap_or(rest)
}

struct Package<'a> {
    dir: PathBuf,
    folder: &'a str,
}

impl Package<'_> {
    fn project(&self, path: &Path) -> Option<String> {
        let inside = path.strip_prefix(&self.dir).ok()?.to_str()?;
        Some(in_folder(self.folder, inside))
    }

    fn suite(&self, path: &str) -> Result<String, String> {
        if path.starts_with('/') {
            self.project(Path::new(path))
                .ok_or_else(|| format!("the test file {path} is outside the package"))
        } else {
            Ok(in_folder(
                self.folder,
                path.strip_prefix("./").unwrap_or(path),
            ))
        }
    }

    fn url(&self, url: Option<&str>) -> Option<String> {
        self.project(&Url::parse(url?).ok()?.to_file_path().ok()?)
    }

    fn case(&self, test: &Test, suite: &str) -> Case {
        let (file, line) = self
            .url(test.url.as_deref())
            .map(|file| (file, test.line))
            .or_else(|| {
                self.url(test.root_url.as_deref())
                    .map(|file| (file, test.root_line))
            })
            .unwrap_or_else(|| (suite.to_owned(), None));
        Case {
            file,
            line,
            name: test.name.clone(),
        }
    }
}

fn judge(
    run: &Run,
    package: &Package<'_>,
    code: Option<i32>,
    (needed, aside): (&BTreeSet<String>, &BTreeSet<String>),
    tally: &mut Tally,
) -> Result<Outcome, String> {
    let mut suites = BTreeMap::new();
    for (id, path) in &run.suites {
        suites.insert(*id, package.suite(path)?);
    }
    let mut unloaded = None;
    let mut fails_aside = false;
    let mut disagreed = None;
    let mut seen = BTreeSet::new();
    let mut ran: BTreeMap<u64, usize> = BTreeMap::new();
    let mut findings = Vec::new();
    for entry in run.tests.values() {
        let (Some(end), Some(suite)) = (&entry.end, suites.get(&entry.test.suite_id)) else {
            continue;
        };
        let verdict = entry.late.unwrap_or(end.result);
        if aside.contains(suite) {
            fails_aside |= verdict != Verdict::Success;
            continue;
        }
        let case = package.case(&entry.test, suite);
        let error = entry.error.as_deref();
        if entry.test.group_ids.is_empty()
            && entry.test.url.is_none()
            && verdict != Verdict::Success
        {
            let first: Vec<&str> = error.unwrap_or_default().lines().take(2).collect();
            unloaded
                .get_or_insert_with(|| format!("{suite} cannot be loaded: {}", first.join(" ")));
        }
        let (list, word) = match verdict {
            Verdict::Failure => (&mut tally.failed, Some("failed")),
            Verdict::Error => (&mut tally.errored, Some("errored")),
            Verdict::Success if end.skipped => (&mut tally.skipped, Some("skipped")),
            Verdict::Success => {
                if error.is_some() && !end.retried {
                    disagreed.get_or_insert_with(|| {
                        format!(
                            "{} has an error and a success result, and the report shows no retry",
                            case.name
                        )
                    });
                }
                if end.hidden {
                    continue;
                }
                (&mut tally.passed, None)
            }
        };
        if let Some(word) = word {
            findings.push(Location {
                file: case.file.clone(),
                line: case.line,
                rule: Some(format!("test {word}: {}", case.name)),
                message: error.map(str::to_owned),
            });
        }
        for group in &entry.test.group_ids {
            *ran.entry(*group).or_default() += 1;
        }
        seen.insert(suite.clone());
        list.push(case);
    }
    if let Some(why) = unloaded {
        return Err(why);
    }
    let Some(Some(success)) = run.done else {
        return Err("the test runner closed before all tests finished".into());
    };
    if run.announced != Some(run.suites.len()) {
        return Err(format!(
            "the report says {} suites and lists {}",
            run.announced.unwrap_or_default(),
            run.suites.len()
        ));
    }
    if let Some(why) = disagreed {
        return Err(why);
    }
    let broken = !tally.failed.is_empty() || !tally.errored.is_empty();
    if success && (broken || fails_aside) {
        return Err("the done event says success and a test failed".into());
    }
    if !success && !broken && !fails_aside {
        return Err("the done event says the run failed and no test failed".into());
    }
    if tally.passed.is_empty() && tally.skipped.is_empty() && !broken {
        return Err("the report holds no test".into());
    }
    if let Some(file) = needed.iter().find(|file| !seen.contains(*file)) {
        return Err(format!("{file} has no test case in the report"));
    }
    if !broken {
        let is_judged = |group: &&Group| {
            let suite = suites.get(&group.suite_id);
            suite.is_none_or(|suite| !aside.contains(suite))
        };
        for group in run.groups.values().filter(is_judged) {
            let got = ran.get(&group.id).copied().unwrap_or_default();
            if got != group.test_count {
                let suite = suites
                    .get(&group.suite_id)
                    .map_or("a suite", String::as_str);
                return Err(format!(
                    "{suite} lists {} tests in one group and the report has {got}",
                    group.test_count
                ));
            }
        }
    }
    let Some(code) = code else {
        return Err("the test run ended with no exit code".into());
    };
    if !findings.is_empty() {
        return Ok(Outcome::Findings {
            count: findings.len(),
            locations: findings,
        });
    }
    if code != 0 && !fails_aside {
        return Err(format!(
            "the test run exited with code {code} and the report shows no finding"
        ));
    }
    Ok(Outcome::Pass)
}
