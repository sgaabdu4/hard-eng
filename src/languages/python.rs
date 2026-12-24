use super::{Files, Run, Told, Tools, agrees, report, switch_offs, text_of};
use crate::git;
use crate::report::Location;
use crate::work::{self, CheckError, TempFolder, io, path_args};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) const TOOL: &str = "ruff";
const SETTINGS: &str = include_str!("python-settings.toml");
pub(super) const MANIFEST: &str = "pyproject.toml";
pub(super) const PINNED: &str = ".python-version";
pub(super) const IMPORT_ORDER: &str = "I001";
const SORT_IMPORTS: [&str; 4] = ["check", "--fix-only", "--ignore-noqa", "--select=I001"];

pub(super) fn is_source(path: &str) -> bool {
    path.ends_with(".py") || path.ends_with(".pyi")
}

/// The lowest Python that a folder names, as the lines of a `pyproject.toml` that Ruff reads.
#[derive(Default)]
pub(super) struct Lowest {
    pub(super) project: Option<String>,
    pub(super) ruff: Option<String>,
}

impl Lowest {
    fn text(&self) -> String {
        let quoted = |word: &str| Value::String(word.to_owned()).to_string();
        let line = |key: &str, word: &Option<String>| {
            word.as_ref()
                .map(|word| format!("{key} = {}\n", quoted(word)))
                .unwrap_or_default()
        };
        let project = line("requires-python", &self.project);
        let ruff = line("target-version", &self.ruff);
        let settings = SETTINGS.replacen("[tool.ruff]\n", &format!("[tool.ruff]\n{ruff}"), 1);
        format!("[project]\nname = \"judged\"\nversion = \"0\"\n{project}\n{settings}")
    }
}

fn within<'a>(table: &'a toml::Table, path: &[&str]) -> Option<&'a str> {
    let (last, folders) = path.split_last()?;
    let mut at = table;
    for name in folders {
        at = at.get(*name)?.as_table()?;
    }
    at.get(*last)?.as_str()
}

/// What the `pyproject.toml` of a folder says.
fn named_in(root: &Path, folder: &str) -> Result<Option<Lowest>, String> {
    let file = crate::graph::join(folder, MANIFEST);
    let Some(text) = text_of(root, &file) else {
        return Ok(None);
    };
    let table: toml::Table = text
        .parse()
        .map_err(|error: toml::de::Error| format!("{file} is not TOML: {}", error.message()))?;
    let asked = within(&table, &["project", "requires-python"]).map(str::to_owned);
    let poetry = within(&table, &["tool", "poetry", "dependencies", "python"]).map(|asked| {
        match asked.strip_prefix(['^', '~']) {
            Some(lowest) => format!(">={}", lowest.trim_start_matches('=')),
            None => asked.to_owned(),
        }
    });
    if let Some(project) = asked.or(poetry) {
        return Ok(Some(Lowest {
            project: Some(project),
            ruff: None,
        }));
    }
    let ruff = within(&table, &["tool", "ruff", "target-version"]).map(str::to_owned);
    Ok(ruff.map(|ruff| Lowest {
        project: None,
        ruff: Some(ruff),
    }))
}

fn pinned_in(root: &Path, folder: &str) -> Option<Lowest> {
    let text = text_of(root, &crate::graph::join(folder, PINNED))?;
    let mut lines = text.lines().map(str::trim);
    let version = lines.find(|line| line.starts_with(|c: char| c.is_ascii_digit()))?;
    Some(Lowest {
        project: Some(format!(">={version}")),
        ruff: None,
    })
}

/// A `pyproject.toml` on the way up wins over each `.python-version`, which names the version of one machine.
pub(super) fn lowest(root: &Path, folder: &str) -> Result<Lowest, String> {
    for folder in above(folder) {
        if let Some(found) = named_in(root, folder)? {
            return Ok(found);
        }
    }
    let pinned = above(folder).find_map(|folder| pinned_in(root, folder));
    Ok(pinned.unwrap_or_default())
}

fn above(folder: &str) -> impl Iterator<Item = &str> {
    Path::new(folder).ancestors().filter_map(Path::to_str)
}

/// The files of each Python project: the nearest folder that names a Python, or the root.
pub(super) fn projects(root: &Path, files: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in files {
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
        let owner = above(folder)
            .find(|folder| {
                let has = |name| git::is_project_file(root, &crate::graph::join(folder, name));
                has(MANIFEST) || has(PINNED)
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

/// Ruff takes the lowest version from `requires-python` only in a file with this name.
fn starts(
    root: &Path,
    dir: &Path,
    files: &[String],
) -> Result<Result<Vec<Start>, String>, CheckError> {
    let mut all = Vec::new();
    for (number, (owner, files)) in projects(root, files).into_iter().enumerate() {
        let lowest = match lowest(root, &owner) {
            Ok(lowest) => lowest,
            Err(why) => return Ok(Err(why)),
        };
        let place = dir.join(format!("python-{number}"));
        fs::create_dir_all(&place).map_err(io)?;
        let settings = place.join(MANIFEST);
        fs::write(&settings, lowest.text()).map_err(io)?;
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
    let starts = match starts(run.root, run.dir, &files.judged)? {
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
        .extend(switch_offs::added(run, files, &switch_offs::PYTHON_FORMAT));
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
        .extend(switch_offs::added(run, files, &switch_offs::PYTHON));
    Ok(told)
}

pub(super) fn write_format(
    program: &Path,
    root: &Path,
    files: &[String],
) -> Result<Result<String, String>, CheckError> {
    let place = TempFolder::create("hard-eng-format")?;
    let starts = match starts(root, place.path(), files)? {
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
