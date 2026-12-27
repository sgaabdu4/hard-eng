use super::before::{Before, Was, leave_old};
use super::{Files, Run, Told, Tools, agrees, python_version, report, switch_offs, text_of};
use crate::git;
use crate::report::Location;
use crate::work::{self, CheckError, io, path_args};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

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
const UNFORMATTED: &str = "unformatted";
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

pub(super) fn at<'a>(table: &'a toml::Table, path: &[&str]) -> Option<&'a toml::Value> {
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

pub(super) fn table_of(root: &Path, file: &str) -> Result<Option<toml::Table>, String> {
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

/// The words of one setting of pytest.
fn test_setting(root: &Path, folder: &str, name: &str) -> Option<Vec<String>> {
    let table = manifest(root, folder).ok().flatten().unwrap_or_default();
    let named = at(&table, &["tool", "pytest", "ini_options", name])
        .or_else(|| at(&table, &["tool", "pytest", name]));
    if let Some(list) = named.and_then(toml::Value::as_array) {
        let words = list.iter().filter_map(toml::Value::as_str);
        return Some(words.map(str::to_owned).collect());
    }
    let text = named.and_then(toml::Value::as_str).map(str::to_owned);
    let text = text.or_else(|| {
        TEST_SETTINGS.iter().find_map(|(file, section)| {
            let file = crate::graph::join(folder, file);
            of_sections(root, &file, (section, name)).ok().flatten()
        })
    });
    Some(text?.split_whitespace().map(str::to_owned).collect())
}

/// The folders and files in which the settings of pytest say that the tests are.
pub(super) fn test_paths(root: &Path, folder: &str) -> Option<Vec<String>> {
    test_setting(root, folder, "testpaths")
}

/// The names that the nearest settings of pytest give to test files, and where these are.
#[derive(Default)]
pub(super) struct OwnTests {
    pub(super) names: Vec<String>,
    pub(super) folder: String,
    pub(super) places: Vec<String>,
}

pub(super) fn own_tests(root: &Path, folder: &str) -> OwnTests {
    let mut found = above(folder).filter_map(|one| {
        Some(OwnTests {
            names: test_setting(root, one, "python_files")?,
            folder: one.to_owned(),
            places: test_paths(root, one).unwrap_or_default(),
        })
    });
    found.next().unwrap_or_default()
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

pub(super) fn has_module(root: &Path, folder: &str, name: &str) -> bool {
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
        crate::private::closed_folder(&place).map_err(io)?;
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
    files: &[String],
    tools: &Tools<'_, '_>,
    command: &[&str],
) -> Result<Told, CheckError> {
    let job = command.first().copied().unwrap_or_default();
    let starts = match starts(run.root, run.dir, job, files)? {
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

/// Starts Ruff in a folder.
type Ruff<'a> = &'a dyn Fn(&Path, Vec<OsString>) -> Result<Output, CheckError>;

fn write_all(
    run: &Run<'_>,
    ruff: Ruff<'_>,
    (job, step): (&str, &[&str]),
    files: &[String],
) -> Result<Result<(), String>, CheckError> {
    let starts = match starts(run.root, run.dir, job, files)? {
        Ok(starts) => starts,
        Err(why) => return Ok(Err(why)),
    };
    for start in starts {
        let output = ruff(&start.folder, start.args(step))?;
        if !output.status.success() {
            let said = [output.stdout, output.stderr].concat();
            let said = crate::git::escaped(&said);
            return Ok(Err(said.trim_end().to_owned()));
        }
    }
    Ok(Ok(()))
}

/// The texts of the copy after `step`, by their path there. A file that Ruff cannot read stays as it is.
fn after(
    run: &Run<'_>,
    before: &Before,
    ruff: Ruff<'_>,
    (job, step): (&str, &[&str]),
    texts: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, CheckError> {
    for (path, text) in texts {
        before.write(path, text)?;
    }
    let paths: Vec<String> = texts.keys().cloned().collect();
    let _ = write_all(&before.run(run), ruff, (job, step), &paths)?;
    let read = |path: String| Some((text_of(&before.root, &path)?, path));
    let found = paths.into_iter().filter_map(read);
    Ok(found.map(|(text, path)| (path, text)).collect())
}

fn old_texts(before: &Before) -> BTreeMap<String, String> {
    let files = before.files.values();
    files
        .filter(|was| was.is_changed && is_source(&was.path))
        .map(|was| (was.path.clone(), was.text.clone()))
        .collect()
}

/// A change can hold the format of the file or of a part of it too. Then the old text in that form is the one to ask.
pub(super) fn follow_format(
    run: &Run<'_>,
    before: &mut Before,
    tools: &Tools<'_, '_>,
    job: &str,
) -> Result<(), CheckError> {
    let ruff = |folder: &Path, args: Vec<OsString>| in_tools(tools, folder, args);
    let step: (&str, &[&str]) = (job, &["format"]);
    let tidy = after(run, before, &ruff, step, &old_texts(before))?;
    let mut mixed = BTreeMap::new();
    for was in before.files.values() {
        if let Some(tidy) = tidy.get(&was.path) {
            let text = git::blended(&was.text, tidy, &was.now);
            mixed.insert(was.path.clone(), text);
        }
    }
    let read = after(run, before, &ruff, step, &mixed)?;
    for was in before.files.values_mut().filter(|was| was.is_changed) {
        let added = |text: &str| git::inserted_lines(text, &was.now).len();
        // A mixture that is no more the same code has another text in the format.
        let is_right = read.get(&was.path) == tidy.get(&was.path);
        if let Some(text) = mixed.remove(&was.path).filter(|_| is_right) {
            was.text = text;
        } else if let Some(text) = tidy.get(&was.path)
            && added(text) < added(&was.text)
        {
            was.text.clone_from(text);
        }
    }
    for was in before.files.values().filter(|was| was.is_changed) {
        before.write(&was.path, &was.text)?;
    }
    Ok(())
}

fn in_tools(
    tools: &Tools<'_, '_>,
    folder: &Path,
    args: Vec<OsString>,
) -> Result<Output, CheckError> {
    let mut program = tools.command(TOOL, folder)?;
    program.args(args);
    tools.output(TOOL, program)
}

/// The changed lines that miss the format, for each file that missed it before the change too.
fn unformatted(
    run: &Run<'_>,
    before: &Before,
    ruff: Ruff<'_>,
) -> Result<BTreeMap<String, Vec<u32>>, CheckError> {
    const STEP: (&str, &[&str]) = ("format-before", &["format"]);
    let old = after(run, before, ruff, STEP, &old_texts(before))?;
    let loose = before.files.iter().filter_map(|(file, was)| {
        let tidy = old.get(&was.path)?;
        (*tidy != was.text).then_some((file, was, tidy))
    });
    let loose: Vec<(&String, &Was, &String)> = loose.collect();
    let now = loose
        .iter()
        .map(|(_, was, _)| (was.path.clone(), was.now.clone()));
    let now = after(run, before, ruff, STEP, &now.collect())?;
    let mut found = BTreeMap::new();
    for (file, was, old_tidy) in loose {
        let tidy = now.get(&was.path).unwrap_or(&was.now);
        // A file with an indent of its own keeps it on a changed line.
        let has_own_indent =
            missed(&was.text, old_tidy, false) != missed(&was.text, old_tidy, true);
        let missed = missed(&was.now, tidy, has_own_indent);
        let changed = git::inserted_lines(&was.text, &was.now);
        found.insert(
            file.clone(),
            changed.intersection(&missed).copied().collect(),
        );
    }
    Ok(found)
}

/// The lines with a text that the format has otherwise.
fn missed(text: &str, tidy: &str, any_indent: bool) -> BTreeSet<u32> {
    let plain = |text: &str| {
        let lines = text.lines().map(|line| match any_indent {
            true => line.trim_start(),
            false => line,
        });
        lines.map(|line| format!("{line}\n")).collect::<String>()
    };
    let mut found = git::inserted_lines(&plain(tidy), &plain(text));
    let is_empty = |line: &str| line.trim().is_empty();
    for (line, number) in text.lines().zip(1..) {
        if is_empty(line) {
            found.remove(&number);
        }
    }
    found
}

pub(super) fn format(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let command = ["format", "--check", "--output-format", "json"];
    let mut told = judge(run, &files.judged, tools, &command)?;
    let named: BTreeSet<&str> = told.findings.iter().map(|one| one.file.as_str()).collect();
    if let Some(before) = Before::of(run, &named)? {
        let ruff = |folder: &Path, args: Vec<OsString>| in_tools(tools, folder, args);
        let mut own = unformatted(run, &before, &ruff)?;
        for mut one in std::mem::take(&mut told.findings) {
            // A file that cannot be read has the rule of its syntax.
            let is_format = one.rule.as_deref() == Some(UNFORMATTED);
            match own.remove(&one.file).filter(|_| is_format) {
                Some(lines) if lines.is_empty() => told.old.push(one),
                Some(lines) => {
                    one.line = lines.first().copied();
                    told.findings.push(one);
                }
                None => told.findings.push(one),
            }
        }
    }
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
    let mut told = judge(run, &files.judged, tools, &command)?;
    leave_old(run, &mut told, |run, before| {
        follow_format(run, before, tools, "lint-before")?;
        Ok(judge(&before.run(run), &before.paths(), tools, &command)?.findings)
    })?;
    told.findings
        .extend(switch_offs::added(run, files, &switch_offs::PYTHON)?);
    Ok(told)
}

/// From the last line up, so that no line above moves. One start can also write the lines above that belong to the same statement.
fn format_lines(
    run: &Run<'_>,
    ruff: Ruff<'_>,
    file: &String,
    lines: &[u32],
) -> Result<Result<(), String>, CheckError> {
    let mut end = u32::MAX;
    for line in lines.iter().rev().filter(|line| **line > 0) {
        if *line >= end {
            continue;
        }
        let range = format!("--range={line}-{}", line + 1);
        let before = text_of(run.root, file).unwrap_or_default();
        let step = ("format", &["format", range.as_str()][..]);
        if let Err(why) = write_all(run, ruff, step, std::slice::from_ref(file))? {
            return Ok(Err(why));
        }
        let now = text_of(run.root, file).unwrap_or_default();
        end = *line;
        let mut both = before.lines().zip(now.lines()).zip(1..);
        if let Some((_, first)) = both.find(|((old, new), _)| old != new) {
            end = end.min(first);
        }
    }
    Ok(Ok(()))
}

/// Writes the format of whole files, and of the changed lines only in a file that missed it before.
pub(super) fn write_format(
    run: &Run<'_>,
    program: &Path,
    files: &[String],
) -> Result<Result<String, String>, CheckError> {
    let ruff = |folder: &Path, args: Vec<OsString>| {
        let mut command = work::tool_command(program, folder);
        crate::booking::output(command.args(args), std::process::Stdio::null()).map_err(io)
    };
    let read = |file: &String| git::read_project_file(run.root, file);
    let texts: Vec<_> = files.iter().map(read).collect();
    let named: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut loose = BTreeMap::new();
    let mut unsorted = BTreeSet::new();
    if let Some(before) = Before::of(run, &named)? {
        loose = unformatted(run, &before, &ruff)?;
        let old = old_texts(&before);
        let sorted = after(run, &before, &ruff, ("sort-before", &SORT_IMPORTS), &old)?;
        let is_unsorted = |was: &Was| sorted.get(&was.path) != old.get(&was.path);
        let all = before.files.iter().filter(|(_, was)| is_unsorted(was));
        unsorted.extend(all.map(|(file, _)| file.clone()));
    }
    let of = |is_wanted: &dyn Fn(&String) -> bool| -> Vec<String> {
        files
            .iter()
            .filter(|file| is_wanted(file))
            .cloned()
            .collect()
    };
    let whole = of(&|file| !loose.contains_key(file));
    let sorted = of(&|file| !loose.contains_key(file) || !unsorted.contains(file));
    for (file, lines) in &loose {
        if let Err(why) = format_lines(run, &ruff, file, lines)? {
            return Ok(Err(why));
        }
    }
    for (step, files) in [(&SORT_IMPORTS[..], &sorted), (&["format"], &whole)] {
        if let Err(why) = write_all(run, &ruff, ("format", step), files)? {
            return Ok(Err(why));
        }
    }
    let changed = files
        .iter()
        .zip(texts)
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
