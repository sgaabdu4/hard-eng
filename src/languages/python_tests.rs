use super::python::{MANIFEST, is_source, lowest, projects};
use super::python_types::{install_step, installed, is_input, lists, needs_packages, workspace};
use super::{Told, answer_of, is_generated, is_in_pack, text_of};
use crate::booking::{self, Booking};
use crate::git::{self, Added, Change};
use crate::graph::{join, shown};
use crate::jobs;
use crate::report::{self, LcovError, Location};
use crate::supply;
use crate::work::{self, CheckError, Job, Loaded, has_modules_folder, io, path_args};
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_core::{AstGrep, Node};
use ast_grep_language::SupportLang;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;

const PLUGIN: &str = "hard_eng_pytest_report";
const PLUGIN_TEXT: &str = include_str!("pytest_report.py");
const REPORT_VARIABLE: &str = "HARD_ENG_PYTEST_REPORT";
/// These lines hold no code that a test can run.
const COVERAGE_SETTINGS: &str = r#"[run]
parallel = true
patch = subprocess
[report]
exclude_lines =
    ^\s*if (typing\.)?TYPE_CHECKING:
    ^\s*@(typing\.)?overload\b
    ^\s*@(abc\.)?abstractmethod\b
    ^\s*\.\.\.\s*$
"#;
const UNCOVERED: &str = "no test reaches this line";
const NOT_LOADED: &str = "no test loads this file";
const LOST: &str = "this project had tests at the base and has none now";
const UNREAD: &str = "this file cannot be read as text";
const UNKNOWN: &str = "git cannot show the changed lines of this file";

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn is_test_file(path: &str) -> bool {
    let stem = name_of(path).strip_suffix(".py");
    stem.is_some_and(|stem| stem.starts_with("test_") || stem.ends_with("_test"))
}

/// A test must reach the lines of this file.
fn is_code(root: &Path, path: &str) -> bool {
    path.ends_with(".py")
        && !is_test_file(path)
        && name_of(path) != "conftest.py"
        && !is_generated(root, path)
}

fn is_own(path: &str) -> bool {
    !is_in_pack(path) && !has_modules_folder(path)
}

/// One Python project and its test files. A folder is one when it has a `pyproject.toml` or a test.
struct Project {
    folder: String,
    tests: Vec<String>,
    /// A test file of the base, when the project has no test any more.
    lost: Option<String>,
}

fn all_projects(loaded: &Loaded) -> Vec<Project> {
    let root = &loaded.root;
    let sources = loaded
        .listed
        .iter()
        .filter(|path| is_source(path) && is_own(path) && git::is_project_file(root, path));
    let files: Vec<String> = sources.cloned().collect();
    let found = projects(root, &files);
    let folders: Vec<&str> = found.keys().map(String::as_str).collect();
    let lost = |folder: &str| {
        let mut before = loaded.base_files.iter();
        let is_one = |path: &&String| {
            is_test_file(path) && is_own(path) && nearest(&folders, path) == Some(folder)
        };
        before.find(is_one).cloned()
    };
    let mut all = Vec::new();
    for (folder, files) in &found {
        let tests: Vec<String> = files
            .iter()
            .filter(|path| is_test_file(path))
            .cloned()
            .collect();
        let lost = if tests.is_empty() { lost(folder) } else { None };
        let is_named = || git::is_project_file(root, &join(folder, MANIFEST));
        if !tests.is_empty() || lost.is_some() || is_named() {
            all.push(Project {
                folder: folder.clone(),
                tests,
                lost,
            });
        }
    }
    all
}

/// A text for people and a file of a JavaScript package change no Python test.
fn can_reach(root: &Path, project: &Project, path: &str) -> bool {
    if !is_own(path) || path.ends_with(".md") {
        return false;
    }
    let Some(rest) = Path::new(path).strip_prefix(&project.folder).ok() else {
        return false;
    };
    if is_input(root, path) {
        return true;
    }
    let is_package = |folder: &Path| {
        let folder = Path::new(&project.folder).join(folder);
        root.join(folder).join("package.json").is_file()
    };
    !rest.starts_with(".github") && !rest.ancestors().skip(1).any(is_package)
}

fn reached(loaded: &Loaded) -> Vec<Project> {
    let root = &loaded.root;
    let all = all_projects(loaded);
    let is_reached = |one: &Project| {
        let mut paths = loaded.changes.iter().map(|change| change.path.as_str());
        paths.any(|path| can_reach(root, one, path))
    };
    let joined: BTreeSet<String> = all
        .iter()
        .filter(|one| is_reached(one))
        .filter_map(|one| workspace(root, &one.folder))
        .collect();
    let is_joined = |one: &Project| {
        !joined.is_empty()
            && workspace(root, &one.folder).is_some_and(|folder| joined.contains(&folder))
    };
    all.into_iter()
        .filter(|one| is_reached(one) || is_joined(one))
        .collect()
}

fn nearest<'a>(folders: &[&'a str], path: &str) -> Option<&'a str> {
    let inside = |folder: &&str| Path::new(path).starts_with(folder);
    let depth = |folder: &&str| Path::new(folder).components().count();
    folders.iter().copied().filter(inside).max_by_key(depth)
}

fn owner_of<'a>(projects: &'a [Project], path: &str) -> Option<&'a Project> {
    let folders: Vec<&str> = projects.iter().map(|one| one.folder.as_str()).collect();
    let folder = nearest(&folders, path)?;
    projects.iter().find(|one| one.folder == folder)
}

fn changed_code(root: &Path, projects: &[Project], changes: &[Change]) -> Vec<String> {
    let left = changes.iter().filter(|change| !change.deleted);
    left.map(|change| &change.path)
        .filter(|path| {
            is_own(path)
                && is_code(root, path)
                && git::is_project_file(root, path)
                && owner_of(projects, path).is_some()
        })
        .cloned()
        .collect()
}

/// The jobs of `verify` that this change needs.
pub(super) fn wanted(loaded: &Loaded) -> Vec<&'static str> {
    let projects = reached(loaded);
    let has_tests = projects
        .iter()
        .any(|one| !one.tests.is_empty() || one.lost.is_some());
    let has_code = !changed_code(&loaded.root, &projects, &loaded.changes).is_empty();
    let all = [(jobs::PY_TEST, has_tests), (jobs::PY_COVERED, has_code)];
    let needed = all.into_iter().filter(|(_, needed)| *needed);
    needed.map(|(job, _)| job).collect()
}

/// The changed Python files that no job of `verify` reads.
pub(super) fn untested(loaded: &Loaded) -> BTreeSet<String> {
    let paths = loaded.changes.iter().map(|change| &change.path);
    let mut found: BTreeSet<String> = paths.filter(|path| is_source(path)).cloned().collect();
    if !found.is_empty() {
        let projects = all_projects(loaded);
        found.retain(|path| !is_own(path) || owner_of(&projects, path).is_none());
    }
    found
}

#[derive(Deserialize)]
struct Report {
    files: Vec<String>,
    failed: Vec<Place>,
    left_out: Vec<Place>,
    skipped: Vec<Place>,
    exit: i32,
}

#[derive(Deserialize)]
struct Place {
    file: String,
    line: Option<u32>,
    said: String,
}

/// The Python of a project, with its version and the plugins of pytest that change how the tests run.
struct Python {
    program: PathBuf,
    options: Vec<&'static str>,
    minor: u32,
    /// The folders of the pinned packages that the project does not bring.
    own: Vec<PathBuf>,
    is_of_machine: bool,
}

/// The pinned pytest and coverage with all that they start, for a project that names neither.
const OWN: [&str; 6] = [
    "coverage",
    "iniconfig",
    "packaging",
    "pluggy",
    "pygments",
    "pytest",
];
/// The lowest Python of the pinned packages, and the newest one that has a name to try.
const OWN_MINORS: std::ops::RangeInclusive<u32> = 11..=15;
/// A started program counts its lines too. Python reads the start file of coverage only from its own packages.
const START: &str = "import coverage\n\ncoverage.process_startup()\n";
/// The packages of the machine are none of the project, so a test must not find them.
const NO_PACKAGES: &str = "import sys\n\nsys.path[:] = [one for one in sys.path if not one.endswith((\"site-packages\", \"dist-packages\"))]\n";

fn minor_of(program: &str, root: &Path) -> Option<u32> {
    let mut command = work::tool_command(Path::new(program), root);
    command.args(["-I", "-S", "-c", "import sys; print(sys.version_info[1])"]);
    let output = command.output().ok()?;
    let minor = std::str::from_utf8(&output.stdout).ok()?.trim().parse();
    minor.ok().filter(|_| output.status.success())
}

/// The Python of the machine, for a project with no package to install.
fn of_machine(root: &Path, folder: &str) -> Result<(PathBuf, u32), String> {
    let least = lowest(root, folder)?;
    let named = least.map_or_else(|| OWN_MINORS.rev().collect(), |least| vec![least]);
    let names = std::iter::once("python3".to_owned())
        .chain(named.into_iter().map(|minor| format!("python3.{minor}")));
    let is_right =
        |minor: &u32| OWN_MINORS.contains(minor) && least.is_none_or(|least| least == *minor);
    for name in names {
        if let Some(minor) = minor_of(&name, root).filter(is_right) {
            return Ok((PathBuf::from(name), minor));
        }
    }
    let wanted = least.map_or_else(
        || format!("Python 3.{} or a newer one", OWN_MINORS.start()),
        |least| format!("Python 3.{least}, the lowest that it names"),
    );
    Err(format!(
        "the tests of {} need {wanted}, and this machine has none that starts as python3{}. Next step: {}",
        shown(folder),
        least.map_or_else(String::new, |least| format!(" or python3.{least}")),
        match least {
            Some(least) if !OWN_MINORS.contains(&least) => "add pytest and coverage to its packages for development and install them into .venv".to_owned(),
            Some(least) => format!("install Python 3.{least}"),
            None => format!("install Python 3.{}", OWN_MINORS.start()),
        }
    ))
}

fn python(root: &Path, folder: &str) -> Result<Python, String> {
    let step = || install_step(root, folder);
    let found = installed(root, folder);
    if found.is_none() && needs_packages(root, folder).is_some() {
        return Err(format!(
            "the Python packages of {} are not installed. Next step: {}",
            shown(folder),
            step()
        ));
    }
    let packages = found.as_ref().map_or(&[][..], |found| &found.packages);
    let has = |name: &str| packages.iter().any(|place| place.join(name).is_dir());
    let mut own = Vec::new();
    for name in OWN.iter().filter(|name| !has(name)) {
        if found.is_some() && ["pytest", "coverage"].contains(name) && lists(root, folder, name) {
            return Err(format!(
                "{name} is not installed for {}. Next step: {}",
                shown(folder),
                step()
            ));
        }
        own.push(*name);
    }
    if has("pytest") {
        own.retain(|name| *name == "coverage");
    }
    let (program, minor) = match &found {
        None => of_machine(root, folder)?,
        Some(found) => (
            found.environment.join("bin/python"),
            version(root, folder, packages)?,
        ),
    };
    if !own.is_empty() && !OWN_MINORS.contains(&minor) {
        return Err(format!(
            "the pinned pytest and coverage do not run with the Python 3.{minor} of {}. Next step: add pytest and coverage to its packages for development, then {}",
            shown(folder),
            step()
        ));
    }
    let own = own.into_iter().map(|name| {
        let place = supply::installed(name)
            .map_err(|said| format!("{said}. Next step: run hard-eng tools install"))?;
        let folder = place.parent().and_then(Path::parent);
        folder
            .map(Path::to_owned)
            .ok_or_else(|| format!("{name} has no folder"))
    });
    let own = own.collect::<Result<Vec<_>, String>>()?;
    let mut options = Vec::new();
    if has("xdist") {
        options.push("-n0");
    }
    if has("pytest_randomly") {
        options.extend(["-p", "no:randomly"]);
    }
    if has("pytest_cov") {
        options.push("--no-cov");
    }
    Ok(Python {
        program,
        options,
        minor,
        own,
        is_of_machine: found.is_none(),
    })
}

/// The version of the installed packages, which is the lowest that the project names.
fn version(root: &Path, folder: &str, packages: &[PathBuf]) -> Result<u32, String> {
    let named = packages.iter().find_map(|place| {
        let folder = place.parent()?.file_name()?.to_str()?;
        folder.strip_prefix("python3.")?.parse::<u32>().ok()
    });
    let minor = named.ok_or_else(|| {
        format!(
            "the Python version of the packages of {} is not known",
            shown(folder)
        )
    })?;
    if let Some(least) = lowest(root, folder)?
        && least != minor
    {
        return Err(format!(
            "the tests of {} would run with Python 3.{minor}, and the lowest Python that it names is 3.{least}. A call that is new in 3.{minor} would pass here and fail there. Next step: {} with Python 3.{least}",
            shown(folder),
            install_step(root, folder)
        ));
    }
    Ok(minor)
}

/// The files in as many parts as the machine has room for, with about the same size of text each.
fn parts(root: &Path, tests: &[String], count: usize) -> Vec<Vec<String>> {
    let size = |path: &String| fs::metadata(root.join(path)).map_or(0, |file| file.len());
    let mut sized: Vec<(u64, &String)> = tests.iter().map(|path| (size(path), path)).collect();
    sized.sort_by(|one, two| two.cmp(one));
    let mut parts = vec![(0, Vec::new()); count.clamp(1, tests.len().max(1))];
    for (size, path) in sized {
        if let Some(least) = parts.iter_mut().min_by_key(|(held, _)| *held) {
            least.0 += size + 1;
            least.1.push(path.clone());
        }
    }
    let files = parts.into_iter().map(|(_, mut files)| {
        files.sort();
        files
    });
    files.collect()
}

struct Tests<'a> {
    root: &'a Path,
    dir: PathBuf,
    folder: &'a str,
    python: Python,
}

impl Tests<'_> {
    fn command(&self) -> Command {
        let mut command = work::tool_command(&self.python.program, &self.root.join(self.folder));
        command
            .envs(work::TEST_ENV)
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("PYTHONHASHSEED", "0");
        if self.python.minor >= 12 {
            command.env("COVERAGE_CORE", "sysmon");
        }
        let own = &self.python.own;
        let paths = std::iter::once(&self.dir).chain(own);
        if let Ok(paths) = std::env::join_paths(paths) {
            command.env("PYTHONPATH", paths);
        }
        command.args(["-m", "coverage"]);
        command
    }

    fn settings(&self) -> OsString {
        let mut flag = OsString::from("--rcfile=");
        flag.push(self.dir.join("coverage.ini"));
        flag
    }

    fn data(&self) -> OsString {
        let mut flag = OsString::from("--data-file=");
        flag.push(self.dir.join("coverage.data"));
        flag
    }

    fn start(&self, files: &[String], report: &Path) -> Command {
        let mut command = self.command();
        let mut cache = OsString::from("cache_dir=");
        cache.push(self.dir.join("cache"));
        let inside = files.iter().map(|path| {
            let rest = Path::new(path).strip_prefix(self.folder).ok();
            rest.and_then(Path::to_str).unwrap_or(path).to_owned()
        });
        command
            .env(REPORT_VARIABLE, report)
            .arg("run")
            .arg(self.settings())
            .arg(self.data())
            .arg("--source=.")
            .args(["-m", "pytest", "-p", PLUGIN, "-o"])
            .arg(cache)
            .args(["--rootdir=.", "--continue-on-collection-errors"])
            .args(["--maxfail=0", "--tb=short", "-q"])
            .args(&self.python.options)
            .args(path_args(&inside.collect::<Vec<_>>()));
        command
    }
}

/// What the tests of one project gave: the findings, and the cover of the changed files.
struct Ran {
    told: Told,
    lcov: Option<PathBuf>,
}

fn said(output: &Output) -> String {
    let text = [output.stdout.as_slice(), output.stderr.as_slice()].concat();
    let text = crate::check::escaped_output(&text);
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let from = lines.len().saturating_sub(4);
    lines.get(from..).unwrap_or_default().join(" ")
}

/// One test can have thousands of cases. The first one stands for all of them.
fn each_test_once(places: Vec<Place>) -> Vec<Place> {
    let mut cases: BTreeMap<(String, u32), (usize, usize)> = BTreeMap::new();
    let mut found: Vec<Place> = Vec::new();
    for one in places {
        let Some(line) = one.line else {
            found.push(one);
            continue;
        };
        let at = found.len();
        let (_, more) = cases
            .entry((one.file.clone(), line))
            .and_modify(|(_, more)| *more += 1)
            .or_insert((at, 0));
        if *more == 0 {
            found.push(one);
        }
    }
    for (at, more) in cases.into_values().filter(|(_, more)| *more > 0) {
        if let Some(one) = found.get_mut(at) {
            one.said
                .push_str(&format!(" (and {more} more cases of this test)"));
        }
    }
    found
}

fn read(
    root: &Path,
    folder: &str,
    files: &[String],
    output: &Output,
    report: &Path,
) -> Result<(Vec<Location>, Value), String> {
    let place = shown(folder);
    let text = fs::read(report)
        .map_err(|_| format!("pytest wrote no report for {place}: {}", said(output)))?;
    let raw: Value = serde_json::from_slice(&text).map_err(|error| error.to_string())?;
    let found = Report::deserialize(&raw).map_err(|error| error.to_string())?;
    let ended = output.status.code();
    if ended != Some(found.exit) || !matches!(found.exit, 0..=2 | 5) {
        return Err(format!(
            "pytest did not end well for {place}: {}",
            said(output)
        ));
    }
    let own = root.join(folder);
    let named = |file: &str| {
        let full = own.join(file);
        let inside = full.strip_prefix(root).ok().and_then(Path::to_str);
        inside.unwrap_or(file).to_owned()
    };
    let ran: BTreeSet<String> = found.files.iter().map(|file| named(file)).collect();
    let mut findings: Vec<Location> = Vec::new();
    for (places, rule) in [
        (found.failed, "test-failed"),
        (found.left_out, "test-left-out"),
        (found.skipped, "test-skipped"),
    ] {
        findings.extend(each_test_once(places).into_iter().map(|one| Location {
            file: named(&one.file),
            line: one.line,
            rule: Some(rule.to_owned()),
            message: Some(one.said),
        }));
    }
    let is_told = |file: &String| findings.iter().any(|one| one.file == *file);
    let silent: Vec<&String> = files
        .iter()
        .filter(|file| !ran.contains(*file) && !is_told(file))
        .collect();
    findings.extend(silent.into_iter().map(|file| Location {
        file: file.clone(),
        line: None,
        rule: Some("test-not-run".to_owned()),
        message: Some("pytest ran no test of this file".to_owned()),
    }));
    if found.exit == 0 || !findings.is_empty() {
        return Ok((findings, raw));
    }
    Err(format!(
        "pytest ended with {} and names no fault: {}",
        found.exit,
        said(output)
    ))
}

fn run_project(
    run: &Verify<'_>,
    project: &Project,
    number: usize,
    changed: &[String],
    lease: &Booking<'_>,
) -> Result<Ran, CheckError> {
    let fault = |why: String| Ran {
        told: Told::fault(why),
        lcov: None,
    };
    let python = match python(run.root, &project.folder) {
        Ok(python) => python,
        Err(why) => return Ok(fault(why)),
    };
    let dir = run.dir.join(format!("py-test-{number}"));
    if dir.is_dir() {
        fs::remove_dir_all(&dir).map_err(io)?;
    }
    fs::create_dir_all(&dir).map_err(io)?;
    fs::write(dir.join("coverage.ini"), COVERAGE_SETTINGS).map_err(io)?;
    fs::write(dir.join(format!("{PLUGIN}.py")), PLUGIN_TEXT).map_err(io)?;
    if python
        .own
        .iter()
        .any(|place| place.join("coverage").is_dir())
    {
        let alone = if python.is_of_machine {
            NO_PACKAGES
        } else {
            ""
        };
        fs::write(dir.join("sitecustomize.py"), format!("{alone}{START}")).map_err(io)?;
    }
    let tests = Tests {
        root: run.root,
        dir,
        folder: &project.folder,
        python,
    };
    let count = usize::try_from(lease.workers).unwrap_or(1);
    let parts = parts(run.root, &project.tests, count);
    let starts: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(part, files)| (files, tests.dir.join(format!("report-{part}.json"))))
        .collect();
    let ended: Vec<std::io::Result<Output>> = thread::scope(|scope| {
        let running: Vec<_> = starts
            .iter()
            .map(|(files, report)| {
                let command = tests.start(files, report);
                scope.spawn(move || lease.output(command))
            })
            .collect();
        let lost = |_| Err(std::io::Error::other("a test run was lost"));
        running
            .into_iter()
            .map(|one| one.join().unwrap_or_else(lost))
            .collect()
    });
    let mut told = Told::default();
    let mut log = Vec::new();
    for ((files, report), output) in starts.iter().zip(ended) {
        let output = output.map_err(|error| CheckError(format!("the tests of Python: {error}")))?;
        log.extend_from_slice(&output.stdout);
        log.extend_from_slice(&output.stderr);
        match read(run.root, &project.folder, files, &output, report) {
            Ok((findings, raw)) => {
                told.findings.extend(findings);
                told.reports.push(raw);
            }
            Err(why) => told.fault = told.fault.or(Some(why)),
        }
    }
    fs::write(tests.dir.join("output.txt"), log).map_err(io)?;
    let lcov = match cover(&tests, changed, lease)? {
        Ok(lcov) => lcov,
        Err(why) => {
            told.fault = told.fault.or(Some(why));
            None
        }
    };
    Ok(Ran { told, lcov })
}

fn cover(
    tests: &Tests<'_>,
    changed: &[String],
    lease: &Booking<'_>,
) -> Result<Result<Option<PathBuf>, String>, CheckError> {
    let own = |path: &&String| Path::new(path).starts_with(tests.folder);
    let files: Vec<String> = changed
        .iter()
        .filter(own)
        .filter_map(|path| {
            git::path_text(&tests.root.join(path))
                .map(str::to_owned)
                .ok()
        })
        .collect();
    if files.is_empty() {
        return Ok(Ok(None));
    }
    let start = |args: &[OsString]| {
        let mut command = tests.command();
        command.args(args);
        lease.output(command).map_err(io)
    };
    let joined = start(&[
        "combine".into(),
        "-q".into(),
        tests.settings(),
        tests.data(),
    ])?;
    if !joined.status.success() {
        return Ok(Err(format!(
            "the cover of {} cannot be read: {}",
            shown(tests.folder),
            said(&joined)
        )));
    }
    let lcov = tests.dir.join("lcov.info");
    let include = format!("--include={}", files.join(","));
    let written = start(&[
        "lcov".into(),
        "-q".into(),
        tests.settings(),
        tests.data(),
        include.into(),
        "-o".into(),
        lcov.clone().into_os_string(),
    ])?;
    if written.status.success() {
        return Ok(Ok(Some(lcov)));
    }
    let said = said(&written);
    if said.contains("No data to report") {
        return Ok(Ok(None));
    }
    Ok(Err(format!(
        "the cover of {} cannot be read: {said}",
        shown(tests.folder)
    )))
}

/// Each line with code, and the line on which its statement starts. A comment and a text of its own
/// are no code.
fn code_lines(root: &Path, path: &str) -> Option<BTreeMap<u32, u32>> {
    fn add(node: &Node<'_, StrDoc<SupportLang>>, start: u32, lines: &mut BTreeMap<u32, u32>) {
        let kind = node.kind();
        let is_text =
            kind == "expression_statement" && node.children().all(|child| child.kind() == "string");
        if kind == "comment" || is_text {
            return;
        }
        let number = |line: usize| u32::try_from(line + 1).unwrap_or(u32::MAX);
        let first = number(node.start_pos().line());
        let start = if kind.ends_with("_statement") || kind.ends_with("_definition") {
            first
        } else {
            start
        };
        if node.is_leaf() {
            for line in first..=number(node.end_pos().line()) {
                lines.entry(line).or_insert(start);
            }
        }
        for child in node.children() {
            add(&child, start, lines);
        }
    }
    let tree = AstGrep::new(text_of(root, path)?, SupportLang::Python);
    let mut lines = BTreeMap::new();
    add(&tree.root(), 1, &mut lines);
    Some(lines)
}

fn uncovered(
    run: &Verify<'_>,
    changed: &[String],
    lcovs: &[(String, PathBuf)],
) -> Result<Told, CheckError> {
    let mut texts = Vec::new();
    for (folder, lcov) in lcovs {
        texts.push((folder.as_str(), fs::read(lcov).map_err(io)?));
    }
    let expected: BTreeSet<String> = changed.iter().cloned().collect();
    let parts = texts
        .iter()
        .map(|(folder, text)| (*folder, text.as_slice()));
    let records = match report::lcov_files(run.root, parts, &expected) {
        Ok(records) | Err(LcovError::Missing { records, .. }) => records,
        Err(LcovError::Invalid(why)) => {
            return Ok(Told::fault(format!(
                "the cover of Python cannot be trusted: {why}"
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
        if run.added.unknown.contains(file) {
            tell(file, 1, UNKNOWN);
            continue;
        }
        let Some(code) = code_lines(run.root, file) else {
            tell(file, 1, UNREAD);
            continue;
        };
        let own = run.added.lines.iter().filter(|line| line.path == *file);
        let mut lines = own.filter_map(|line| Some((line.line, *code.get(&line.line)?)));
        if let Some(hits) = hits.get(file) {
            let is_missed =
                |(line, start): &(u32, u32)| hits.get(line).or_else(|| hits.get(start)) == Some(&0);
            for (line, _) in lines.filter(is_missed) {
                tell(file, line, UNCOVERED);
            }
        } else if let Some((line, _)) = lines.next() {
            tell(file, line, NOT_LOADED);
        }
    }
    Ok(told)
}

struct Verify<'a> {
    root: &'a Path,
    dir: &'a Path,
    added: &'a Added,
}

/// The jobs of `verify` for the Python projects that the change reaches.
pub(super) fn run(loaded: &Loaded, dir: &Path, added: &Added) -> Result<Vec<Job>, CheckError> {
    let run = &Verify {
        root: &loaded.root,
        dir,
        added,
    };
    let wanted = wanted(loaded);
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let projects = reached(loaded);
    let changed = changed_code(run.root, &projects, &loaded.changes);
    let folders: BTreeSet<&str> = projects.iter().map(|one| one.folder.as_str()).collect();
    let mut tested = Told::default();
    let mut lcovs = Vec::new();
    let lost = projects.iter().filter_map(|one| one.lost.clone());
    tested.findings.extend(lost.map(|file| Location {
        file,
        line: None,
        rule: Some("test-lost".to_owned()),
        message: Some(LOST.to_owned()),
    }));
    let with_tests = projects.iter().filter(|one| !one.tests.is_empty());
    booking::run_tests(run.root, jobs::PY_TEST, folders, |lease| {
        for (number, project) in with_tests.enumerate() {
            let ran = run_project(run, project, number, &changed, lease)?;
            tested.findings.extend(ran.told.findings);
            tested.reports.extend(ran.told.reports);
            tested.fault = tested.fault.take().or(ran.told.fault);
            lcovs.extend(ran.lcov.map(|lcov| (project.folder.clone(), lcov)));
        }
        Ok(())
    })?;
    let mut done = Vec::new();
    if wanted.contains(&jobs::PY_TEST) {
        let files: Vec<String> = projects.iter().flat_map(|one| one.tests.clone()).collect();
        done.push(answer_of(
            run.root,
            run.dir,
            jobs::PY_TEST,
            &tested,
            &files,
        )?);
    }
    if wanted.contains(&jobs::PY_COVERED) {
        let told = match &tested.fault {
            Some(why) => Told::fault(format!(
                "the test run is not proven, so no line is judged: {why}"
            )),
            None => uncovered(run, &changed, &lcovs)?,
        };
        done.push(answer_of(
            run.root,
            run.dir,
            jobs::PY_COVERED,
            &told,
            &changed,
        )?);
    }
    Ok(done)
}
