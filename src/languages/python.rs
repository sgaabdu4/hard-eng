use super::{Files, Run, Told, Tools, agrees, python_version, report, switch_offs, text_of};
use crate::git;
use crate::report::Location;
use crate::work::{self, CheckError, TempFolder, io, path_args};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

pub(super) const TOOL: &str = "ruff";
const SOURCES: [&str; 3] = ["py", "pyi", "pyw"];
const SETTINGS: &str = include_str!("python-settings.toml");
pub(super) const MANIFEST: &str = "pyproject.toml";
const PACKAGES: &str = "requirements.txt";
pub(super) const PINNED: &str = ".python-version";
const OLDER_MANIFEST: &str = "setup.cfg";
const LINT_SETTINGS: [&str; 2] = ["ruff.toml", ".ruff.toml"];
/// The pins of asdf and mise, one tool in a line.
const TOOL_PINS: &str = ".tool-versions";
pub(super) const IMPORT_ORDER: &str = "I001";
/// Tools whose settings belong to a project: they install it, build it or say where its imports start.
const OWNERS: [&str; 8] = [
    "poetry",
    "uv",
    "pdm",
    "hatch",
    "flit",
    "pixi",
    "setuptools",
    "pyrefly",
];
const SORT_IMPORTS: [&str; 4] = ["check", "--fix-only", "--ignore-noqa", "--select=I001"];

pub(super) fn is_source(path: &str) -> bool {
    let ending = Path::new(path).extension().and_then(OsStr::to_str);
    ending.is_some_and(|ending| SOURCES.iter().any(|one| ending.eq_ignore_ascii_case(one)))
}

/// The file can name the lowest Python of a project.
pub(super) fn names_version(root: &Path, path: &str) -> bool {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let is_pins = name == TOOL_PINS;
    [MANIFEST, PINNED, OLDER_MANIFEST].contains(&name)
        || LINT_SETTINGS.contains(&name)
        || is_pins && of_tool_pins(root, folder).is_some()
}

/// The settings of Ruff for the lowest Python of a project. Without one its own default counts.
fn settings(lowest: Option<u32>) -> String {
    let target = lowest.map_or_else(String::new, |minor| {
        format!("target-version = \"py3{minor}\"\n")
    });
    SETTINGS.replacen("[tool.ruff]\n", &format!("[tool.ruff]\n{target}"), 1)
}

/// Each file that can hold the settings of pytest beside `pyproject.toml`, with the name of its part.
const TEST_SETTINGS: [(&str, &str); 4] = [
    ("pytest.ini", "pytest"),
    (".pytest.ini", "pytest"),
    ("tox.ini", "pytest"),
    (OLDER_MANIFEST, "tool:pytest"),
];

fn at<'a>(table: &'a toml::Table, path: &[&str]) -> Option<&'a toml::Value> {
    let (last, folders) = path.split_last()?;
    let mut inner = table;
    for name in folders {
        inner = inner.get(*name)?.as_table()?;
    }
    inner.get(*last)
}

/// The `pyproject.toml` of a folder.
pub(super) fn manifest(root: &Path, folder: &str) -> Result<Option<toml::Table>, String> {
    table_of(root, &crate::graph::join(folder, MANIFEST))
}

fn table_of(root: &Path, file: &str) -> Result<Option<toml::Table>, String> {
    let Some(text) = text_of(root, file) else {
        return Ok(None);
    };
    text.parse()
        .map(Some)
        .map_err(|error: toml::de::Error| format!("{file} is not TOML: {}", error.message()))
}

/// The lowest version that the settings of a folder name. The inner `None` is a range without a lowest one.
fn named_in(root: &Path, folder: &str) -> Result<Option<Option<u32>>, String> {
    let table = manifest(root, folder)?.unwrap_or_default();
    let text = |path: &[&str]| at(&table, path).and_then(toml::Value::as_str);
    let asked = text(&["project", "requires-python"])
        .or_else(|| text(&["tool", "poetry", "dependencies", "python"]));
    if let Some(asked) = asked {
        return python_version::of_range(asked).map(Some);
    }
    if let Some(asked) = of_older_manifest(root, folder)? {
        return python_version::of_range(&asked).map(Some);
    }
    if let Some(target) = text(&["tool", "ruff", "target-version"]) {
        return python_version::of_target(target).map(Some);
    }
    for name in LINT_SETTINGS {
        let table = table_of(root, &crate::graph::join(folder, name))?.unwrap_or_default();
        let target = table.get("target-version").and_then(toml::Value::as_str);
        if let Some(target) = target {
            return python_version::of_target(target).map(Some);
        }
    }
    Ok(None)
}

/// One value of a file with `[section]` lines.
fn of_sections(
    root: &Path,
    file: &str,
    (section, name): (&str, &str),
) -> Result<Option<String>, String> {
    let Some(text) = text_of(root, file) else {
        return Ok(None);
    };
    let mut settings = configparser::ini::Ini::new();
    settings.set_multiline(true);
    settings
        .read(text)
        .map_err(|error| format!("{file} cannot be read: {error}"))?;
    Ok(settings.get(section, name))
}

/// The folders and files in which the settings of pytest say that the tests are.
pub(super) fn test_paths(root: &Path, folder: &str) -> Option<Vec<String>> {
    let table = manifest(root, folder).ok().flatten().unwrap_or_default();
    let named = at(&table, &["tool", "pytest", "ini_options", "testpaths"])
        .or_else(|| at(&table, &["tool", "pytest", "testpaths"]));
    if let Some(list) = named.and_then(toml::Value::as_array) {
        let paths = list.iter().filter_map(toml::Value::as_str);
        return Some(paths.map(str::to_owned).collect());
    }
    let text = named.and_then(toml::Value::as_str).map(str::to_owned);
    let text = text.or_else(|| {
        TEST_SETTINGS.iter().find_map(|(file, section)| {
            let file = crate::graph::join(folder, file);
            of_sections(root, &file, (section, "testpaths"))
                .ok()
                .flatten()
        })
    });
    Some(text?.split_whitespace().map(str::to_owned).collect())
}

fn of_older_manifest(root: &Path, folder: &str) -> Result<Option<String>, String> {
    let file = crate::graph::join(folder, OLDER_MANIFEST);
    let asked = of_sections(root, &file, ("options", "python_requires"))?;
    Ok(asked.filter(|asked| !asked.trim().is_empty()))
}

/// A line can hold more than one version, and the first one counts. A word such as `system` names none.
fn of_tool_pins(root: &Path, folder: &str) -> Option<String> {
    let text = text_of(root, &crate::graph::join(folder, TOOL_PINS))?;
    text.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        let is_python = words.next() == Some("python");
        let is_version = |word: &&str| word.starts_with(|c: char| c.is_ascii_digit());
        let version = words.next().filter(is_version)?;
        is_python.then(|| version.to_owned())
    })
}

fn pinned_in(root: &Path, folder: &str) -> Option<Result<Option<u32>, String>> {
    let own = text_of(root, &crate::graph::join(folder, PINNED)).and_then(|text| {
        let mut lines = text.lines().map(str::trim);
        let version = lines.find(|line| line.starts_with(|c: char| c.is_ascii_digit()))?;
        Some(version.to_owned())
    });
    let version = own.or_else(|| of_tool_pins(root, folder))?;
    Some(python_version::of_range(&version))
}

/// The settings of a project on the way up win over each pin, such as `.python-version`, which names the version of one machine.
pub(super) fn lowest(root: &Path, folder: &str) -> Result<Option<u32>, String> {
    for folder in above(folder) {
        if let Some(found) = named_in(root, folder)? {
            return Ok(found);
        }
    }
    let pinned = above(folder).find_map(|folder| pinned_in(root, folder));
    pinned.unwrap_or(Ok(None))
}

/// A `pyproject.toml` that only holds settings of a formatter or another tool makes no project of its folder. One with a fault does, so that the fault is named.
fn names_project(root: &Path, folder: &str) -> bool {
    let Ok(found) = manifest(root, folder) else {
        return true;
    };
    let has_owner = found.is_some_and(|table| {
        let of_tool = |name: &&str| at(&table, &["tool", name]).is_some();
        ["project", "build-system"]
            .iter()
            .any(|key| table.contains_key(*key))
            || OWNERS.iter().any(of_tool)
    });
    has_owner
        || !matches!(named_in(root, folder), Ok(None))
        || of_tool_pins(root, folder).is_some()
        || git::is_project_file(root, &crate::graph::join(folder, PINNED))
}

/// A folder of programs with its own list of packages, in a repository that names no Python project above it.
fn has_own_packages(root: &Path, folder: &str) -> bool {
    let holds =
        |folder: &str, name: &str| git::is_project_file(root, &crate::graph::join(folder, name));
    let is_named = |folder: &str| {
        [MANIFEST, PINNED, PACKAGES]
            .iter()
            .any(|name| holds(folder, name))
    };
    let is_program = |name: &str| {
        name.ends_with(".py") && !name.starts_with("test_") && !name.ends_with("_test.py")
    };
    let entries = || {
        fs::read_dir(root.join(folder))
            .into_iter()
            .flatten()
            .flatten()
    };
    // The usual layout with the code in `app` has its packages in `.venv` beside the list.
    let has_environment = || {
        super::python_types::ENVIRONMENTS
            .iter()
            .any(|name| root.join(folder).join(name).join("pyvenv.cfg").is_file())
    };
    !folder.is_empty()
        && holds(folder, PACKAGES)
        && !above(folder).skip(1).any(is_named)
        && (entries().any(|entry| entry.file_name().to_str().is_some_and(is_program))
            || has_environment())
}

/// The first word of each import of the files.
fn imported(root: &Path, files: &[String]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for text in files.iter().filter_map(|path| super::text_of(root, path)) {
        for line in text.lines().map(str::trim) {
            let (names, is_list) = match (line.strip_prefix("import "), line.strip_prefix("from "))
            {
                (Some(names), _) => (names, true),
                (_, Some(names)) => (names, false),
                _ => continue,
            };
            let parts = names.split(',').take(if is_list { usize::MAX } else { 1 });
            let first = |part: &str| {
                let part = part.trim_start();
                let end = part.find(|one: char| !one.is_alphanumeric() && one != '_');
                part.get(..end.unwrap_or(part.len())).map(str::to_owned)
            };
            found.extend(parts.filter_map(first).filter(|name| !name.is_empty()));
        }
    }
    found
}

/// The first words of all modules at the root that the files import, also through one another.
pub(super) fn imported_from_root(
    root: &Path,
    files: &[String],
    all: &[String],
) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut next = imported(root, files);
    while !next.is_empty() {
        let is_new = |path: &&String| next.contains(module_of(path));
        let of_next: Vec<String> = all.iter().filter(is_new).cloned().collect();
        found.append(&mut next);
        next = imported(root, &of_next);
        next.retain(|name| !found.contains(name));
    }
    found
}

/// The first word of the import of a file, counted from the root.
pub(super) fn module_of(path: &str) -> &str {
    let first = path.split('/').next().unwrap_or(path);
    first.strip_suffix(".py").unwrap_or(first)
}

fn has_module(root: &Path, folder: &str, name: &str) -> bool {
    let place = root.join(folder).join(name);
    place.is_dir() || place.with_extension("py").is_file()
}

/// A project only by its own list of packages, and its code imports modules from the root of the repository.
pub(super) fn takes_from_root(root: &Path, folder: &str, files: &[String]) -> bool {
    let source = crate::graph::join(folder, "src");
    let is_outside = |name: &String| {
        has_module(root, "", name)
            && ![folder, &source]
                .iter()
                .any(|own| has_module(root, own, name))
    };
    !folder.is_empty()
        && !names_project(root, folder)
        && has_own_packages(root, folder)
        && imported(root, files).iter().any(is_outside)
}

/// The files at the root import modules from a folder with its own list of packages.
pub(super) fn takes_from(root: &Path, folder: &str, files: &[String]) -> bool {
    let first = folder.split('/').next().unwrap_or(folder);
    has_own_packages(root, folder) && imported(root, files).contains(first)
}

fn above(folder: &str) -> impl Iterator<Item = &str> {
    Path::new(folder).ancestors().filter_map(Path::to_str)
}

/// The files of each Python project: the nearest folder with a project or a pinned Python, or the root.
pub(super) fn projects(root: &Path, files: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut known: BTreeMap<String, bool> = BTreeMap::new();
    for file in files {
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
        let owner = above(folder)
            .find(|folder| {
                let is_known = known.get(*folder).copied();
                let is_project = is_known.unwrap_or_else(|| {
                    names_project(root, folder) || has_own_packages(root, folder)
                });
                known.insert((*folder).to_owned(), is_project);
                is_project
            })
            .unwrap_or("");
        found
            .entry(owner.to_owned())
            .or_default()
            .push(file.clone());
    }
    found
}

/// One start of Ruff: its folder, its settings and its files.
struct Start {
    folder: PathBuf,
    settings: PathBuf,
    files: Vec<String>,
}

fn starts(
    root: &Path,
    dir: &Path,
    job: &str,
    files: &[String],
) -> Result<Result<Vec<Start>, String>, CheckError> {
    let mut all = Vec::new();
    for (number, (owner, files)) in projects(root, files).into_iter().enumerate() {
        let lowest = match lowest(root, &owner) {
            Ok(lowest) => lowest,
            Err(why) => return Ok(Err(why)),
        };
        // Two jobs run at once, and a file that one of them writes is empty for a moment.
        let place = dir.join(format!("python-{job}-{number}"));
        fs::create_dir_all(&place).map_err(io)?;
        let settings = place.join(MANIFEST);
        fs::write(&settings, self::settings(lowest)).map_err(io)?;
        let inside = |file: String| match file.strip_prefix(&format!("{owner}/")) {
            Some(rest) if !owner.is_empty() => rest.to_owned(),
            _ => file,
        };
        all.push(Start {
            folder: root.join(&owner),
            settings,
            files: files.into_iter().map(inside).collect(),
        });
    }
    Ok(Ok(all))
}

impl Start {
    fn args(&self, command: &[&str]) -> Vec<OsString> {
        let mut args = work::os(command);
        args.push("--config".into());
        args.push(self.settings.clone().into_os_string());
        args.extend(work::os(&[
            "--no-cache",
            "--no-force-exclude",
            "--no-respect-gitignore",
        ]));
        args.extend(path_args(&self.files));
        args
    }
}

#[derive(Deserialize)]
struct Found {
    code: Option<String>,
    filename: String,
    location: Option<Place>,
    message: String,
}

#[derive(Deserialize)]
struct Place {
    row: u32,
}

fn judge(
    run: &Run<'_>,
    files: &Files,
    tools: &Tools<'_, '_>,
    command: &[&str],
) -> Result<Told, CheckError> {
    let job = command.first().copied().unwrap_or_default();
    let starts = match starts(run.root, run.dir, job, &files.judged)? {
        Ok(starts) => starts,
        Err(why) => return Ok(Told::fault(why)),
    };
    let mut told = Told::default();
    for start in starts {
        let mut program = tools.command(TOOL, &start.folder)?;
        program.args(start.args(command));
        let output = tools.output(TOOL, program)?;
        // Ruff ends the format check with 2 when it cannot read the syntax of a file, and lists the file.
        let read = report::<Vec<Found>>(TOOL, &output, &[0, 1, 2]);
        let (found, raw) = match read {
            Ok(read) => read,
            Err(_) if output.status.code() == Some(2) => {
                let why = report::<Value>(TOOL, &output, &[0, 1]).err();
                return Ok(Told::fault(why.unwrap_or_default()));
            }
            Err(why) => return Ok(Told::fault(why)),
        };
        if let Err(why) = agrees(TOOL, &output, found.len()) {
            return Ok(Told::fault(why));
        }
        for one in found {
            let Ok(file) = Path::new(&one.filename).strip_prefix(run.root) else {
                return Ok(Told::fault(format!(
                    "{TOOL} names a file outside the project"
                )));
            };
            told.findings.push(Location {
                file: git::path_text(file)?.to_owned(),
                line: one.location.map(|place| place.row),
                rule: Some(one.code.unwrap_or_else(|| "syntax".to_owned())),
                message: Some(one.message),
            });
        }
        told.reports.push(raw);
    }
    Ok(told)
}

pub(super) fn format(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let command = ["format", "--check", "--output-format", "json"];
    let mut told = judge(run, files, tools, &command)?;
    told.findings
        .extend(switch_offs::added(run, files, &switch_offs::PYTHON_FORMAT)?);
    Ok(told)
}

pub(super) fn lint(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let command = [
        "check",
        "--no-fix",
        "--ignore-noqa",
        "--output-format",
        "json",
    ];
    let mut told = judge(run, files, tools, &command)?;
    told.findings
        .extend(switch_offs::added(run, files, &switch_offs::PYTHON)?);
    Ok(told)
}

pub(super) fn write_format(
    program: &Path,
    root: &Path,
    files: &[String],
) -> Result<Result<String, String>, CheckError> {
    let place = TempFolder::create("hard-eng-format")?;
    let starts = match starts(root, place.path(), "format", files)? {
        Ok(starts) => starts,
        Err(why) => return Ok(Err(why)),
    };
    let read = |file: &String| git::read_project_file(root, file);
    let before: Vec<_> = files.iter().map(read).collect();
    for start in starts {
        for step in [&SORT_IMPORTS[..], &["format"]] {
            let mut command = work::tool_command(program, &start.folder);
            command.args(start.args(step));
            let output = command.output().map_err(io)?;
            if !output.status.success() {
                let said = [output.stdout, output.stderr].concat();
                let said = crate::check::escaped_output(&said);
                return Ok(Err(said.trim_end().to_owned()));
            }
        }
    }
    let changed = files
        .iter()
        .zip(before)
        .filter(|(file, before)| read(file) != *before)
        .count();
    Ok(Ok(format!(
        "hard-eng format: {changed} Python files changed ({} files judged)",
        files.len()
    )))
}

#[test]
fn two_jobs_of_one_run_share_no_settings_file() -> Result<(), Box<dyn std::error::Error>> {
    let place = std::env::temp_dir().join(format!("hard-eng-settings-{}", std::process::id()));
    fs::create_dir_all(&place)?;
    let files = ["app.py".to_owned()];
    fs::write(
        place.join(MANIFEST),
        "[project]\nrequires-python = \">=3.12\"\n",
    )?;
    let mut all = BTreeSet::new();
    for job in ["check", "format"] {
        let starts = starts(&place, &place, job, &files).map_err(|error| error.0)??;
        all.extend(starts.into_iter().map(|start| start.settings));
    }
    fs::remove_dir_all(&place)?;
    assert_eq!(all.len(), 2, "{all:?}");
    Ok(())
}
