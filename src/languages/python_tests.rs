mod removed;
pub(crate) mod replay;

use super::python::{
    MANIFEST, imported_from_root, is_source, lowest, module_of, projects, takes_from_root,
    test_paths,
};
use super::python_code::{
    self, Arm, code_of, is_code, is_script, is_settings, is_test_file, named_tests,
};
use super::python_types::{install_step, installed, is_input, lists, needs_packages, workspace};
use super::{Told, answer_of, is_in_pack, text_of};
use crate::booking::{self, Booking};
use crate::git::{self, Added, AddedLine};
use crate::graph::{join, shown};
use crate::jobs;
use crate::named_files::Readers;
use crate::report::{self, LcovError, Location};
use crate::supply;
use crate::tsc;
use crate::work::{self, CheckError, Job, Loaded, TempFolder, has_modules_folder, io, path_args};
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
const COVER: &str = "hard_eng_cover.py";
const COVER_TEXT: &str = include_str!("pytest_cover.py");
const ARMS: &str = "hard_eng_arms.py";
const ARMS_TEXT: &str = include_str!("pytest_arms.py");
const REPORT_VARIABLE: &str = "HARD_ENG_PYTEST_REPORT";
/// These lines hold no code that a test can run.
const COVERAGE_SETTINGS: &str = r#"[run]
parallel = true
patch = subprocess, _exit
sigterm = true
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

fn is_own(path: &str) -> bool {
    !is_in_pack(path) && !has_modules_folder(path)
}

/// One Python project and its test files. A folder is one when it has a `pyproject.toml` or a test.
struct Project {
    folder: String,
    tests: Vec<String>,
    /// A test file of the base, when the project has no test any more.
    lost: Option<String>,
    is_from_root: bool,
    /// The modules at the root that its code imports.
    shared: BTreeSet<String>,
    sources: Vec<String>,
}

fn all_projects(loaded: &Loaded) -> Vec<Project> {
    let root = &loaded.root;
    let sources = loaded
        .listed
        .iter()
        .filter(|path| is_source(path) && is_own(path) && git::is_project_file(root, path));
    let sources: Vec<String> = sources.cloned().collect();
    let found = projects(root, &sources);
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
        let places = test_paths(root, folder).unwrap_or_default();
        let mut tests = named_tests(root, files);
        tests.retain(|path| !is_script(root, folder, &places, path));
        let lost = if tests.is_empty() { lost(folder) } else { None };
        let is_named = || git::is_project_file(root, &join(folder, MANIFEST));
        if !tests.is_empty() || lost.is_some() || is_named() {
            let is_from_root = takes_from_root(root, folder, files);
            let shared = is_from_root.then(|| imported_from_root(root, files, &sources));
            all.push(Project {
                folder: folder.clone(),
                tests,
                lost,
                is_from_root,
                shared: shared.unwrap_or_default(),
                sources: files.clone(),
            });
        }
    }
    all
}

/// A text for people and a file of a JavaScript package change no Python test. A package in the folder of the project itself has only its scripts for itself.
fn can_reach(root: &Path, project: &Project, path: &str) -> bool {
    if !is_own(path) || path.ends_with(".md") {
        return false;
    }
    let Some(rest) = Path::new(path).strip_prefix(&project.folder).ok() else {
        return project.is_from_root && is_source(path);
    };
    if is_input(root, path) {
        return true;
    }
    let is_package = |folder: &Path| {
        let folder = Path::new(&project.folder).join(folder);
        root.join(folder).join("package.json").is_file()
    };
    let mut above = rest.ancestors().skip(1);
    let is_inside = above.any(|folder| folder != Path::new("") && is_package(folder));
    let is_script = tsc::is_source(path) && is_package(Path::new(""));
    !rest.starts_with(".github") && !is_inside && !is_script
}

fn reached(loaded: &Loaded) -> Vec<Project> {
    let root = &loaded.root;
    let all = all_projects(loaded);
    let changed: Vec<&str> = loaded.changes.iter().map(|one| one.path.as_str()).collect();
    let is_named = |one: &Project| {
        let readers = Readers {
            root,
            folder: &one.folder,
            files: one.sources.iter().collect(),
        };
        !readers.of(&changed).is_empty()
    };
    let is_reached = |one: &Project| {
        let mut paths = loaded.changes.iter().map(|change| change.path.as_str());
        paths.any(|path| can_reach(root, one, path)) || is_named(one)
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
    // Code at the root with no test of its own runs in the tests of the folders that import it.
    let takes = |one: &&Project| is_source(path) && one.shared.contains(module_of(path));
    match nearest(&folders, path) {
        Some(folder) => projects.iter().find(|one| one.folder == folder),
        None => projects.iter().find(takes),
    }
}

fn changed_code(loaded: &Loaded, projects: &[Project]) -> Vec<String> {
    let root = loaded.root.as_path();
    let left = loaded.changes.iter().filter(|change| !change.deleted);
    let mut paths: Vec<String> = left
        .map(|change| &change.path)
        .filter(|path| {
            is_own(path)
                && is_code(root, path)
                && git::is_project_file(root, path)
                && owner_of(projects, path).is_some()
        })
        .cloned()
        .collect();
    super::leave_by_tool(root, &loaded.base, &mut paths);
    paths
}

/// The jobs of `verify` that this change needs.
pub(super) fn wanted(loaded: &Loaded) -> Vec<&'static str> {
    let projects = reached(loaded);
    let has_tests = projects
        .iter()
        .any(|one| !one.tests.is_empty() || one.lost.is_some());
    let has_code = !changed_code(loaded, &projects).is_empty();
    let all = [(jobs::PY_TEST, has_tests), (jobs::PY_COVERED, has_code)];
    let needed = all.into_iter().filter(|(_, needed)| *needed);
    needed.map(|(job, _)| job).collect()
}

/// The changed Python files that no job of `verify` reads.
pub(crate) fn untested(loaded: &Loaded) -> BTreeSet<String> {
    let paths = loaded.changes.iter().map(|change| &change.path);
    let mut found: BTreeSet<String> = paths.filter(|path| is_source(path)).cloned().collect();
    if !found.is_empty() {
        let projects = all_projects(loaded);
        let is_tested = |path: &String| {
            let is_free = is_settings(&loaded.root, path)
                && path != "conftest.py"
                && !path.ends_with("/conftest.py")
                || code_of(&loaded.root, path).is_some_and(|code| code.is_migration);
            let owner = owner_of(&projects, path).filter(|_| is_own(path));
            let is_left = |one: &Project| {
                is_test_file(path)
                    && loaded.listed.contains(path)
                    && !one.tests.iter().any(|test| test == path)
            };
            owner.is_some_and(|one| !is_left(one)) && !is_free
        };
        found.retain(|path| !is_tested(path));
    }
    found
}

#[derive(Deserialize)]
struct Report {
    files: Vec<String>,
    failed: Vec<Place>,
    left_out: Vec<Place>,
    skipped: Vec<Place>,
    #[serde(default)]
    used: BTreeSet<String>,
    /// The file, the first line and the name of each test function that pytest found.
    #[serde(default)]
    cases: BTreeSet<(String, u32, String)>,
    exit: i32,
}

#[derive(Deserialize)]
struct Place {
    file: String,
    line: Option<u32>,
    said: String,
    /// A class with tests that no name of pytest fits.
    class: Option<String>,
}

/// The Python of a project, with its version and the plugins of pytest that change how the tests run.
struct Python {
    program: PathBuf,
    options: Vec<&'static str>,
    minor: u32,
    /// The folders of the pinned packages that the project does not bring.
    own: Vec<PathBuf>,
    is_of_machine: bool,
    brings_pytest: bool,
    /// The pinned coverage holds no compiled part.
    brings_coverage: bool,
    /// The settings of a Django project that names no pytest.
    django: Option<Django>,
}

/// What `manage.py` of a Django project says.
struct Django {
    settings: String,
    /// The folder of `manage.py`, seen from the project.
    folder: String,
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
const START: &str = "import coverage\n\nimport hard_eng_cover\n\ncoverage.process_startup()\n";
/// The packages of the machine are none of the project, so a test must not find them.
const NO_PACKAGES: &str = "import sys\n\nsys.path[:] = [one for one in sys.path if not one.endswith((\"site-packages\", \"dist-packages\"))]\n";

pub(super) fn minor_of(program: &Path, root: &Path) -> Option<u32> {
    let mut command = work::tool_command(program, root);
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
        if let Some(minor) = minor_of(Path::new(&name), root).filter(is_right) {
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

/// The settings that `manage.py` names.
fn django_settings(root: &Path, folder: &str) -> Option<Django> {
    let of = |place: &str| {
        let text = text_of(root, &join(&join(folder, place), "manage.py"))?;
        let (_, rest) = text.split_once("DJANGO_SETTINGS_MODULE")?;
        Some(Django {
            settings: rest.split(['"', '\'']).nth(2)?.to_owned(),
            folder: place.to_owned(),
        })
    };
    // `django-admin startproject shop` makes a folder for it below the list of packages.
    let below = || {
        let entries = fs::read_dir(root.join(folder)).into_iter().flatten();
        let names = entries
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok());
        let mut found = names
            .filter(|name| !name.starts_with('.'))
            .filter_map(|name| of(&name));
        found.next().filter(|_| found.next().is_none())
    };
    of("").or_else(below)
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
    } else {
        // The pinned pytest needs its own packages, and the project can have older ones.
        own = OWN.to_vec();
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
        options.push("--numprocesses=0");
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
        brings_pytest: has("pytest"),
        brings_coverage: has("pytest") && has("coverage"),
        django: (has("django") && !has("pytest"))
            .then(|| django_settings(root, folder))
            .flatten(),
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

/// Python keeps one module of each name, so two folders that are no package cannot have a file of the same name in one start. The tool `unittest`, which starts in each folder, allows it.
fn alone(root: &Path, tests: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut folders: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for path in tests {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        if folders.contains_key(folder) || root.join(folder).join("__init__.py").is_file() {
            continue;
        }
        let entries = fs::read_dir(root.join(folder)).into_iter().flatten();
        let names = entries.flatten().filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.ends_with(".py").then_some(name)
        });
        folders.insert(folder, names.collect());
    }
    let mut count: BTreeMap<&String, usize> = BTreeMap::new();
    for name in folders.values().flatten() {
        *count.entry(name).or_default() += 1;
    }
    let is_twice = |names: &BTreeSet<String>| names.iter().any(|name| count.get(name) > Some(&1));
    let twice = folders.iter().filter(|(_, names)| is_twice(names));
    let own = |folder: &str| {
        let is_own = |path: &&String| path.rsplit_once('/').map_or("", |(own, _)| own) == folder;
        tests.iter().filter(is_own).cloned().collect()
    };
    twice
        .map(|(folder, _)| ((*folder).to_owned(), own(folder)))
        .collect()
}

fn outputs(lease: &Booking<'_>, commands: Vec<Command>) -> Vec<std::io::Result<Output>> {
    let count = usize::try_from(lease.workers).unwrap_or(1).max(1);
    let mut commands = commands.into_iter().peekable();
    let mut ended = Vec::new();
    while commands.peek().is_some() {
        thread::scope(|scope| {
            let some = commands.by_ref().take(count);
            let running = some.map(|command| scope.spawn(move || lease.output(command)));
            let running: Vec<_> = running.collect();
            let lost = |_| Err(std::io::Error::other("a test run was lost"));
            let running = running.into_iter();
            ended.extend(running.map(|one| one.join().unwrap_or_else(lost)));
        });
    }
    ended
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
    /// What the tests write into their own folder ends with the run.
    own: TempFolder,
    /// Folders whose modules win over the installed ones. Their code counts as the project's own.
    first: Vec<PathBuf>,
    /// The new code has parts of a statement that can be left out. Their cover costs a slower way to count.
    has_arms: bool,
}

impl<'a> Tests<'a> {
    fn new(
        root: &'a Path,
        dir: PathBuf,
        folder: &'a str,
        python: Python,
    ) -> Result<Tests<'a>, CheckError> {
        if dir.is_dir() {
            fs::remove_dir_all(&dir).map_err(io)?;
        }
        fs::create_dir_all(&dir).map_err(io)?;
        fs::write(dir.join("coverage.ini"), COVERAGE_SETTINGS).map_err(io)?;
        fs::write(dir.join(format!("{PLUGIN}.py")), PLUGIN_TEXT).map_err(io)?;
        fs::write(dir.join(COVER), COVER_TEXT).map_err(io)?;
        let mut own = python.own.iter();
        if own.any(|place| place.join("coverage").is_dir()) {
            let alone = if python.is_of_machine {
                NO_PACKAGES
            } else {
                ""
            };
            fs::write(dir.join("sitecustomize.py"), format!("{alone}{START}")).map_err(io)?;
        }
        Ok(Tests {
            root,
            dir,
            folder,
            python,
            own: TempFolder::create("hard-eng-pytest")?,
            first: Vec::new(),
            has_arms: false,
        })
    }

    fn command(&self) -> Command {
        let mut command = self.python();
        command.args(["-m", "coverage"]);
        command
    }

    fn python(&self) -> Command {
        let mut command = work::tool_command(&self.python.program, &self.root.join(self.folder));
        command
            .envs(work::TEST_ENV)
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("PYTHONHASHSEED", "0");
        if self.has_arms {
            let core = if self.python.brings_coverage {
                "ctrace"
            } else {
                "pytrace"
            };
            command.env("COVERAGE_CORE", core);
        } else if self.python.minor >= 12 {
            command.env("COVERAGE_CORE", "sysmon");
        }
        let own = &self.python.own;
        let django = self.python.django.iter();
        let django: Vec<PathBuf> = django
            .map(|django| self.root.join(self.folder).join(&django.folder))
            .collect();
        let paths = std::iter::once(&self.dir)
            .chain(&self.first)
            .chain(&django)
            .chain(own);
        if let Ok(paths) = std::env::join_paths(paths) {
            command.env("PYTHONPATH", paths);
        }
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

    fn sources(&self) -> OsString {
        let mut flag = OsString::from("--source=.");
        for folder in &self.first {
            flag.push(",");
            flag.push(folder);
        }
        flag
    }

    fn start(&self, files: &[String], report: &Path) -> Command {
        let mut command = self.command();
        let mut cache = OsString::from("cache_dir=");
        cache.push(self.dir.join("cache"));
        // Its own place keeps what the last three runs wrote, for each project.
        let mut own = OsString::from("--basetemp=");
        // pytest empties the folder first, and other parts can run beside this one.
        own.push(self.own.path().join(report.file_stem().unwrap_or_default()));
        let inside = files.iter().map(|path| {
            let rest = Path::new(path).strip_prefix(self.folder).ok();
            rest.and_then(Path::to_str).unwrap_or(path).to_owned()
        });
        if !self.python.brings_pytest {
            command.env("HARD_ENG_PYTEST_PINNED", "1");
        }
        if let Some(django) = &self.python.django {
            command
                .env("DJANGO_SETTINGS_MODULE", &django.settings)
                .env("HARD_ENG_DJANGO", join(&django.folder, "manage.py"));
        }
        command
            .env(REPORT_VARIABLE, report)
            .arg("run")
            .args(self.has_arms.then_some("--branch"))
            .arg(self.settings())
            .arg(self.data())
            .arg(self.sources())
            .args(["-m", "pytest", "-p", PLUGIN, "-o"])
            .arg(cache)
            .args(["--rootdir=.", "--continue-on-collection-errors"])
            .args(["--maxfail=0", "--tb=short", "-q"])
            .arg(own)
            .args(&self.python.options)
            .args(path_args(&inside.collect::<Vec<_>>()));
        command
    }
}

/// What the tests of one project gave: the findings, and the cover of the changed files.
struct Ran {
    told: Told,
    lcov: Option<PathBuf>,
    seen: Vec<(String, Seen)>,
}

/// The lines of one file in one run.
#[derive(Default, Deserialize)]
struct Seen {
    can: BTreeSet<u32>,
    ran: BTreeSet<u32>,
    entered: BTreeSet<u32>,
}

impl Seen {
    fn is_missed(&self, line: u32, arm: Arm) -> bool {
        match arm {
            Arm::Lambda => !self.entered.contains(&line),
            Arm::Side => self.can.contains(&line) && !self.ran.contains(&line),
        }
    }
}

fn said(output: &Output) -> String {
    let text = [output.stdout.as_slice(), output.stderr.as_slice()].concat();
    let text = crate::git::escaped(&text);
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

fn reports(starts: &[(&Vec<String>, PathBuf)]) -> Vec<Report> {
    let texts = starts
        .iter()
        .filter_map(|(_, report)| fs::read(report).ok());
    texts
        .filter_map(|text| serde_json::from_slice(&text).ok())
        .collect()
}

/// The tests that pytest found in some files.
struct Collected<'a> {
    files: &'a [String],
    cases: BTreeSet<(String, u32, String)>,
}

impl Collected<'_> {
    /// A decorator can hide the line of a test, and a test of a parent class has the name of the other class.
    fn has(&self, file: &str, line: u32, name: &str) -> bool {
        let mut cases = self.cases.iter();
        cases.any(|one| one.0 == file && (one.1 == line || one.2 == name))
            || !self.files.iter().any(|known| known == file)
    }
}

/// Whether a line of the file names a test, a class of tests or a value with the name of a test.
fn defines_test(text: &str) -> bool {
    text.lines().map(str::trim_start).any(|line| {
        let line = line.strip_prefix("async ").unwrap_or(line);
        line.starts_with("test")
            || line
                .strip_prefix("def ")
                .is_some_and(|name| name.starts_with("test") || name.starts_with("runTest"))
            // A class with a parent can get its tests from there.
            || line.starts_with("class ") && (line.contains("Test") || line.contains('('))
    })
}

fn read(
    root: &Path,
    folder: &str,
    files: &[String],
    output: &Output,
    report: &Path,
    used: &BTreeSet<String>,
    has_test: &dyn Fn(&str) -> bool,
) -> Result<(Vec<Location>, Value), String> {
    let place = shown(folder);
    let text = fs::read(report)
        .map_err(|_| format!("pytest wrote no report for {place}: {}", said(output)))?;
    let mut raw: Value = serde_json::from_slice(&text).map_err(|error| error.to_string())?;
    let mut found = Report::deserialize(&raw).map_err(|error| error.to_string())?;
    let is_used = |one: &Place| one.class.as_ref().is_some_and(|class| used.contains(class));
    found.left_out.retain(|one| !is_used(one));
    if let Some(raw) = raw.as_object_mut() {
        raw.remove("cases");
        raw.remove("ends");
    }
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
        .filter(|file| !ran.contains(*file) && !is_told(file) && has_test(file))
        .collect();
    findings.extend(silent.into_iter().map(|file| Location {
        file: file.clone(),
        line: None,
        rule: Some("test-not-run".to_owned()),
        message: Some("pytest ran no test of this file".to_owned()),
    }));
    // 5: pytest found no test, which is right when no file has one.
    let is_empty = found.exit == 5 && !files.iter().any(|file| has_test(file));
    if found.exit == 0 || is_empty || !findings.is_empty() {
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
        seen: Vec::new(),
    };
    let python = match python(run.root, &project.folder) {
        Ok(python) => python,
        Err(why) => return Ok(fault(why)),
    };
    let dir = run.dir.join(format!("py-test-{number}"));
    let mut tests = Tests::new(run.root, dir, &project.folder, python)?;
    let armed: Vec<&String> = changed
        .iter()
        .filter(|path| {
            let is_near = project.is_from_root || Path::new(path).starts_with(&project.folder);
            is_near && run.has_new_arm(path)
        })
        .collect();
    tests.has_arms = !armed.is_empty();
    if project.is_from_root {
        tests.first.push(run.root.to_owned());
    }
    let count = usize::try_from(lease.workers).unwrap_or(1);
    let alone = if tests.python.brings_pytest {
        BTreeMap::new()
    } else {
        alone(run.root, &project.tests)
    };
    let shared = project.tests.iter();
    let shared: Vec<String> = shared
        .filter(|path| !alone.values().any(|files| files.contains(path)))
        .cloned()
        .collect();
    let mut parts = parts(run.root, &shared, count);
    parts.retain(|files| !files.is_empty());
    parts.extend(alone.into_values());
    let starts: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(part, files)| (files, tests.dir.join(format!("report-{part}.json"))))
        .collect();
    let commands = starts
        .iter()
        .map(|(files, report)| tests.start(files, report));
    let ended = outputs(lease, commands.collect());
    let reports = reports(&starts);
    // Each run knows its own files only, and a class of one can be made of a class of another.
    let used = reports
        .iter()
        .flat_map(|report| report.used.iter().cloned());
    let used: BTreeSet<String> = used.collect();
    // A file of data can have the name of a test. One that lost all its tests still counts as a test.
    let has_test = |file: &str| {
        let now = git::read_project_file(run.root, file);
        let old = || {
            git::file_at(run.root, &run.loaded.base, file)
                .ok()
                .flatten()
        };
        let is_one =
            |bytes: Vec<u8>| String::from_utf8(bytes).map_or(true, |text| defines_test(&text));
        now.is_none_or(is_one) || old().is_some_and(is_one)
    };
    let mut told = Told::default();
    let mut log = Vec::new();
    for ((files, report), output) in starts.iter().zip(ended) {
        let output = output.map_err(|error| CheckError(format!("the tests of Python: {error}")))?;
        log.extend_from_slice(&output.stdout);
        log.extend_from_slice(&output.stderr);
        match read(
            run.root,
            &project.folder,
            files,
            &output,
            report,
            &used,
            &has_test,
        ) {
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
    let seen = match seen(&tests, &armed, lease)? {
        Ok(seen) => seen,
        Err(why) => {
            told.fault = told.fault.or(Some(why));
            Vec::new()
        }
    };
    if told.fault.is_none() && told.findings.is_empty() {
        let is_own = |path: &str| {
            let owner = owner_of(run.projects, path);
            owner.is_some_and(|one| one.folder == project.folder)
        };
        let cases = reports.into_iter().flat_map(|report| report.cases);
        let cases = cases.filter_map(|(file, line, name)| {
            let file = Path::new(&file).strip_prefix(run.root).ok()?.to_str()?;
            Some((file.to_owned(), line, name))
        });
        let collected = Collected {
            files: &project.tests,
            cases: cases.collect(),
        };
        let removed = removed::judge(run.loaded, &tests, &collected, &is_own, lease)?;
        told = Told {
            reports: told.reports,
            ..removed
        };
    }
    Ok(Ran { told, lcov, seen })
}

fn seen(
    tests: &Tests<'_>,
    files: &[&String],
    lease: &Booking<'_>,
) -> Result<Result<Vec<(String, Seen)>, String>, CheckError> {
    let data = tests.dir.join("coverage.data");
    if files.is_empty() || !data.exists() {
        return Ok(Ok(Vec::new()));
    }
    let script = tests.dir.join(ARMS);
    fs::write(&script, ARMS_TEXT).map_err(io)?;
    let target = tests.dir.join("arms.json");
    let mut command = tests.python();
    command.arg(script).arg(data).arg(&target);
    let mut paths = BTreeMap::new();
    for path in files {
        let full = tests.root.join(path);
        command.arg(&full);
        paths.insert(git::path_text(&full)?.to_owned(), (*path).clone());
    }
    let output = lease.output(command).map_err(io)?;
    let text = fs::read(&target).unwrap_or_default();
    let Ok(read) = serde_json::from_slice::<BTreeMap<String, Seen>>(&text) else {
        return Ok(Err(format!(
            "the cover of {} cannot be read: {}",
            shown(tests.folder),
            said(&output)
        )));
    };
    let named = read
        .into_iter()
        .filter_map(|(full, seen)| Some((paths.get(&full)?.clone(), seen)));
    Ok(Ok(named.collect()))
}

/// Coverage reads a name such as `[slug].py` as a pattern. A place more or less is no harm, because each file has its own answer.
fn as_pattern(path: &str) -> String {
    path.replace(['[', ']', '{', '}', '*', ','], "?")
}

fn cover(
    tests: &Tests<'_>,
    changed: &[String],
    lease: &Booking<'_>,
) -> Result<Result<Option<PathBuf>, String>, CheckError> {
    let own = |path: &&String| !tests.first.is_empty() || Path::new(path).starts_with(tests.folder);
    let files: Vec<String> = changed
        .iter()
        .filter(own)
        .filter_map(|path| {
            let full = tests.root.join(path);
            Some(as_pattern(git::path_text(&full).ok()?))
        })
        .collect();
    if files.is_empty() {
        return Ok(Ok(None));
    }
    let include = format!("--include={}", files.join(","));
    lines_of(tests, "lcov.info", &[include.into()], lease)
}

/// The cover of the runs of `tests` as lcov. The first call joins what each run wrote.
fn lines_of(
    tests: &Tests<'_>,
    name: &str,
    include: &[OsString],
    lease: &Booking<'_>,
) -> Result<Result<Option<PathBuf>, String>, CheckError> {
    let start = |args: &[OsString]| {
        let mut command = tests.command();
        command.args(args);
        lease.output(command).map_err(io)
    };
    if !tests.dir.join("coverage.data").exists() {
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
    }
    let lcov = tests.dir.join(name);
    let mut args: Vec<OsString> = vec![
        "lcov".into(),
        "-q".into(),
        tests.settings(),
        tests.data(),
        "-o".into(),
        lcov.clone().into_os_string(),
    ];
    args.extend_from_slice(include);
    let written = start(&args)?;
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

fn uncovered(
    run: &Verify<'_>,
    changed: &[String],
    lcovs: &[(String, PathBuf)],
    seen: &[(String, Seen)],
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
        let Some(code) = code_of(run.root, file) else {
            tell(file, 1, UNREAD);
            continue;
        };
        if code.has_only_types {
            continue;
        }
        let own = run.new_lines(file);
        let mut lines = own.filter_map(|line| Some((line, *code.lines.get(&line)?)));
        if let Some(hits) = hits.get(file) {
            let is_missed =
                |(line, start): &(u32, u32)| hits.get(line).or_else(|| hits.get(start)) == Some(&0);
            let seen: Vec<&Seen> = seen
                .iter()
                .filter(|(path, _)| path == file)
                .map(|(_, seen)| seen)
                .collect();
            let is_left_out = |line: u32| {
                let arm = code.arms.get(&line);
                arm.is_some_and(|arm| {
                    !seen.is_empty() && seen.iter().all(|one| one.is_missed(line, *arm))
                })
            };
            for (line, start) in lines {
                if is_missed(&(line, start)) || is_left_out(line) {
                    tell(file, line, UNCOVERED);
                }
            }
        } else if let Some((line, _)) = lines.next() {
            tell(file, line, NOT_LOADED);
        }
    }
    Ok(told)
}

struct Verify<'a> {
    loaded: &'a Loaded,
    root: &'a Path,
    dir: &'a Path,
    added: &'a Added,
    projects: &'a [Project],
    /// The new lines of each file that came from another path.
    moved: BTreeMap<String, BTreeSet<u32>>,
}

impl Verify<'_> {
    fn new_lines(&self, file: &str) -> impl Iterator<Item = u32> {
        let new = self.moved.get(file);
        let is_own = move |line: &&AddedLine| {
            line.path == *file && new.is_none_or(|new| new.contains(&line.line))
        };
        self.added.lines.iter().filter(is_own).map(|line| line.line)
    }

    fn has_new_arm(&self, file: &str) -> bool {
        code_of(self.root, file).is_some_and(|code| {
            !code.arms.is_empty()
                && self
                    .new_lines(file)
                    .any(|line| code.arms.contains_key(&line))
        })
    }
}

#[derive(Default)]
pub(crate) struct Verified {
    pub(crate) jobs: Vec<Job>,
    /// Lines that are no findings.
    pub(crate) notes: Vec<String>,
}

/// The jobs of `verify` for the Python projects that the change reaches.
pub(super) fn run(loaded: &Loaded, dir: &Path, added: &Added) -> Result<Verified, CheckError> {
    let wanted = wanted(loaded);
    if wanted.is_empty() {
        return Ok(Verified::default());
    }
    let projects = reached(loaded);
    let changed = changed_code(loaded, &projects);
    let run = &Verify {
        loaded,
        root: &loaded.root,
        dir,
        added,
        projects: &projects,
        moved: python_code::moved(loaded, &changed, is_source)?,
    };
    let folders: BTreeSet<&str> = projects.iter().map(|one| one.folder.as_str()).collect();
    let mut tested = Told::default();
    let mut lcovs = Vec::new();
    let mut notes = Vec::new();
    let mut seen = Vec::new();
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
            notes.extend(ran.told.note);
            seen.extend(ran.seen);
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
            None => uncovered(run, &changed, &lcovs, &seen)?,
        };
        done.push(answer_of(
            run.root,
            run.dir,
            jobs::PY_COVERED,
            &told,
            &changed,
        )?);
    }
    Ok(Verified { jobs: done, notes })
}
