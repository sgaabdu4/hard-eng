//! What only the whole project can tell: unused code, copied code, files that import each other in a circle, and packages that the lists do not tell truly.

use super::before::{old_texts, put};
use super::python::{self, MANIFEST, is_source, projects};
use super::python_circles::{Edges, circles, new_circles};
use super::python_code::{self, is_test_file, named_tests};
use super::python_types::{installed, needs_packages};
use super::{Files, NAMED, Run, Told, Tools, is_generated, is_in_pack, report, some, text_of};
use crate::git::{self, EMPTY_TREE};
use crate::graph::{join, shown};
use crate::private::PrivateFolder;
use crate::report::Location;
use crate::work::{self, CheckError, has_modules_folder, io, path_args};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

const COPIES: &str = "jscpd";
/// Two tests can say the same, as in the other languages.
const TESTS: &str =
    "**/test/**,**/tests/**,**/tests.py,**/conftest.py,**/test_*.py,**/*_test.py,**/*.test.py";
/// Fewer equal lines that do something are no copy.
const LEAST: usize = 5;
const UNUSED: &str = "vulture";
/// `py-lint` names it.
const LINTED: &str = "unused-import";
const LISTED: &str = "deptry";
/// The pinned packages that deptry itself needs.
const OF_LISTED: [&str; 4] = [LISTED, "click", "packaging", "requirements-parser"];
pub(super) const TOOLS: [&str; 7] = [
    python::TOOL,
    COPIES,
    UNUSED,
    LISTED,
    "click",
    "packaging",
    "requirements-parser",
];
const UNUSED_TEXT: &str = include_str!("python-unused.py");
const LISTED_TEXT: &str = include_str!("python-packages.py");
/// The lowest Python that starts the pinned packages.
const LOWEST: u32 = 11;
/// A larger file holds data, and no settings that a person wrote.
const LARGEST: usize = 256 * 1024;
/// Endings of the files that can name a function or a package that a program starts.
const SETTINGS: [&str; 13] = [
    "cfg", "conf", "env", "html", "ini", "j2", "jinja", "json", "service", "sh", "toml", "yaml",
    "yml",
];
/// The parts of a manifest that only list packages.
const LISTS: [&str; 13] = [
    "build-system",
    "dependencies",
    "dependency-groups",
    "deptry",
    "description",
    "dev-dependencies",
    "group",
    "keywords",
    "name",
    "optional-dependencies",
    "override-dependencies",
    "constraint-dependencies",
    "sources",
];
/// The names that the tool of a database asks each step for.
const OF_STEPS: [&str; 7] = [
    "Migration",
    "branch_labels",
    "depends_on",
    "down_revision",
    "downgrade",
    "revision",
    "upgrade",
];

pub(super) fn is_input(_: &Path, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let is_plain_list =
        name.starts_with("requirements") && (name.ends_with(".txt") || name.ends_with(".in"));
    path.ends_with(".py") || name == MANIFEST || is_plain_list
}

/// One fault, and the name that it has in each version of the file.
pub(super) struct Fault {
    pub(super) place: Location,
    pub(super) name: String,
    /// The project whose list is wrong. It is one fault, whichever of its files uses the package.
    pub(super) owner: Option<String>,
}

struct Copy {
    sides: [Side; 2],
    lines: u32,
}

#[derive(Deserialize)]
struct Side {
    name: String,
    start: u32,
    end: u32,
}

/// The Python files and the lists of packages, now or at the base, in a folder of their own.
struct Project {
    folder: PrivateFolder,
    sources: Vec<String>,
}

#[derive(Default)]
struct Answers {
    faults: Vec<Fault>,
    copies: Vec<Copy>,
    imports: Edges,
    reports: Vec<Value>,
    notes: Vec<String>,
}

fn is_list(path: &str) -> bool {
    let ending = path.rsplit_once('.').map(|(_, ending)| ending);
    ending.is_some_and(|ending| ["toml", "txt", "in", "cfg"].contains(&ending))
}

/// A file beside the tests that helps them.
fn is_help(path: &str) -> bool {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    name == "conftest.py" || folder.split('/').any(|one| one == "tests" || one == "test")
}

/// A comment that switches jscpd or deptry off says nothing here.
fn without_switch_offs(text: &str) -> String {
    let line = |line: &str| match line.split_once('#') {
        Some((code, said)) => {
            let said = said.replace("jscpd", "-----").replace("deptry", "------");
            format!("{code}#{said}")
        }
        None => line.to_owned(),
    };
    text.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

impl Project {
    fn of(files: impl Iterator<Item = (String, Vec<u8>)>) -> Result<Project, CheckError> {
        let folder = PrivateFolder::create(&git::temp_dir(), "hard-eng-whole").map_err(io)?;
        let mut sources = Vec::new();
        for (path, bytes) in files {
            if path.ends_with(".py") {
                let text = String::from_utf8(bytes).map(|text| without_switch_offs(&text));
                // Pyrefly and Ruff tell a file that is no text.
                let Ok(text) = text else {
                    continue;
                };
                put(folder.path(), &path, text.as_bytes())?;
                sources.push(path);
            } else {
                put(folder.path(), &path, &bytes)?;
            }
        }
        Ok(Project { folder, sources })
    }

    fn root(&self) -> &Path {
        self.folder.path()
    }
}

fn is_read(path: &str) -> bool {
    (path.ends_with(".py") || is_list(path)) && !has_modules_folder(path) && !is_in_pack(path)
}

fn now(run: &Run<'_>) -> Result<Project, CheckError> {
    let files = run.files(is_read).into_iter();
    Project::of(
        files
            .filter_map(|path| Some((git::read_project_file(run.root, &path)?, path)))
            .map(|(bytes, path)| (path, bytes)),
    )
}

fn before(run: &Run<'_>) -> Result<Project, CheckError> {
    let changed: BTreeSet<&str> = run.changes.iter().map(|one| one.path.as_str()).collect();
    let same = run.files(|path| is_read(path) && !changed.contains(path));
    let same = same
        .into_iter()
        .filter_map(|path| Some((git::read_project_file(run.root, &path)?, path)))
        .map(|(bytes, path)| (path, bytes));
    let texts = old_texts(run)?;
    let old = texts.held.iter().filter(|(path, _)| is_read(path));
    Project::of(same.chain(old.map(|(path, bytes)| (path.clone(), bytes.clone()))))
}

fn is_new(python: &Path, root: &Path) -> bool {
    super::python_tests::minor_of(python, root).is_some_and(|minor| minor >= LOWEST)
}

/// The Python that starts the pinned packages. It loads no file of the project.
fn python(root: &Path, owners: &[&String]) -> Result<PathBuf, String> {
    let of_project = owners.iter().filter_map(|owner| installed(root, owner));
    let own = of_project.map(|found| found.environment.join("bin/python"));
    let machine = std::iter::once(PathBuf::from("python3")).chain(
        (LOWEST..=15)
            .rev()
            .map(|minor| PathBuf::from(format!("python3.{minor}"))),
    );
    own.chain(machine).find(|program| is_new(program, root)).ok_or_else(|| {
        format!("the unused code of Python needs Python 3.{LOWEST} or a newer one, and this machine has none that starts as python3. Next step: install Python 3.{LOWEST}")
    })
}

/// The folder of a pinned package of Python, which holds its first file in a folder of its own.
fn package(tools: &Tools<'_, '_>, name: &str) -> Result<PathBuf, CheckError> {
    let file = tools.program(name)?;
    let folder = file.parent().and_then(Path::parent);
    folder
        .map(Path::to_owned)
        .ok_or_else(|| CheckError(format!("{name} has no folder")))
}

#[derive(Deserialize)]
struct Unused {
    found: Vec<UnusedName>,
    unread: Vec<Unread>,
    texts: Vec<String>,
}

#[derive(Deserialize)]
struct UnusedName {
    file: String,
    line: u32,
    rule: String,
    name: String,
}

#[derive(Deserialize)]
struct Unread {
    file: String,
}

fn said_of(rule: &str, name: &str) -> String {
    match rule {
        "unreachable-code" => format!("no run reaches this code: {name}. Delete it"),
        "used-by-tests-only" => {
            format!("only tests use {name}. Delete it, or move it to the tests")
        }
        "unused-variable" => {
            format!(
                "nothing uses {name}. Delete it, or start its name with _ where Python needs one"
            )
        }
        _ => format!("nothing uses {name}. Delete it"),
    }
}

fn unused(
    run: &Run<'_>,
    tools: &Tools<'_, '_>,
    python: &Path,
    project: &Project,
) -> Result<Result<(Unused, Value), String>, CheckError> {
    let script = run.dir.join("py-whole-unused.py");
    fs::write(&script, UNUSED_TEXT).map_err(io)?;
    let asked = run.dir.join("py-whole-files.json");
    let tests = named_tests(run.root, &project.sources);
    let sources = project.sources.iter();
    let helps: Vec<&String> = sources.filter(|path| is_help(path)).collect();
    let list = json!({"files": project.sources, "named_tests": tests, "helps": helps}).to_string();
    fs::write(&asked, list).map_err(io)?;
    let mut command = work::tool_command(python, project.root());
    command
        .args(["-I", "-S", "-B"])
        .arg(&script)
        .arg(package(tools, UNUSED)?)
        .arg(project.root())
        .arg(&asked);
    let output = tools.output(UNUSED, command)?;
    Ok(report::<Unused>(UNUSED, &output, &[0]))
}

/// The words of the settings files: what stands in a page counts alone, and in each other file only as a part of a path, such as `shop.app:serve`.
struct Words {
    paths: BTreeSet<String>,
    names: BTreeSet<String>,
}

fn parts(word: &str) -> impl Iterator<Item = &str> {
    word.split(['.', ':']).filter(|part| !part.is_empty())
}

/// The manifest with no list of packages in it.
fn without_lists(value: &mut toml::Table) {
    value.retain(|key, _| !LISTS.contains(&key));
    for (_, below) in value.iter_mut() {
        if let Some(table) = below.as_table_mut() {
            without_lists(table);
        }
    }
}

fn words(run: &Run<'_>, texts: &[String]) -> Words {
    let mut found = Words {
        paths: BTreeSet::new(),
        names: BTreeSet::new(),
    };
    let is_word = |one: char| one.is_alphanumeric() || "_-.:".contains(one);
    let is_settings = |path: &str| {
        let name = path.rsplit('/').next().unwrap_or(path);
        let ending = name.rsplit_once('.').map(|(_, ending)| ending);
        !has_modules_folder(path)
            && !is_in_pack(path)
            && !name.contains("lock")
            && ending.is_none_or(|ending| SETTINGS.contains(&ending))
    };
    for path in run.files(is_settings) {
        let Some(mut text) = text_of(run.root, &path).filter(|text| text.len() <= LARGEST) else {
            continue;
        };
        if path.rsplit('/').next() == Some(MANIFEST)
            && let Ok(mut table) = text.parse::<toml::Table>()
        {
            without_lists(&mut table);
            text = json!(table).to_string();
        }
        let is_page = [".html", ".j2", ".jinja"]
            .iter()
            .any(|ending| path.ends_with(ending));
        for word in text.split(|one| !is_word(one)) {
            found.names.extend(parts(word).map(plain));
            if is_page || word.contains(['.', ':']) {
                found.paths.extend(parts(word).map(str::to_owned));
            }
        }
    }
    for word in texts {
        found.names.extend(parts(word).map(plain));
        if word.contains(['.', ':']) {
            found.paths.extend(parts(word).map(str::to_owned));
        }
    }
    found
}

/// The name of a package as the index of Python compares it.
fn plain(name: &str) -> String {
    name.to_ascii_lowercase().replace(['_', '.'], "-")
}

/// Another program asks for the name: the tool of a database, or the settings that Django loads.
fn is_asked(root: &Path, one: &UnusedName) -> bool {
    let name = one.file.rsplit('/').next().unwrap_or_default();
    let is_constant = one.name.chars().all(|sign| !sign.is_lowercase());
    let is_settings = one
        .file
        .split('/')
        .any(|part| part == "settings" || part.starts_with("settings") && part == name);
    python_code::is_settings(root, &one.file)
        || is_settings && is_constant
        || OF_STEPS.contains(&one.name.as_str())
            && python_code::code_of(root, &one.file).is_some_and(|code| code.is_migration)
}

#[derive(Deserialize)]
struct Copies {
    duplicates: Vec<Duplicate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Duplicate {
    first_file: Side,
    second_file: Side,
    lines: u32,
}

fn copies(
    run: &Run<'_>,
    tools: &Tools<'_, '_>,
    project: &Project,
) -> Result<Result<Vec<Copy>, String>, CheckError> {
    let place = run.dir.join("py-whole-copies");
    let mut command = tools.command(COPIES, project.root())?;
    let mut own = named_tests(run.root, &project.sources);
    own.retain(|path| !is_test_file(path));
    own.push(TESTS.to_owned());
    command
        .args(work::os(&[
            ".",
            "--format=python",
            "--reporters=json",
            "--silent",
            "--no-gitignore",
            "--max-lines=1000000",
            "--max-size=100mb",
            "--ignore",
            &own.join(","),
        ]))
        .arg("--output")
        .arg(&place);
    let output = tools.output(COPIES, command)?;
    if !output.status.success() {
        let said = crate::check::escaped_output(&output.stderr);
        return Ok(Err(format!(
            "{COPIES} ended with {}: {}",
            output.status,
            said.trim()
        )));
    }
    let text = fs::read(place.join("jscpd-report.json")).map_err(io)?;
    let read: Copies = match serde_json::from_slice(&text) {
        Ok(read) => read,
        Err(error) => {
            return Ok(Err(format!(
                "the report of {COPIES} has another form: {error}"
            )));
        }
    };
    let mut working = BTreeMap::new();
    let mut found = Vec::new();
    for one in read.duplicates {
        let side = &one.first_file;
        if !working.contains_key(&side.name) {
            let text = fs::read_to_string(project.root().join(&side.name)).map_err(io)?;
            working.insert(side.name.clone(), python_code::working_lines(&text));
        }
        if working[&side.name].range(side.start..=side.end).count() >= LEAST {
            found.push(Copy {
                sides: [one.first_file, one.second_file],
                lines: one.lines,
            });
        }
    }
    Ok(Ok(found))
}

fn imports(
    run: &Run<'_>,
    tools: &Tools<'_, '_>,
    project: &Project,
    owners: &BTreeMap<String, Vec<String>>,
) -> Result<Result<Edges, String>, CheckError> {
    let settings = run.dir.join("py-whole-ruff.toml");
    let starts: BTreeSet<String> = owners
        .keys()
        .map(String::as_str)
        .chain([""])
        .flat_map(|owner| [owner.to_owned(), join(owner, "src")])
        .collect();
    let starts: Vec<PathBuf> = starts.iter().map(|one| project.root().join(one)).collect();
    fs::write(&settings, format!("src = {}\n", json!(starts))).map_err(io)?;
    let mut command = tools.command(python::TOOL, project.root())?;
    command
        .args(work::os(&[
            "analyze",
            "graph",
            "--preview",
            "--type-checking-imports",
        ]))
        .arg("--config")
        .arg(&settings)
        .args(path_args(&[".".to_owned()]));
    let output = tools.output(python::TOOL, command)?;
    Ok(report::<Edges>(python::TOOL, &output, &[0]).map(|(edges, _)| edges))
}

#[derive(Deserialize)]
struct Packages {
    found: Vec<Listed>,
    asked_for: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct Listed {
    error: Code,
    module: String,
    location: Spot,
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

#[derive(Deserialize)]
struct Spot {
    file: String,
    line: Option<u32>,
}

/// A module of the repository that Python finds beside the file or above it.
fn is_own(root: &Path, file: &str, module: &str) -> bool {
    let first = module.split('.').next().unwrap_or(module);
    let above = Path::new(file).ancestors().skip(1).filter_map(Path::to_str);
    above.into_iter().any(|folder| {
        [folder.to_owned(), join(folder, "src")]
            .iter()
            .any(|folder| {
                let place = root.join(folder).join(first);
                place.is_dir() || place.with_extension("py").is_file()
            })
    })
}

/// A script that names its own packages in its first lines.
fn lists_itself(root: &Path, file: &str) -> bool {
    let text = fs::read_to_string(root.join(file)).unwrap_or_default();
    text.lines().any(|line| line.trim_end() == "# /// script")
}

/// The line of the list that names the package.
fn line_of(root: &Path, file: &str, package: &str) -> Option<u32> {
    let text = fs::read_to_string(root.join(file)).ok()?;
    let is_part = |one: char| one.is_alphanumeric() || "-_.".contains(one);
    let names = |line: &str| {
        line.split(|one| !is_part(one))
            .any(|word| plain(word) == plain(package))
    };
    let mut lines = text.lines().zip(1..);
    lines
        .find(|(line, _)| names(line))
        .map(|(_, number)| number)
}

fn listed(
    run: &Run<'_>,
    tools: &Tools<'_, '_>,
    project: &Project,
    owner: &str,
    others: &[&String],
    words: &Words,
    python: &Path,
) -> Result<Result<Vec<Fault>, String>, CheckError> {
    let script = run.dir.join("py-whole-packages.py");
    fs::write(&script, LISTED_TEXT).map_err(io)?;
    let folder = project.root().join(owner);
    // The code of a project below has its own list.
    for other in others
        .iter()
        .filter(|other| other.as_str() != owner && Path::new(other).starts_with(owner))
    {
        let below = project.root().join(other);
        if below.is_dir() {
            fs::remove_dir_all(below).map_err(io)?;
        }
    }
    let own = OF_LISTED.map(|name| package(tools, name));
    let own: Vec<PathBuf> = own.into_iter().collect::<Result<_, _>>()?;
    let path = std::env::join_paths(own).map_err(|error| CheckError(error.to_string()))?;
    let mut command = work::tool_command(python, &folder);
    command
        .env("PYTHONPATH", path)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .arg("-P")
        .arg(&script)
        .arg(run.dir.join("py-whole-packages.json"));
    let output = tools.output(LISTED, command)?;
    let read = match report::<Packages>(LISTED, &output, &[0]) {
        Ok((read, _)) => read,
        Err(why) => return Ok(Err(why)),
    };
    let mut faults = Vec::new();
    for one in read.found {
        let file = join(owner, &one.location.file);
        let name = plain(&one.module);
        let (rule, said) = match one.error.code.as_str() {
            "DEP001" | "DEP003"
                if is_own(run.root, &file, &one.module) || lists_itself(project.root(), &file) =>
            {
                continue;
            }
            "DEP001" | "DEP003" => (
                "package-not-listed",
                format!(
                    "the project uses {} and does not list it. Add it to its packages",
                    one.module
                ),
            ),
            "DEP002" => {
                let is_used = |by: &String| line_of(project.root(), &file, by).is_some();
                let asks = read.asked_for.get(&name).into_iter().flatten().any(is_used);
                let short = name.strip_suffix("-binary").unwrap_or(&name);
                if asks || words.names.contains(short) {
                    continue;
                }
                (
                    "package-not-used",
                    format!("no file uses {}. Take it off the list", one.module),
                )
            }
            "DEP004" => (
                "package-only-for-development",
                format!(
                    "the program uses {}, which is listed for development only. Move it to the other packages",
                    one.module
                ),
            ),
            _ => (
                "package-of-python-itself",
                format!(
                    "{} is a part of Python itself. Take it off the list",
                    one.module
                ),
            ),
        };
        let line = one
            .location
            .line
            .or_else(|| line_of(project.root(), &file, &one.module));
        faults.push(Fault {
            place: Location {
                file,
                line,
                rule: Some(rule.to_owned()),
                message: Some(said),
            },
            name,
            owner: Some(owner.to_owned()),
        });
    }
    let mut told = BTreeSet::new();
    faults.retain(|one: &Fault| told.insert((one.place.rule.clone(), one.name.clone())));
    Ok(Ok(faults))
}

/// A project with its own list that deptry can read.
fn has_list(project: &Project, owner: &str) -> bool {
    let folder = project.root().join(owner);
    [MANIFEST, "requirements.txt", "requirements.in"]
        .iter()
        .any(|name| folder.join(name).is_file())
}

fn stopped<T>(_: Box<dyn std::any::Any + Send>) -> Result<T, CheckError> {
    Err(CheckError(
        "a part of the job for a whole project stopped".into(),
    ))
}

fn ask(
    run: &Run<'_>,
    tools: &Tools<'_, '_>,
    project: &Project,
    files: &Files,
) -> Result<Result<Answers, String>, CheckError> {
    let mut answers = Answers::default();
    if project.sources.is_empty() {
        return Ok(Ok(answers));
    }
    let owners = projects(run.root, &project.sources);
    let names: Vec<&String> = owners.keys().collect();
    let python = match python(run.root, &names) {
        Ok(python) => python,
        Err(why) => return Ok(Err(why)),
    };
    let (unused, copied, imported) = thread::scope(|scope| {
        let copied = scope.spawn(|| copies(run, tools, project));
        let imported = scope.spawn(|| imports(run, tools, project, &owners));
        let unused = unused(run, tools, &python, project);
        (
            unused,
            copied.join().unwrap_or_else(stopped),
            imported.join().unwrap_or_else(stopped),
        )
    });
    let ((mut unused, raw), copied, imported) = match (unused?, copied?, imported?) {
        (Ok(unused), Ok(copied), Ok(imported)) => (unused, copied, imported),
        (Err(why), _, _) | (_, Err(why), _) | (_, _, Err(why)) => return Ok(Err(why)),
    };
    let words = words(run, &unused.texts);
    unused.found.retain(|one| one.rule != LINTED);
    if !unused.unread.is_empty() {
        let files: Vec<&str> = unused
            .unread
            .iter()
            .take(NAMED)
            .map(|one| one.file.as_str())
            .collect();
        answers.notes.push(format!(
            "{} not judged for unused code, because Python cannot read it: {}",
            some(unused.unread.len(), "file"),
            files.join(", ")
        ));
    }
    let found = unused.found.into_iter();
    let found = found.filter(|one| !words.paths.contains(&one.name) && !is_asked(run.root, one));
    answers.faults = found
        .map(|one| Fault {
            place: Location {
                message: Some(said_of(&one.rule, &one.name)),
                file: one.file,
                line: Some(one.line),
                rule: Some(one.rule),
            },
            name: one.name,
            owner: None,
        })
        .collect();
    answers.reports.push(raw["found"].clone());
    answers.copies = copied;
    answers.imports = imported;
    // The deepest project goes first, because the one above it is judged with no file of it.
    let owner_of = |path: &String| {
        let is_above = |owner: &&&String| Path::new(path).starts_with(owner);
        names.iter().rev().find(is_above).copied()
    };
    let changed: BTreeSet<&String> = files.judged.iter().filter_map(owner_of).collect();
    for owner in names.iter().rev() {
        if !changed.contains(owner) || !has_list(project, owner) {
            continue;
        }
        let Some(found) = installed(run.root, owner) else {
            if let Some(why) = needs_packages(run.root, owner) {
                return Ok(Err(why));
            }
            continue;
        };
        let python = found.environment.join("bin/python");
        if !is_new(&python, run.root) {
            answers.notes.push(format!(
                "the list of packages of {} is not judged, because its .venv has no Python 3.{LOWEST} or a newer one that starts",
                shown(owner)
            ));
            continue;
        }
        match listed(run, tools, project, owner, &names, &words, &python)? {
            Ok(found) => answers.faults.extend(found),
            Err(why) => return Ok(Err(format!("{}: {why}", shown(owner)))),
        }
    }
    Ok(Ok(answers))
}

/// The faults that the base has less often in the same file, those on lines of the change first.
pub(super) fn new_faults(
    found: Vec<Fault>,
    known: &[Fault],
    added: &BTreeSet<(&str, u32)>,
) -> (Vec<Location>, Vec<Location>) {
    let key = |one: &Fault| {
        (
            one.owner.clone().ok_or_else(|| one.place.file.clone()),
            one.place.rule.clone(),
            one.name.clone(),
        )
    };
    let mut had: BTreeMap<_, usize> = BTreeMap::new();
    for one in known {
        *had.entry(key(one)).or_default() += 1;
    }
    let mut found = found;
    found.sort_by_key(|one| {
        let line = one.place.line.unwrap_or_default();
        added.contains(&(one.place.file.as_str(), line))
    });
    let (old, new): (Vec<Fault>, Vec<Fault>) = found.into_iter().partition(|one| {
        had.get_mut(&key(one)).is_some_and(|left| {
            let is_old = *left > 0;
            *left = left.saturating_sub(1);
            is_old
        })
    });
    let places = |all: Vec<Fault>| all.into_iter().map(|one| one.place).collect();
    (places(new), places(old))
}

fn pair(copy: &Copy) -> (&str, &str) {
    let [one, other] = &copy.sides;
    let (one, other) = (one.name.as_str(), other.name.as_str());
    (one.min(other), one.max(other))
}

/// How many lines two files share.
fn shared(copies: &[Copy]) -> BTreeMap<(&str, &str), u32> {
    let mut found = BTreeMap::new();
    for copy in copies {
        *found.entry(pair(copy)).or_default() += copy.lines;
    }
    found
}

fn new_copies(
    now: &[Copy],
    base: &[Copy],
    added: &BTreeSet<(&str, u32)>,
) -> (Vec<Location>, Vec<Location>) {
    let (is_now, was) = (shared(now), shared(base));
    let (mut new, mut old) = (Vec::new(), Vec::new());
    for copy in now {
        let touched = |side: &Side| {
            (side.start..=side.end).any(|line| added.contains(&(side.name.as_str(), line)))
        };
        let [first, second] = &copy.sides;
        let (here, there) = if touched(second) || !touched(first) {
            (second, first)
        } else {
            (first, second)
        };
        let is_more = is_now.get(&pair(copy)) > was.get(&pair(copy));
        let place = Location {
            file: here.name.clone(),
            line: Some(here.start),
            rule: Some("copied-code".to_owned()),
            message: Some(format!(
                "lines {} to {} are the same as lines {} to {} of {}. Keep one of the two and use it in both places",
                here.start, here.end, there.start, there.end, there.name
            )),
        };
        if touched(here) && is_more {
            new.push(place);
        } else {
            old.push(place);
        }
    }
    (new, old)
}

/// The base with the names that its files have now.
fn follow_moves(answers: &mut Answers, moved: &BTreeMap<String, String>) {
    let follow = |file: &mut String| {
        if let Some(now) = moved.get(file) {
            now.clone_into(file);
        }
    };
    for one in &mut answers.faults {
        follow(&mut one.place.file);
    }
    for copy in &mut answers.copies {
        copy.sides
            .iter_mut()
            .for_each(|side| follow(&mut side.name));
    }
    let name = |file: String| moved.get(&file).cloned().unwrap_or(file);
    let imports = std::mem::take(&mut answers.imports).into_iter();
    answers.imports = imports
        .map(|(from, all)| (name(from), all.into_iter().map(name).collect()))
        .collect();
}

pub(super) fn judge(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let mut now = match ask(run, tools, &now(run)?, files)? {
        Ok(answers) => answers,
        Err(why) => return Ok(Told::fault(why)),
    };
    let is_clean =
        now.faults.is_empty() && now.copies.is_empty() && circles(&now.imports).is_empty();
    let mut base = Answers::default();
    if !is_clean && run.base != EMPTY_TREE {
        // What the base cannot tell counts as new.
        base = ask(run, tools, &before(run)?, files)?.unwrap_or_default();
        let moved = &old_texts(run)?.moved;
        let moved = moved
            .iter()
            .map(|(now, (old, _))| (old.clone(), now.clone()));
        follow_moves(&mut base, &moved.collect());
    }
    let added = run
        .added
        .lines
        .iter()
        .map(|one| (one.path.as_str(), one.line))
        .collect();
    let mut told = Told::default();
    for (new, old) in [
        new_faults(std::mem::take(&mut now.faults), &base.faults, &added),
        new_copies(&now.copies, &base.copies, &added),
        new_circles(run.root, &now.imports, &base.imports),
    ] {
        told.findings.extend(new);
        told.old.extend(old);
    }
    let is_judged = |one: &Location| !is_source(&one.file) || !is_generated(run.root, &one.file);
    told.findings.retain(is_judged);
    told.old.retain(is_judged);
    told.reports = now.reports;
    told.note = (!now.notes.is_empty()).then(|| now.notes.join("; "));
    Ok(told)
}
