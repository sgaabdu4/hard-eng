use super::python::{MANIFEST, PINNED, is_source, lowest, manifest, projects};
use super::{Files, NAMED, Run, Told, Tools, agrees, is_generated, is_in_pack, report, text_of};
use crate::git;
use crate::graph::join;
use crate::private::PrivateFolder;
use crate::report::Location;
use crate::work::{self, CheckError, has_modules_folder, io, path_args};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) const TOOL: &str = "pyrefly";
const OWN_SETTINGS: &str = "pyrefly.toml";
const ENVIRONMENTS: [&str; 2] = [".venv", "venv"];
/// How the packages of a project get into its folder, by the file that lists them.
const INSTALLS: [(&str, &str); 3] = [
    ("uv.lock", "uv sync --all-extras --all-groups"),
    (
        "poetry.lock",
        "POETRY_VIRTUALENVS_IN_PROJECT=true poetry install --all-extras",
    ),
    (
        "requirements.txt",
        "python3 -m venv .venv && .venv/bin/pip install -r requirements.txt",
    ),
];

/// Endings of the files that list packages, such as `requirements/prod.txt`, `constraints.in` and `pdm.lock`.
const PACKAGE_LISTS: [&str; 5] = ["txt", "in", "cfg", "toml", "lock"];
/// A link with such an ending leads to no module.
const TEXTS: [&str; 6] = ["md", "txt", "json", "yml", "yaml", "toml"];

const INSTALL_OWN: &str = "python3 -m venv .venv && .venv/bin/pip install -e .";

/// These files change what the types of a project are.
pub(super) fn is_input(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    is_source(path)
        || [MANIFEST, PINNED, OWN_SETTINGS].contains(&name)
        || INSTALLS.iter().any(|(list, _)| *list == name)
}

#[derive(Deserialize)]
struct Report {
    errors: Vec<Found>,
}

#[derive(Deserialize)]
struct Found {
    path: String,
    line: u32,
    name: String,
    concise_description: String,
    severity: String,
}

/// The installed packages of a project, and the folders that they link to inside the repository.
pub(super) struct Installed {
    pub(super) environment: PathBuf,
    pub(super) packages: Vec<PathBuf>,
    linked: Vec<PathBuf>,
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = entries.map(|entry| entry.path()).collect();
    found.sort();
    found
}

/// An editable install is one line with a folder in a `.pth` file, from the root of the disk or from the folder of the file. Pyrefly reads these files only when it starts the Python of the project.
fn linked(root: &Path, packages: &Path) -> Vec<PathBuf> {
    let files = folders(packages).into_iter();
    let lists = files.filter(|file| file.extension().is_some_and(|ending| ending == "pth"));
    let texts = lists.filter_map(|file| fs::read_to_string(file).ok());
    let lines: Vec<PathBuf> = texts
        .flat_map(|text| {
            let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
            lines.map(|line| packages.join(line)).collect::<Vec<_>>()
        })
        .collect();
    let Ok(root) = root.canonicalize() else {
        return Vec::new();
    };
    let real = lines
        .into_iter()
        .filter_map(|line| line.canonicalize().ok());
    real.filter(|folder| folder.starts_with(&root) && folder.is_dir())
        .collect()
}

pub(super) fn installed(root: &Path, owner: &str) -> Option<Installed> {
    let places = Path::new(owner).ancestors();
    let environment = places
        .flat_map(|folder| ENVIRONMENTS.map(|name| root.join(folder).join(name)))
        .find(|place| place.join("pyvenv.cfg").is_file())?;
    let packages: Vec<PathBuf> = folders(&environment.join("lib"))
        .into_iter()
        .map(|python| python.join("site-packages"))
        .filter(|folder| folder.is_dir())
        .collect();
    let linked = packages.iter().flat_map(|one| linked(root, one)).collect();
    Some(Installed {
        environment,
        packages,
        linked,
    })
}

/// Where the packages of a project are listed, and the command that installs them there.
fn listed(root: &Path, owner: &str) -> Option<(String, &'static str)> {
    let above = Path::new(owner).ancestors().filter_map(Path::to_str);
    let list = above
        .flat_map(|folder| INSTALLS.map(|one| (folder, one)))
        .find_map(|(folder, (list, step))| {
            git::is_project_file(root, &join(folder, list)).then_some((folder, step))
        });
    let named = || {
        let table = manifest(root, owner).ok()??;
        let packages = table.get("project")?.get("dependencies")?.as_array()?;
        (!packages.is_empty()).then_some((owner, INSTALL_OWN))
    };
    let (folder, step) = list.or_else(named)?;
    let place = if folder.is_empty() { "." } else { folder };
    Some((place.to_owned(), step))
}

const POETRY: &str = "2.5.3";

/// The commands that install the packages of each Python project with uv, on a machine that has nothing else.
pub(crate) fn hosted_installs(root: &Path) -> Vec<String> {
    let files = git::tree_files(root, ".").unwrap_or_default();
    let files: Vec<String> = files.into_iter().filter(|file| is_source(file)).collect();
    let owners = super::python::projects(root, &files);
    let places: BTreeSet<_> = owners
        .keys()
        .filter_map(|owner| listed(root, owner))
        .collect();
    let command = |(place, step): (String, &str)| {
        let install = match step {
            INSTALL_OWN => "uv venv && uv pip install -e .".to_owned(),
            step if step.starts_with("uv ") => format!("{step} --frozen"),
            step if step.starts_with("POETRY") => {
                step.replacen("poetry", &format!("uvx poetry@{POETRY}"), 1)
            }
            _ => "uv venv && uv pip install -r requirements.txt".to_owned(),
        };
        let place = git::shell_word(Path::new(&place));
        format!("(cd {place} && {install})")
    };
    places
        .into_iter()
        .filter(|(place, _)| !place.contains("${{") && !place.contains(char::is_control))
        .map(command)
        .collect()
}

pub(super) fn install_step(root: &Path, owner: &str) -> String {
    match listed(root, owner) {
        Some((place, step)) => format!("run {step} in {place}"),
        None => "install its packages into .venv".to_owned(),
    }
}

/// A list of the packages of the project has this name.
pub(super) fn lists(root: &Path, owner: &str, package: &str) -> bool {
    let above = Path::new(owner).ancestors().filter_map(Path::to_str);
    let mut texts = above
        .flat_map(|folder| {
            [MANIFEST, INSTALLS[0].0, INSTALLS[1].0, INSTALLS[2].0].map(|list| join(folder, list))
        })
        .filter_map(|list| text_of(root, &list));
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.');
    texts.any(|text| text.split(|c| !is_part(c)).any(|word| word == package))
}

/// Why the types of a project cannot be judged, when it needs packages and none are installed.
pub(super) fn needs_packages(root: &Path, owner: &str) -> Option<String> {
    let (place, _) = listed(root, owner)?;
    Some(format!(
        "the Python packages of {place} are not installed. Next step: {}",
        install_step(root, owner)
    ))
}

/// The folders from which the project says that its imports start.
fn named_paths(root: &Path, owner: &str) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    for (file, folders) in [
        (OWN_SETTINGS, &[][..]),
        (MANIFEST, &["tool", "pyrefly"][..]),
    ] {
        let file = join(owner, file);
        let Some(text) = text_of(root, &file) else {
            continue;
        };
        let table: toml::Table = text
            .parse()
            .map_err(|error: toml::de::Error| format!("{file} is not TOML: {}", error.message()))?;
        let mut at = Some(&table);
        for name in folders {
            at = at.and_then(|table| table.get(*name)?.as_table());
        }
        let named = at.and_then(|table| table.get("search-path").or(table.get("search_path")));
        let listed = named.and_then(toml::Value::as_array).into_iter().flatten();
        let own = root.join(owner);
        found.extend(
            listed
                .filter_map(toml::Value::as_str)
                .map(|path| own.join(path)),
        );
    }
    Ok(found)
}

/// The settings as TOML. Each value here has the same form in JSON. The imports start in `sources`, which is the project or a copy of it.
fn settings(root: &Path, owner: &str, sources: &Path) -> Result<String, String> {
    let packages = installed(root, owner);
    if packages.is_none()
        && let Some(why) = needs_packages(root, owner)
    {
        return Err(why);
    }
    let own = root.join(owner);
    let mut search = named_paths(root, owner)?;
    search.push(own.join("src"));
    search.push(own);
    let (packages, linked) =
        packages.map_or_else(Default::default, |found| (found.packages, found.linked));
    search.extend(linked);
    let mut seen = BTreeSet::new();
    if sources != root {
        let real = root.canonicalize().unwrap_or_else(|_| root.to_owned());
        let copied = |folder: &PathBuf| {
            let own = folder.strip_prefix(root).or(folder.strip_prefix(&real));
            own.ok().map(|own| sources.join(own))
        };
        search = search.iter().filter_map(copied).collect();
    }
    search.retain(|folder| folder.is_dir() && seen.insert(folder.clone()));
    let version = lowest(root, owner)?;
    let settings = [
        ("preset", json!("strict")),
        ("check-unannotated-defs", json!(true)),
        ("enabled-ignores", json!([])),
        ("skip-interpreter-query", json!(true)),
        // Python looks in the folder of the started file. Pyrefly does so only with both of these.
        ("disable-search-path-heuristics", json!(false)),
        ("enable-fallback-search-path", json!(true)),
        ("search-path", json!(search)),
        ("site-package-path", json!(packages)),
    ];
    let version = version.map(|version| ("python-version", json!(format!("3.{version}"))));
    let lines = settings.into_iter().chain(version);
    Ok(lines
        .map(|(key, value)| format!("{key} = {value}\n"))
        .collect())
}

pub(super) fn is_workspace(root: &Path) -> bool {
    text_of(root, MANIFEST)
        .and_then(|text| text.parse::<toml::Table>().ok())
        .is_some_and(|table| {
            let uv = table.get("tool").and_then(|tool| tool.get("uv"));
            uv.is_some_and(|uv| uv.get("workspace").is_some())
        })
}

/// The projects of the changed files. In a workspace of uv each member can import each other one.
fn judged(run: &Run<'_>, changed: &[String]) -> Vec<(String, Vec<String>)> {
    let root = run.root;
    let all = run.files(|path| is_source(path) && !has_modules_folder(path) && !is_in_pack(path));
    let reached = projects(root, changed);
    let is_workspace = is_workspace(root);
    let found = projects(root, &all).into_iter();
    found
        .filter(|(owner, _)| is_workspace || reached.contains_key(owner))
        .collect()
}

/// One start of the program for one project.
struct Start<'a> {
    owner: &'a str,
    sources: &'a [String],
    settings: PathBuf,
}

/// The errors of the files in `folder`, which is the project or a copy of it.
fn errors(
    run: &Run<'_>,
    tools: &Tools<'_, '_>,
    folder: &Path,
    start: &Start<'_>,
) -> Result<Result<(Vec<Location>, Value), String>, CheckError> {
    let text = match settings(run.root, start.owner, folder) {
        Ok(text) => text,
        Err(why) => return Ok(Err(why)),
    };
    fs::write(&start.settings, text).map_err(io)?;
    let mut command = tools.command(TOOL, folder)?;
    command
        .args(work::os(&[
            "check",
            "--output-format=json",
            "--summary=none",
            "--progress-bar=no",
        ]))
        .arg(format!("--threads={}", tools.lease.workers))
        .arg("--config")
        .arg(&start.settings)
        .args(path_args(start.sources));
    let output = tools.output(TOOL, command)?;
    let (found, raw) = match report::<Report>(TOOL, &output, &[0, 1]) {
        Ok(read) => read,
        Err(why) => return Ok(Err(why)),
    };
    // An import that is found from the folder of the file is a warning of Pyrefly and right in Python.
    let errors = found
        .errors
        .into_iter()
        .filter(|one| one.severity == "error");
    let errors: Vec<Location> = errors
        .map(|one| Location {
            file: one.path,
            line: Some(one.line),
            rule: Some(one.name),
            message: Some(one.concise_description),
        })
        .collect();
    Ok(agrees(TOOL, &output, errors.len()).map(|()| (errors, raw)))
}

/// The file can name the packages of a project, by its own name or its ending.
fn names_packages(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    is_input(path) && !is_source(path)
        || name == "setup.py"
        || name.starts_with("Pipfile")
        || ending.is_some_and(|ending| PACKAGE_LISTS.contains(&ending))
        || name.starts_with("environment.")
        || name.starts_with("conda")
}

/// A Python file or a folder can be behind the link.
fn can_be_module(link: &str) -> bool {
    let name = link.rsplit('/').next().unwrap_or(link);
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    !is_in_pack(link) && !ending.is_some_and(|ending| TEXTS.contains(&ending))
}

/// A copy of the Python files as they were before the change, or none when the copy could hold a fault of its own: a change of a list of packages counts for the installed ones only, and a copy holds no links.
fn before(run: &Run<'_>) -> Result<Option<PrivateFolder>, CheckError> {
    let changed = || run.changes.iter().map(|change| &change.path);
    let is_link = |path: &&String| run.root.join(path).is_symlink();
    if changed().any(|path| names_packages(path))
        || run
            .listed
            .iter()
            .filter(is_link)
            .any(|path| can_be_module(path))
        || git::links_at(run.root, run.base)?
            .iter()
            .any(|path| can_be_module(path))
    {
        return Ok(None);
    }
    let folder = PrivateFolder::create(&git::temp_dir(), "hard-eng-types").map_err(io)?;
    let changed: BTreeSet<&String> = changed().collect();
    let same = run.files(|path| is_source(path) && !has_modules_folder(path));
    let same = same.into_iter().filter(|path| !changed.contains(path));
    let same = same.filter_map(|path| Some((git::read_project_file(run.root, &path)?, path)));
    let own: Vec<String> = changed
        .iter()
        .filter(|path| is_source(path))
        .map(|path| (*path).clone())
        .collect();
    let old = git::texts_at(run.root, run.base, &own)?.into_iter();
    for (bytes, path) in same.chain(old.map(|(path, bytes)| (bytes, path))) {
        let place = folder.path().join(path);
        if let Some(above) = place.parent() {
            fs::create_dir_all(above).map_err(io)?;
        }
        fs::write(place, bytes).map_err(io)?;
    }
    Ok(Some(folder))
}

/// Takes the errors out that the same line had before the change, in files that the change does not touch.
fn leave_old(
    run: &Run<'_>,
    tools: &Tools<'_, '_>,
    owner: &str,
    found: &mut Vec<Location>,
) -> Result<Vec<Location>, CheckError> {
    let changed: BTreeSet<&str> = run.changes.iter().map(|one| one.path.as_str()).collect();
    let is_far = |one: &Location| !changed.contains(one.file.as_str());
    let far: BTreeSet<String> = found
        .iter()
        .filter(|one| is_far(one))
        .map(|one| one.file.clone())
        .collect();
    if far.is_empty() {
        return Ok(Vec::new());
    }
    let Some(copy) = before(run)? else {
        return Ok(Vec::new());
    };
    let start = Start {
        owner,
        sources: &far.into_iter().collect::<Vec<_>>(),
        settings: run.dir.join("py-types-before.toml"),
    };
    let Ok((known, _)) = errors(run, tools, copy.path(), &start)? else {
        return Ok(Vec::new());
    };
    let (old, new) = std::mem::take(found)
        .into_iter()
        .partition(|one| is_far(one) && known.contains(one));
    *found = new;
    Ok(old)
}

fn note(old: &[Location]) -> Option<String> {
    let files: BTreeSet<&str> = old.iter().map(|one| one.file.as_str()).collect();
    let named: Vec<&str> = files.iter().copied().take(NAMED).collect();
    let more = match files.len().saturating_sub(NAMED) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    let word = if old.len() == 1 { "fault" } else { "faults" };
    (!old.is_empty()).then(|| {
        format!(
            "{} old {word} in files that the change does not touch, left out: {}{more}",
            old.len(),
            named.join(", ")
        )
    })
}

pub(super) fn judge(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let mut told = Told::default();
    let mut old = Vec::new();
    for (number, (owner, mut sources)) in judged(run, &files.judged).into_iter().enumerate() {
        sources.retain(|path| !is_generated(run.root, path));
        if sources.is_empty() {
            continue;
        }
        let start = Start {
            owner: &owner,
            sources: &sources,
            settings: run.dir.join(format!("py-types-{number}.toml")),
        };
        let (mut found, raw) = match errors(run, tools, run.root, &start)? {
            Ok(read) => read,
            Err(why) => return Ok(Told::fault(why)),
        };
        old.extend(leave_old(run, tools, &owner, &mut found)?);
        told.findings.extend(found);
        told.reports.push(raw);
    }
    told.note = note(&old);
    Ok(told)
}
