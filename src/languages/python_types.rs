use super::before::{Before, old_texts, put};
use super::python::{
    MANIFEST, follow_format, is_source, lowest, manifest, names_version, projects, takes_from,
    takes_from_root,
};
use super::{
    Files, NAMED, Run, Told, Tools, agrees, is_generated, is_in_pack, python, python_names, report,
    text_of,
};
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
pub(crate) const ENVIRONMENTS: [&str; 2] = [".venv", "venv"];
/// How the packages of a project get into its folder, by the file that lists them.
const INSTALLS: [(&str, &str); 3] = [
    ("uv.lock", "uv sync --all-extras --all-groups"),
    (
        "poetry.lock",
        "POETRY_VIRTUALENVS_IN_PROJECT=true poetry install --all-extras",
    ),
    (
        "requirements.txt",
        "python3 -m venv .venv && echo '*' > .venv/.gitignore && .venv/bin/pip install -r requirements.txt",
    ),
];

/// More files that can name the packages of the tests.
const TEST_LISTS: [&str; 7] = [
    MANIFEST,
    "setup.cfg",
    "requirements-dev.txt",
    "requirements-test.txt",
    "requirements/dev.txt",
    "requirements/test.txt",
    "dev-requirements.txt",
];
/// Endings of the files that list packages, such as `requirements/prod.txt`, `constraints.in` and `pdm.lock`.
const PACKAGE_LISTS: [&str; 5] = ["txt", "in", "cfg", "toml", "lock"];
/// Lock files of other languages. A `.lock` file with another name can be one of Python, such as `requirements-dev.lock`.
const OTHER_LOCKS: [&str; 11] = [
    "bun.lock",
    "Cargo.lock",
    "Chart.lock",
    "composer.lock",
    "deno.lock",
    "flake.lock",
    "Gemfile.lock",
    "mix.lock",
    "Podfile.lock",
    "pubspec.lock",
    "yarn.lock",
];
/// The first part of the name of each TOML file that can name packages of Python. Each other one holds the settings of a tool.
const TOML_LISTS: [&str; 7] = [
    "pyproject",
    "pylock",
    "uv",
    "poetry",
    "pdm",
    "pixi",
    "hatch",
];
/// Modules that are no Python file, so a copy of the Python files lacks them.
const COMPILED: [&str; 4] = ["so", "pyd", "pyx", "pxd"];
/// A link with such an ending leads to no module.
const TEXTS: [&str; 6] = ["md", "txt", "json", "yml", "yaml", "toml"];

/// The first Python 3 whose `typing` has `override`.
const OVERRIDE_SINCE: u32 = 12;

const INSTALL_OWN: &str =
    "python3 -m venv .venv && echo '*' > .venv/.gitignore && .venv/bin/pip install -e .";

/// These files change what the types of a project are.
pub(super) fn is_input(root: &Path, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    is_source(path)
        || name == OWN_SETTINGS
        || names_version(root, path)
        || INSTALLS.iter().any(|(list, _)| *list == name)
}

#[derive(Deserialize)]
struct Report {
    errors: Vec<Found>,
}

#[derive(Deserialize)]
pub(super) struct Found {
    pub(super) path: String,
    pub(super) line: u32,
    pub(super) column: u32,
    pub(super) name: String,
    pub(super) concise_description: String,
    severity: String,
}

/// The installed packages of a project, and the folders that they link to inside the repository.
pub(super) struct Installed {
    pub(super) environment: PathBuf,
    pub(super) packages: Vec<PathBuf>,
    pub(super) linked: Vec<PathBuf>,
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
            let text = text_of(root, &join(folder, list))?;
            let mut lines = text.lines().map(str::trim);
            let names_one = lines.any(|line| !line.is_empty() && !line.starts_with('#'));
            names_one.then_some((folder, step))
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
            let own = INSTALLS.iter().map(|(list, _)| *list).chain(TEST_LISTS);
            own.map(|list| join(folder, list)).collect::<Vec<_>>()
        })
        .filter_map(|list| text_of(root, &list));
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.');
    // A plug-in, such as `pytest-asyncio`, needs its program.
    let is_named = |word: &str| {
        let rest = word.strip_prefix(package);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['-', '_']))
    };
    texts.any(|text| text.split(|c| !is_part(c)).any(is_named))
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
fn settings(root: &Path, start: &Start<'_>, sources: &Path) -> Result<String, String> {
    let owner = start.owner;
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
    let packages = if start.has_packages {
        packages
    } else {
        Vec::new()
    };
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
        // Without both of these it passes over `venv` and `__pycache__` with no word.
        ("project-excludes", json!([])),
        ("disable-project-excludes-heuristics", json!(true)),
    ];
    let named = version.map(|version| ("python-version", json!(format!("3.{version}"))));
    let lines = settings.into_iter().chain(named);
    let lines: String = lines
        .map(|(key, value)| format!("{key} = {value}\n"))
        .collect();
    let has_override = version.is_none_or(|version| version >= OVERRIDE_SINCE);
    let errors = format!("[errors]\nmissing-override-decorator = {has_override}\n");
    Ok(lines + &errors)
}

fn is_workspace(root: &Path, folder: &str) -> bool {
    text_of(root, &join(folder, MANIFEST))
        .and_then(|text| text.parse::<toml::Table>().ok())
        .is_some_and(|table| {
            let uv = table.get("tool").and_then(|tool| tool.get("uv"));
            uv.is_some_and(|uv| uv.get("workspace").is_some())
        })
}

/// The folder of the workspace of uv that a project belongs to. Each member can import each other one.
pub(super) fn workspace(root: &Path, owner: &str) -> Option<String> {
    let mut above = Path::new(owner).ancestors().filter_map(Path::to_str);
    above
        .find(|folder| is_workspace(root, folder))
        .map(str::to_owned)
}

/// One project with its files.
struct Judged {
    owner: String,
    sources: Vec<String>,
    is_from_root: bool,
}

/// The projects of the changed files, each other member of their workspaces, and the ones that share code with them with no project above.
fn judged(run: &Run<'_>, changed: &[String]) -> Vec<Judged> {
    let root = run.root;
    let all = run.files(|path| is_source(path) && !has_modules_folder(path) && !is_in_pack(path));
    let reached = projects(root, changed);
    let joined: BTreeSet<String> = reached
        .keys()
        .filter_map(|owner| workspace(root, owner))
        .collect();
    let is_joined = |owner: &str| workspace(root, owner).is_some_and(|one| joined.contains(&one));
    let found = projects(root, &all)
        .into_iter()
        .map(|(owner, sources)| Judged {
            is_from_root: takes_from_root(root, &owner, &sources),
            owner,
            sources,
        });
    let shares = |one: &Judged| {
        one.is_from_root
            || one.owner.is_empty()
                && reached
                    .keys()
                    .any(|other| takes_from(root, other, &one.sources))
    };
    found
        .filter(|one| reached.contains_key(&one.owner) || is_joined(&one.owner) || shares(one))
        .collect()
}

/// One start of the program for one project.
struct Start<'a> {
    owner: &'a str,
    sources: &'a [String],
    settings: PathBuf,
    has_packages: bool,
}

/// The errors of the files in `folder`, which is the project or a copy of it.
fn errors(
    run: &Run<'_>,
    tools: &Tools<'_, '_>,
    folder: &Path,
    start: &Start<'_>,
) -> Result<Result<(Vec<Location>, Value), String>, CheckError> {
    let text = match settings(run.root, start, folder) {
        Ok(text) => text,
        Err(why) => return Ok(Err(why)),
    };
    fs::write(&start.settings, text).map_err(io)?;
    let mut command = tools.command(TOOL, folder)?;
    command
        .args(work::os(&[
            "check",
            "--output-format=json",
            "--summary=full",
            "--progress-bar=no",
        ]))
        .arg(format!("--threads={}", tools.lease.workers))
        .arg("--config")
        .arg(&start.settings)
        .args(path_args(
            &start
                .sources
                .iter()
                .map(|path| plain(path))
                .collect::<Vec<_>>(),
        ));
    let output = tools.output(TOOL, command)?;
    let (found, raw) = match report::<Report>(TOOL, &output, &[0, 1]) {
        Ok(read) => read,
        Err(why) => return Ok(Err(why)),
    };
    let judged = count(&crate::check::escaped_output(&output.stderr));
    if judged != Some(start.sources.len()) {
        return Ok(Err(format!(
            "{TOOL} judged {} of {} files",
            judged.unwrap_or_default(),
            start.sources.len()
        )));
    }
    // An import that is found from the folder of the file is a warning of Pyrefly and right in Python.
    let mut errors = found.errors;
    errors.retain(|one| one.severity == "error");
    if let Err(why) = agrees(TOOL, &output, errors.len()) {
        return Ok(Err(why));
    }
    let packages = installed(run.root, start.owner).map_or_else(Vec::new, |found| found.packages);
    errors.retain(|one| !python_names::is_left_out(folder, &packages, one));
    let mut errors: Vec<Location> = errors
        .into_iter()
        .map(|one| Location {
            file: one.path,
            line: Some(one.line),
            rule: Some(one.name),
            message: Some(one.concise_description),
        })
        .collect();
    errors.extend(python_names::not_installed(
        folder,
        &packages,
        start.sources,
    ));
    Ok(Ok((errors, raw)))
}

/// Pyrefly reads a path as a pattern.
fn plain(path: &str) -> String {
    let mut text = String::new();
    for one in path.chars() {
        match one {
            '[' | ']' | '*' | '?' => text.extend(['[', one, ']']),
            _ => text.push(one),
        }
    }
    text
}

/// The first number of the line ` INFO 1,234 modules (66 dependent modules); ...`.
fn count(said: &str) -> Option<usize> {
    said.lines().find_map(|line| {
        let (number, _) = line.trim().strip_prefix("INFO ")?.split_once(" module")?;
        number.replace(',', "").parse().ok()
    })
}

fn is_compiled(path: &str) -> bool {
    let ending = path.rsplit_once('.').map(|(_, ending)| ending);
    ending.is_some_and(|ending| COMPILED.contains(&ending))
}

/// A lock file or a settings file that names no package of Python.
fn is_of_another(name: &str) -> bool {
    OTHER_LOCKS.contains(&name)
        || name.strip_suffix(".toml").is_some_and(|name| {
            let first = name.split('.').find(|part| !part.is_empty());
            !first.is_some_and(|first| TOML_LISTS.contains(&first))
        })
}

/// The file can name the packages of a project, by its own name or its ending.
fn changes_modules(root: &Path, path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    is_input(root, path) && !is_source(path)
        || name == "setup.py"
        || name.starts_with("Pipfile")
        || ending.is_some_and(|ending| PACKAGE_LISTS.contains(&ending)) && !is_of_another(name)
        || name.starts_with("environment.")
        || name.starts_with("conda")
}

/// A Python file or a folder can be behind the link.
fn can_be_module(link: &str) -> bool {
    let name = link.rsplit('/').next().unwrap_or(link);
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    !is_in_pack(link) && !ending.is_some_and(|ending| TEXTS.contains(&ending))
}

fn files_below(root: &Path, folder: &str, found: &mut Vec<String>) {
    let entries = fs::read_dir(root.join(folder)).into_iter().flatten();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(path) = name.to_str().map(|name| join(folder, name)) else {
            continue;
        };
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => files_below(root, &path, found),
            Ok(kind) if kind.is_file() => found.push(path),
            _ => {}
        }
    }
}

/// A link in the copy leads to the same place there, and to the real one when it leads out of the project.
fn copy_link(root: &Path, copy: &Path, link: &str) -> Result<(), CheckError> {
    let (place, real) = (copy.join(link), root.join(link));
    let target = fs::read_link(&real).map_err(io)?;
    let Some(above) = place.parent().filter(|_| !place.exists()) else {
        return Ok(());
    };
    let (root, end) = (root.canonicalize().map_err(io)?, real.canonicalize());
    // One that leads to nothing is no module.
    let Ok(end) = end else {
        return Ok(());
    };
    let target = match end.strip_prefix(&root) {
        Ok(inside) if target.is_absolute() => copy.join(inside),
        Ok(_) => target,
        Err(_) => end,
    };
    fs::create_dir_all(above).map_err(io)?;
    std::os::unix::fs::symlink(target, place).map_err(io)
}

/// The parts of a manifest that say which packages are there and how they are read.
const OF_PACKAGES: [&str; 7] = [
    "/project/dependencies",
    "/project/optional-dependencies",
    "/project/requires-python",
    "/dependency-groups",
    "/build-system",
    "/packages",
    "/tool",
];

/// What a file says about packages, or none for a file that names none.
fn packages_in(path: &str, text: &str) -> Option<String> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    match ending {
        Some("toml") if name == MANIFEST => {
            let table: Value = toml::from_str(text).ok()?;
            let parts = OF_PACKAGES.iter().filter_map(|part| table.pointer(part));
            Some(parts.map(Value::to_string).collect())
        }
        Some("txt" | "in") => {
            let lines = text
                .lines()
                .map(|line| line.split('#').next().unwrap_or_default());
            let lines = lines.map(str::trim).filter(|line| !line.is_empty());
            let is_option = |line: &str| line.starts_with('-');
            let is_package = |line: &str| {
                let (name, rest) = match line.find(['=', '<', '>', '~', '!', '@', ';', '[', ' ']) {
                    Some(end) => (line.get(..end)?, line.get(end..)?),
                    None => (line, ""),
                };
                let is_name = |one: char| one.is_ascii_alphanumeric() || "-_.".contains(one);
                // A table of names and numbers is no list of packages either.
                let is_text = rest.trim_start().starts_with(char::is_alphanumeric);
                Some(name.chars().all(is_name) && !is_text)
            };
            let mut found = Vec::new();
            for line in lines {
                if !is_option(line) && is_package(line) != Some(true) {
                    return None;
                }
                found.push(line);
            }
            (!found.is_empty()).then(|| found.join("\n"))
        }
        _ => Some(text.to_owned()),
    }
}

/// A hidden folder holds the files of a tool, such as the lock file of this program, and no list of packages of the project.
fn is_of_a_tool(path: &str) -> bool {
    path.starts_with('.') && path.contains('/')
}

/// The change names other packages. What is installed is that of now, so a fault that comes from a package counts as new then.
fn lists_change(run: &Run<'_>) -> Result<bool, CheckError> {
    let lists = run.changes.iter().map(|change| &change.path);
    let lists: Vec<String> = lists
        .filter(|path| changes_modules(run.root, path) && !is_of_a_tool(path))
        .cloned()
        .collect();
    let old = old_texts(run)?;
    Ok(lists.iter().any(|path| {
        let was = old.held.get(path);
        let was = was.and_then(|text| String::from_utf8(text.clone()).ok());
        let was = was.and_then(|text| packages_in(path, &text));
        let now = text_of(run.root, path).and_then(|text| packages_in(path, &text));
        was != now
    }))
}

/// A copy of the Python files as they were before the change, or none when the copy could hold a fault of its own: it lacks a compiled module, and it cannot tell what a changed link or submodule held.
fn before(run: &Run<'_>) -> Result<Option<PrivateFolder>, CheckError> {
    let changed = || run.changes.iter().map(|change| &change.path);
    if changed().any(|path| is_compiled(path)) {
        return Ok(None);
    }
    let is_link = |path: &&String| run.root.join(path).is_symlink() && can_be_module(path);
    let links: BTreeSet<&String> = run.listed.iter().filter(is_link).collect();
    let (old_links, submodules) = git::links_and_submodules_at(run.root, run.base)?;
    let old_links: BTreeSet<&String> = old_links
        .iter()
        .filter(|path| can_be_module(path))
        .collect();
    if links != old_links || changed().any(|path| links.contains(path)) {
        return Ok(None);
    }
    let is_repository = |path: &String| {
        let below = format!("{path}/");
        run.root.join(path).is_dir() && !changed().any(|one| one.starts_with(&below))
    };
    if changed().any(|path| submodules.contains(path) || is_repository(path)) {
        return Ok(None);
    }
    let folder = PrivateFolder::create(&git::temp_dir(), "hard-eng-types").map_err(io)?;
    let changed: BTreeSet<&String> = changed().collect();
    let same = run.files(|path| is_source(path) && !has_modules_folder(path));
    let same = same.into_iter().filter(|path| !changed.contains(path));
    let same = same.filter_map(|path| Some((git::read_project_file(run.root, &path)?, path)));
    let texts = old_texts(run)?;
    let old = texts.held.iter().filter(|(path, _)| is_source(path));
    let old = old.map(|(path, bytes)| (path.clone(), bytes.clone()));
    // Code that a tool writes and that Git ignores, and the code of submodules, is the same before and after.
    let mut others = git::ignored_files(run.root)?;
    for submodule in &submodules {
        files_below(run.root, submodule, &mut others);
    }
    let is_installed = |path: &str| {
        path.split('/')
            .any(|part| ENVIRONMENTS.contains(&part) || part == "site-packages")
    };
    others.retain(|path| is_source(path) && !is_installed(path) && !has_modules_folder(path));
    let others = others
        .into_iter()
        .filter_map(|path| Some((fs::read(run.root.join(&path)).ok()?, path)));
    let same = same.chain(others);
    for (bytes, path) in same.chain(old.map(|(path, bytes)| (bytes, path))) {
        let place = folder.path().join(path);
        if let Some(above) = place.parent() {
            fs::create_dir_all(above).map_err(io)?;
        }
        fs::write(place, bytes).map_err(io)?;
    }
    for link in links {
        copy_link(run.root, folder.path(), link)?;
    }
    Ok(Some(folder))
}

/// Takes the errors out that the same line had before the change. Those in files that the change does not touch are told apart.
fn leave_old(
    run: &Run<'_>,
    tools: &Tools<'_, '_>,
    now: &Start<'_>,
    found: &mut Vec<Location>,
) -> Result<Vec<Location>, CheckError> {
    let named: BTreeSet<&str> = found.iter().map(|one| one.file.as_str()).collect();
    let Some(mut old) = Before::of(run, &named)? else {
        return Ok(Vec::new());
    };
    let Some(copy) = before(run)? else {
        return Ok(Vec::new());
    };
    if tools.program(python::TOOL).is_ok() {
        follow_format(run, &mut old, tools, "types-before")?;
    }
    for was in old.files.values().filter(|was| was.is_changed) {
        put(copy.path(), &was.path, was.text.as_bytes())?;
    }
    let start = Start {
        owner: now.owner,
        sources: &old.paths(),
        settings: run.dir.join("py-types-before.toml"),
        has_packages: !lists_change(run)?,
    };
    let Ok((mut known, _)) = errors(run, tools, copy.path(), &start)? else {
        return Ok(Vec::new());
    };
    if !start.has_packages {
        let is_import = |one: &Location| {
            let rule = one.rule.as_deref().unwrap_or_default();
            rule.contains("import") || rule.contains("source")
        };
        known.retain(|one| !is_import(one));
    }
    Ok(old.take_old(found, &known))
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

/// Python starts the source, and Pyrefly reads the stub beside it, so the stub hides each change of the source.
fn hidden(run: &Run<'_>, sources: &[String]) -> Vec<Location> {
    let is_changed = |path: &str| run.changes.iter().any(|one| one.path == path);
    let pairs = sources.iter().filter_map(|stub| {
        let source = stub
            .strip_suffix('i')
            .filter(|path| path.ends_with(".py"))?;
        let is_pair = git::is_project_file(run.root, source);
        (is_pair && (is_changed(stub) || is_changed(source))).then_some((stub, source))
    });
    pairs
        .map(|(stub, source)| Location {
            file: stub.clone(),
            line: Some(1),
            rule: Some("stub-beside-source".to_owned()),
            message: Some(format!(
                "this stub hides {source} from the types of the files that import it. Write the types into {source} and delete the stub"
            )),
        })
        .collect()
}

/// What the project can add, so that its types are judged better.
fn untold(root: &Path, owner: &str, found: &[Location]) -> Vec<String> {
    let place = crate::graph::shown(owner);
    let packages = installed(root, owner).map_or_else(Vec::new, |found| found.packages);
    let holds = |name: &str| packages.iter().any(|folder| folder.join(name).is_dir());
    let has_no_stubs = !found.is_empty() && holds("django") && !holds("django-stubs");
    let django = has_no_stubs.then(|| {
        format!("Django has no types of its own in {place}. Next step: add django-stubs to its development packages")
    });
    let version = matches!(lowest(root, owner), Ok(None)).then(|| {
        format!("no file names the lowest Python of {place}. Next step: add requires-python to pyproject.toml")
    });
    django.into_iter().chain(version).collect()
}

pub(super) fn judge(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    // It writes the old text in the format of now. Its own jobs ask for it when it is not there.
    if let Ok(program) = crate::supply::installed_by(python::TOOL, run.proof) {
        tools.programs.push((python::TOOL, program));
    }
    let mut told = Told::default();
    let mut old = Vec::new();
    let mut notes = BTreeSet::new();
    for (number, one) in judged(run, &files.judged).into_iter().enumerate() {
        let (owner, mut sources) = (one.owner, one.sources);
        sources.retain(|path| !is_generated(run.root, path));
        if sources.is_empty() {
            continue;
        }
        let start = Start {
            owner: &owner,
            sources: &sources,
            settings: run.dir.join(format!("py-types-{number}.toml")),
            has_packages: true,
        };
        let (mut found, raw) = match errors(run, tools, run.root, &start)? {
            Ok(read) => read,
            Err(why) => return Ok(Told::fault(why)),
        };
        old.extend(leave_old(run, tools, &start, &mut found)?);
        found.extend(hidden(run, &sources));
        notes.extend(untold(run.root, &owner, &found));
        told.findings.extend(found);
        told.reports.push(raw);
    }
    let (near, far) = old
        .into_iter()
        .partition(|old| run.changes.iter().any(|one| one.path == old.file));
    told.old = near;
    let far: Vec<Location> = far;
    notes.extend(note(&far));
    let notes: Vec<String> = notes.into_iter().collect();
    told.note = (!notes.is_empty()).then(|| notes.join("; "));
    Ok(told)
}
