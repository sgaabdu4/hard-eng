use super::python::{Lowest, MANIFEST, PINNED, is_source, lowest, projects};
use super::{Files, Run, Told, Tools, agrees, is_generated, is_in_pack, report, text_of};
use crate::git;
use crate::graph::join;
use crate::report::Location;
use crate::work::{self, CheckError, has_modules_folder, io, path_args};
use serde::Deserialize;
use serde_json::json;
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

/// The lowest version as `3.9`. Pyrefly takes one version and no range.
fn version(lowest: &Lowest) -> Result<Option<String>, String> {
    if let Some(target) = &lowest.ruff {
        let digits = target.strip_prefix("py3").filter(|rest| is_number(rest));
        let minor = digits.ok_or_else(|| format!("target-version {target} names no Python"))?;
        return Ok(Some(format!("3.{minor}")));
    }
    let Some(asked) = &lowest.project else {
        return Ok(None);
    };
    let unknown = || format!("the Python version {asked} names no lowest version");
    let mut least: Option<u32> = None;
    for clause in asked.split(',').map(str::trim) {
        let starts = clause
            .find(|c: char| c.is_ascii_digit())
            .ok_or_else(unknown)?;
        let (sign, number) = clause.split_at_checked(starts).ok_or_else(unknown)?;
        let mut parts = number.split('.').map(str::trim);
        let is_three = parts.next() == Some("3");
        let minor = parts.next().unwrap_or("0");
        match sign.trim() {
            ">=" | "==" | "===" | "~=" | ">" | "" if is_three && is_number(minor) => {
                let minor = minor.parse().map_err(|_| unknown())?;
                least = least.max(Some(minor));
            }
            "<" | "<=" | "!=" => {}
            _ => return Err(unknown()),
        }
    }
    Ok(least.map(|minor| format!("3.{minor}")))
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// The installed packages of a project, and the folders that they link to inside the repository.
struct Installed {
    packages: Vec<PathBuf>,
    linked: Vec<PathBuf>,
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = entries.map(|entry| entry.path()).collect();
    found.sort();
    found
}

/// An editable install is one line with a folder in a `.pth` file. Pyrefly reads these files only when it starts the Python of the project.
fn linked(root: &Path, packages: &Path) -> Vec<PathBuf> {
    let files = folders(packages).into_iter();
    let lists = files.filter(|file| file.extension().is_some_and(|ending| ending == "pth"));
    let texts = lists.filter_map(|file| fs::read_to_string(file).ok());
    let lines: Vec<PathBuf> = texts
        .flat_map(|text| text.lines().map(PathBuf::from).collect::<Vec<_>>())
        .collect();
    let is_own = |folder: &PathBuf| folder.starts_with(root) && folder.is_dir();
    lines.into_iter().filter(is_own).collect()
}

fn installed(root: &Path, owner: &str) -> Option<Installed> {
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
    Some(Installed { packages, linked })
}

/// Why the types of a project cannot be judged, when it needs packages and none are installed.
fn needs_packages(root: &Path, owner: &str) -> Option<String> {
    let above = Path::new(owner).ancestors().filter_map(Path::to_str);
    let (folder, step) = above
        .flat_map(|folder| INSTALLS.map(|one| (folder, one)))
        .find_map(|(folder, (list, step))| {
            git::is_project_file(root, &join(folder, list)).then_some((folder, step))
        })?;
    let place = if folder.is_empty() { "." } else { folder };
    Some(format!(
        "the Python packages of {place} are not installed. Next step: run {step} in {place}"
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

/// The settings as TOML. Each value here has the same form in JSON.
fn settings(root: &Path, owner: &str) -> Result<String, String> {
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
    let packages = packages.unwrap_or(Installed {
        packages: Vec::new(),
        linked: Vec::new(),
    });
    search.extend(packages.linked);
    let mut seen = BTreeSet::new();
    search.retain(|folder| folder.is_dir() && seen.insert(folder.clone()));
    let version = version(&lowest(root, owner)?)?;
    let settings = [
        ("preset", json!("strict")),
        ("check-unannotated-defs", json!(true)),
        ("enabled-ignores", json!([])),
        ("skip-interpreter-query", json!(true)),
        ("disable-search-path-heuristics", json!(true)),
        ("enable-fallback-search-path", json!(true)),
        ("search-path", json!(search)),
        ("site-package-path", json!(packages.packages)),
    ];
    let version = version.map(|version| ("python-version", json!(version)));
    let lines = settings.into_iter().chain(version);
    Ok(lines
        .map(|(key, value)| format!("{key} = {value}\n"))
        .collect())
}

/// The projects of the changed files. In a workspace of uv each member can import each other one.
fn judged(root: &Path, changed: &[String]) -> Result<Vec<(String, Vec<String>)>, CheckError> {
    let all: Vec<String> = git::tree_files(root, "")?
        .into_iter()
        .filter(|path| is_source(path) && !has_modules_folder(path) && !is_in_pack(path))
        .collect();
    let reached = projects(root, changed);
    let is_workspace = text_of(root, MANIFEST)
        .and_then(|text| text.parse::<toml::Table>().ok())
        .is_some_and(|table| {
            let uv = table.get("tool").and_then(|tool| tool.get("uv"));
            uv.is_some_and(|uv| uv.get("workspace").is_some())
        });
    let found = projects(root, &all).into_iter();
    Ok(found
        .filter(|(owner, _)| is_workspace || reached.contains_key(owner))
        .collect())
}

pub(super) fn judge(
    run: &Run<'_>,
    files: &Files,
    tools: &mut Tools<'_, '_>,
) -> Result<Told, CheckError> {
    let mut told = Told::default();
    for (number, (owner, mut sources)) in judged(run.root, &files.judged)?.into_iter().enumerate() {
        sources.retain(|path| !is_generated(run.root, path));
        if sources.is_empty() {
            continue;
        }
        let settings = match settings(run.root, &owner) {
            Ok(settings) => settings,
            Err(why) => return Ok(Told::fault(why)),
        };
        let place = run.dir.join(format!("py-types-{number}.toml"));
        fs::write(&place, settings).map_err(io)?;
        let mut command = tools.command(TOOL, run.root)?;
        command
            .args(work::os(&[
                "check",
                "--output-format=json",
                "--summary=none",
                "--progress-bar=no",
            ]))
            .arg(format!("--threads={}", tools.lease.workers))
            .arg("--config")
            .arg(&place)
            .args(path_args(&sources));
        let output = tools.output(TOOL, command)?;
        let (found, raw) = match report::<Report>(TOOL, &output, &[0, 1]) {
            Ok(read) => read,
            Err(why) => return Ok(Told::fault(why)),
        };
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
        if let Err(why) = agrees(TOOL, &output, errors.len()) {
            return Ok(Told::fault(why));
        }
        told.findings.extend(errors);
        told.reports.push(raw);
    }
    Ok(told)
}
