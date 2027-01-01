//! `deno-test` runs the tests of the code that Deno runs, and `deno-lines-covered` asks that a test reaches each new line of it.

use super::deno::{self, Unit, View, faults_of, no_answer, wrong_lock};
use super::python_code::moved;
use super::python_tests::Verified;
use super::{Told, answer_of, some};
use crate::booking::{self, Booking};
use crate::git::{self, Added};
use crate::graph::{join, shown};
use crate::jobs;
use crate::plain;
use crate::private::PrivateFolder;
use crate::regression_run::{Seen, Stop};
use crate::report::{self, CaseEnd, Ended, LcovError, Location};
use crate::supply;
use crate::test_rules::statement_lines;
use crate::tsc;
use crate::work::{self, CheckError, Loaded, io};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The rights of a test. A project that names some in its task `test` gets no others.
const RIGHTS: [&str; 6] = [
    "--allow-",
    "--deny-",
    "--env-file",
    "--permission-set",
    "--unstable",
    "-P",
];
const SHORT_RIGHTS: [&str; 7] = ["-A", "-E", "-N", "-R", "-S", "-W", "-I"];

struct Project {
    unit: Unit,
    tests: Vec<String>,
    /// A test file of the base, when the folder has code and no test any more.
    lost: Option<String>,
}

fn projects(loaded: &Loaded) -> Vec<Project> {
    let view = View {
        listed: loaded
            .listed
            .iter()
            .filter(|path| git::is_project_file(&loaded.root, path))
            .cloned()
            .collect(),
        read: &|path| git::read_project_file(&loaded.root, path),
    };
    let is_reached = |unit: &Unit| {
        loaded.changes.iter().any(|change| {
            let is_gone = change.deleted && deno::is_input(&loaded.root, &change.path);
            is_gone
                || unit.reads(&change.path)
                || !change.path.ends_with(".md")
                    && !unit.folder.is_empty()
                    && Path::new(&change.path).starts_with(&unit.folder)
        })
    };
    let project = |unit: Unit| {
        let tests: Vec<String> = unit
            .files
            .iter()
            .filter(|path| deno::is_test(path))
            .cloned()
            .collect();
        let is_lost = |path: &&String| {
            deno::is_test(path)
                && deno::owner_in(&loaded.root, path).as_ref() == Some(&unit.folder)
                && !loaded.listed.contains(*path)
        };
        let lost = tests
            .is_empty()
            .then(|| loaded.base_files.iter().find(is_lost).cloned());
        Project {
            lost: lost.flatten(),
            tests,
            unit,
        }
    };
    let units = view.units().into_iter();
    units.filter(is_reached).map(project).collect()
}

fn holds_test(loaded: &Loaded, path: &str) -> bool {
    loaded.text(path).unwrap_or_default().contains("Deno.test(")
}

fn changed_code(loaded: &Loaded) -> Vec<String> {
    let left = loaded.changes.iter().filter(|change| !change.deleted);
    let paths = left.map(|change| &change.path).filter(|path| {
        let bytes = || git::read_project_file(&loaded.root, path).unwrap_or_default();
        deno::is_of_deno(&loaded.root, path)
            && !deno::is_test(path)
            && !holds_test(loaded, path)
            && git::is_project_file(&loaded.root, path)
            && !super::is_generated(&loaded.root, path)
            && statement_lines(path, &bytes()) > 0
    });
    paths.cloned().collect()
}

/// The jobs of `verify` that this change needs.
pub(super) fn wanted(loaded: &Loaded) -> Vec<&'static str> {
    let is_one = |change: &git::Change| deno::is_input(&loaded.root, &change.path);
    if !loaded.changes.iter().any(is_one) {
        return Vec::new();
    }
    let has_tests = projects(loaded)
        .iter()
        .any(|one| !one.tests.is_empty() || one.lost.is_some());
    let all = [
        (jobs::DENO_TEST, has_tests),
        (jobs::DENO_COVERED, !changed_code(loaded).is_empty()),
    ];
    let needed = all.into_iter().filter(|(_, needed)| *needed);
    needed.map(|(job, _)| job).collect()
}

/// The rights that the settings of the project give its tests, or all rights when they name none.
fn rights(settings: Option<&str>) -> Vec<String> {
    let held = settings.and_then(|text| plain::object(text).ok());
    let held = held.map(Value::Object).unwrap_or_default();
    let task = &held["tasks"]["test"];
    let task = task.as_str().or_else(|| task["command"].as_str());
    let words = task.and_then(|task| task.trim().strip_prefix("deno test"));
    let is_right = |word: &&str| {
        SHORT_RIGHTS.contains(word) || RIGHTS.iter().any(|start| word.starts_with(start))
    };
    let named: Vec<String> = words
        .into_iter()
        .flat_map(str::split_whitespace)
        .filter(is_right)
        .map(str::to_owned)
        .collect();
    if !named.is_empty() {
        return named;
    }
    let has_own =
        !held["test"]["permissions"].is_null() || !held["permissions"]["default"].is_null();
    vec![if has_own { "-P" } else { "-A" }.to_owned()]
}

fn start_of(text: &str) -> &str {
    let mut lines = text.lines().map(str::trim);
    lines.find(|line| !line.is_empty()).unwrap_or(text)
}

fn command(root: &Path, program: &Path, unit: &Unit) -> Command {
    let mut command = deno::command(program, &root.join(&unit.folder));
    command.envs(work::TEST_ENV);
    // The packages of another program above are none of this code.
    if !unit.has_own_packages() || !root.join(&unit.folder).join("package.json").is_file() {
        command.env("DENO_NO_PACKAGE_JSON", "1");
    }
    command
}

/// One test file of Deno in `place`, a checkout of `commit`, started from the folder of its settings with the rights
/// that they give. `root` is the project on the disk.
pub(crate) fn replay(
    root: &Path,
    place: &Path,
    commit: &str,
    file: &str,
    lease: &Booking<'_>,
) -> Result<Seen, CheckError> {
    let program = match supply::installed(deno::TOOL) {
        Ok(program) => program,
        Err(said) => {
            let next = format!("Next step: run hard-eng tools install {}", deno::TOOL);
            return Ok(Err(Stop::NotRun(format!("{said}. {next}"))));
        }
    };
    let mut listed: BTreeSet<String> = git::files_at(root, commit, ".")?.into_iter().collect();
    listed.insert(file.to_owned());
    let laid = deno::settings_files(root, file);
    listed.extend(laid.into_iter().filter(|path| place.join(path).is_file()));
    let read = |path: &str| git::read_project_file(place, path);
    let view = View {
        listed,
        read: &read,
    };
    let units = view.units();
    let Some(unit) = units
        .iter()
        .find(|unit| unit.files.iter().any(|one| one == file))
    else {
        return Ok(Err(Stop::NotRun(format!(
            "the commit {commit} holds no deno.json above {file}, so Deno cannot run it there"
        ))));
    };
    let settings = unit.settings.as_ref().and_then(|path| {
        fs::read(root.join(path))
            .ok()
            .or_else(|| read(path))
            .and_then(|bytes| String::from_utf8(bytes).ok())
    });
    let out = work::TempFolder::create("hard-eng-replay")?;
    let junit = out.path().join("junit.xml");
    let mut flag = OsString::from("--junit-path=");
    flag.push(&junit);
    started(unit, |unit| {
        let mut command = command(place, &program, unit);
        command
            .args(["test", "--no-check"])
            .args(rights(settings.as_deref()))
            .args(unit.flags(place))
            .arg(&flag)
            .args(unit.inside(&[file.to_owned()]));
        lease.output(command).map_err(io)
    })?;
    let Ok(text) = fs::read_to_string(&junit) else {
        return Ok(Err(Stop::NoReport));
    };
    let Ok(cases) = report::junit_ended(&text) else {
        return Ok(Err(Stop::NoReport));
    };
    Ok(Ok(cases.into_iter().map(ended).collect()))
}

/// The output of a run of Deno's tests, started once more with no lock when the lock names other packages than the code
/// asks for: `deno-types` tells that fault of the lock file.
fn started(
    unit: &Unit,
    start: impl Fn(&Unit) -> Result<Output, CheckError>,
) -> Result<Output, CheckError> {
    let output = start(unit)?;
    if wrong_lock(unit, &deno::text_of(&output)).is_some() {
        return start(&unit.unlocked());
    }
    Ok(output)
}

/// Deno names no kind of failure, so only its message tells a failed assertion from an error before the check.
fn ended(mut case: Ended) -> Ended {
    if let CaseEnd::Failed(_) = case.end {
        let said = case.said.as_deref().unwrap_or_default();
        let is_check = said.starts_with("Uncaught AssertionError");
        case.end = CaseEnd::Failed(is_check.then(|| "AssertionError".to_owned()));
    }
    case
}

struct Verify<'a> {
    loaded: &'a Loaded,
    dir: &'a Path,
    program: PathBuf,
}

impl Verify<'_> {
    fn command(&self, unit: &Unit) -> Command {
        command(&self.loaded.root, &self.program, unit)
    }

    /// The findings, and the cover when a test ran.
    fn run(
        &self,
        project: &Project,
        number: usize,
        lease: &Booking<'_>,
    ) -> Result<(Told, Option<Vec<u8>>), CheckError> {
        let (root, unit) = (&self.loaded.root, &project.unit);
        let dir = self.dir.join(format!("deno-test-{number}"));
        if dir.is_dir() {
            fs::remove_dir_all(&dir).map_err(io)?;
        }
        fs::create_dir_all(&dir).map_err(io)?;
        // One file for each program that ran, and nobody reads them after this run.
        let raw = PrivateFolder::create(&git::temp_dir(), "hard-eng-cover").map_err(io)?;
        let (junit, cover) = (dir.join("junit.xml"), raw.path().join("cover"));
        let flag = |name: &str, path: &Path| {
            let mut flag = OsString::from(name);
            flag.push(path);
            flag
        };
        let settings = unit
            .settings
            .as_ref()
            .and_then(|path| self.loaded.text(path));
        let start = |unit: &Unit| {
            let mut command = self.command(unit);
            command
                .args(["test", "--no-check"])
                .args(rights(settings.as_deref()))
                .args(unit.flags(root))
                .arg(flag("--junit-path=", &junit))
                .arg(flag("--coverage=", &cover))
                .arg("--coverage-raw-data-only")
                .args(unit.inside(&project.tests));
            lease.output(command).map_err(io)
        };
        let output = started(unit, start)?;
        let said = deno::text_of(&output);
        fs::write(dir.join("output.txt"), &said).map_err(io)?;
        let mut told = Told::default();
        let report = fs::read_to_string(&junit).unwrap_or_default();
        let cases = if report.contains("<testcase") {
            match report::junit_ended(&report) {
                Ok(cases) => cases,
                Err(why) => {
                    return Ok((Told::fault(format!("the report of deno test: {why}")), None));
                }
            }
        } else {
            Vec::new()
        };
        let mut ran = BTreeSet::new();
        for case in cases {
            let name = case.suite.trim_start_matches("./");
            let file = join(&unit.folder, name);
            ran.insert(file.clone());
            let (rule, message) = match case.end {
                CaseEnd::Passed => continue,
                CaseEnd::Skipped => ("test-skipped", format!("{} is switched off", case.name)),
                CaseEnd::Failed(_) => (
                    "test-failed",
                    format!(
                        "{}: {}",
                        case.name,
                        start_of(&case.said.unwrap_or_default())
                    ),
                ),
            };
            let place = Location {
                file,
                line: case.line,
                rule: Some(rule.to_owned()),
                message: Some(message),
            };
            if rule == "test-failed" || self.is_changed(&place.file) {
                told.findings.push(place);
            } else {
                told.old.push(place);
            }
        }
        let has_failed = told
            .findings
            .iter()
            .any(|one| one.rule.as_deref() == Some("test-failed"));
        if !output.status.success() && !has_failed {
            let found = faults_of(root, &said);
            if found.is_empty() && !said.contains("No test modules found") {
                return Ok((Told::fault(no_answer(unit, &said)), None));
            }
            told.findings.extend(found);
        }
        if told.findings.is_empty() {
            for file in project.tests.iter().filter(|file| !ran.contains(*file)) {
                let place = Location {
                    file: file.clone(),
                    line: None,
                    rule: Some("test-not-run".to_owned()),
                    message: Some("Deno ran no test of this file".to_owned()),
                };
                if self.is_changed(file) {
                    told.findings.push(place);
                } else {
                    told.old.push(place);
                }
            }
        }
        let cover = match self.cover(&cover, lease)? {
            Ok(cover) => cover,
            Err(why) => {
                told.fault = told.fault.or(Some(why));
                None
            }
        };
        Ok((told, cover))
    }

    fn is_changed(&self, file: &str) -> bool {
        self.loaded.changes.iter().any(|change| change.path == file)
    }

    /// Deno names only files below the folder where it starts, and a test can import code from anywhere in the project.
    fn cover(
        &self,
        cover: &Path,
        lease: &Booking<'_>,
    ) -> Result<Result<Option<Vec<u8>>, String>, CheckError> {
        if !cover.is_dir() {
            return Ok(Ok(None));
        }
        let mut command = deno::command(&self.program, &self.loaded.root);
        command
            .env("DENO_NO_PACKAGE_JSON", "1")
            .args(["coverage", "--lcov", "--quiet"])
            .arg(cover);
        let output = lease.output(command).map_err(io)?;
        if output.status.success() {
            return Ok(Ok(Some(output.stdout)));
        }
        let said = deno::text_of(&output);
        if said.contains("No covered files") || said.contains("No coverage files") {
            return Ok(Ok(None));
        }
        Ok(Err(format!(
            "the tested lines cannot be read: {}",
            start_of(&said)
        )))
    }
}

/// A line that only names, closes or explains something. No run reaches it by itself.
fn is_code(line: &str) -> bool {
    let line = line.trim();
    let starts = [
        "//",
        "/*",
        "*",
        "import ",
        "export type ",
        "export interface ",
        "type ",
        "interface ",
    ];
    line.contains(char::is_alphanumeric) && !starts.iter().any(|start| line.starts_with(start))
}

fn uncovered(
    loaded: &Loaded,
    added: &Added,
    changed: &[String],
    covers: &[Vec<u8>],
) -> Result<Told, CheckError> {
    let parts = covers.iter().map(|text| ("", text.as_slice()));
    let records = match report::lcov_files(&loaded.root, parts, &changed.iter().cloned().collect())
    {
        Ok(records) | Err(LcovError::Missing { records, .. }) => records,
        Err(LcovError::Invalid(why)) => {
            return Ok(Told::fault(format!(
                "the cover of Deno cannot be trusted: {why}"
            )));
        }
    };
    let mut hits: BTreeMap<String, BTreeMap<u32, u64>> = BTreeMap::new();
    for record in records {
        if let Some(path) = record.project_path {
            let known = hits.entry(path).or_default();
            for (line, count) in record.lines {
                *known.entry(line).or_default() += count;
            }
        }
    }
    let moved = moved(loaded, changed, tsc::is_source)?;
    let mut told = Told::default();
    let mut tell = |file: &String, line: u32, message: &str| {
        told.findings.push(Location {
            file: file.clone(),
            line: Some(line),
            rule: Some("not-covered".to_owned()),
            message: Some(message.to_owned()),
        });
    };
    for file in changed {
        if added.unknown.contains(file) {
            tell(file, 1, "git cannot show the changed lines of this file");
            continue;
        }
        let new = added.lines.iter().filter(|line| {
            let is_own = moved.get(file).is_none_or(|new| new.contains(&line.line));
            line.path == *file && is_own && is_code(&line.text)
        });
        match hits.get(file) {
            Some(hits) => {
                for line in new.filter(|line| hits.get(&line.line) == Some(&0)) {
                    tell(file, line.line, "no test reaches this line");
                }
            }
            None => {
                if let Some(line) = new.into_iter().next() {
                    tell(file, line.line, "no test loads this file");
                }
            }
        }
    }
    Ok(told)
}

/// Deno finds a test by the name of its file, so one with another name never runs.
fn misnamed(loaded: &Loaded) -> Option<String> {
    let mut found = loaded.changes.iter().filter(|change| {
        !change.deleted
            && deno::is_of_deno(&loaded.root, &change.path)
            && !deno::is_test(&change.path)
            && holds_test(loaded, &change.path)
    });
    let first = &found.next()?.path;
    Some(format!(
        "not judged by tests: Deno runs only test files with a name such as pay_test.ts or pay.test.ts, {} changed with another name, first {first}",
        some(found.count() + 1, "file")
    ))
}

/// The jobs of `verify` for the code of Deno that the change reaches.
pub(super) fn run(loaded: &Loaded, dir: &Path, added: &Added) -> Result<Verified, CheckError> {
    let wanted = wanted(loaded);
    if wanted.is_empty() {
        return Ok(Verified::default());
    }
    let projects = projects(loaded);
    let changed = changed_code(loaded);
    let mut tested = Told::default();
    let mut covers = Vec::new();
    match supply::installed(deno::TOOL) {
        Err(said) => {
            tested.fault = Some(format!(
                "{said}. Next step: run hard-eng tools install {}",
                deno::TOOL
            ));
        }
        Ok(program) => {
            let run = &Verify {
                loaded,
                dir,
                program,
            };
            let lost = projects.iter().filter_map(|one| one.lost.clone());
            tested.findings.extend(lost.map(|file| Location {
                file,
                line: None,
                rule: Some("test-lost".to_owned()),
                message: Some("this folder had tests at the base and has none now".to_owned()),
            }));
            let folders: BTreeSet<&str> = projects
                .iter()
                .map(|one| one.unit.folder.as_str())
                .collect();
            booking::run_tests(&loaded.root, jobs::DENO_TEST, folders, |lease| {
                let with_tests = projects.iter().filter(|one| !one.tests.is_empty());
                for (number, project) in with_tests.enumerate() {
                    let (told, cover) = run.run(project, number, lease)?;
                    tested.findings.extend(told.findings);
                    tested.old.extend(told.old);
                    let named = |why| format!("{}: {why}", shown(&project.unit.folder));
                    tested.fault = tested.fault.take().or(told.fault.map(named));
                    covers.extend(cover);
                }
                Ok(())
            })?;
        }
    }
    let mut done = Vec::new();
    if wanted.contains(&jobs::DENO_TEST) {
        let files: Vec<String> = projects.iter().flat_map(|one| one.tests.clone()).collect();
        done.push(answer_of(
            &loaded.root,
            dir,
            jobs::DENO_TEST,
            &tested,
            &files,
        )?);
    }
    if wanted.contains(&jobs::DENO_COVERED) {
        let told = match &tested.fault {
            Some(why) => Told::fault(format!(
                "the test run is not proven, so no line is judged: {why}"
            )),
            None => uncovered(loaded, added, &changed, &covers)?,
        };
        done.push(answer_of(
            &loaded.root,
            dir,
            jobs::DENO_COVERED,
            &told,
            &changed,
        )?);
    }
    Ok(Verified {
        jobs: done,
        notes: misnamed(loaded).into_iter().collect(),
    })
}
