use crate::git;
use crate::graph::{self, ONE_PACKAGE, Pick};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fmt;
use std::io::ErrorKind;
use std::path::Path;

pub(crate) const FILE: &str = "hard-eng.json";
const ROOT: &str = ".";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub schema_version: u32,
    #[serde(default)]
    pub base_branch: Option<String>,
    #[serde(default, deserialize_with = "screens")]
    pub screens: Option<Screens>,
    pub deploy_units: Vec<DeployUnit>,
}

/// The folders that hold the pages of the apps and the shared design library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screens {
    #[serde(default)]
    pub pages: Vec<String>,
    #[serde(default)]
    pub library: Vec<String>,
}

fn folders(name: &str, listed: Vec<String>) -> Result<Vec<String>, String> {
    let mut found: Vec<String> = Vec::new();
    for folder in listed {
        let plain = folder.strip_suffix('/').unwrap_or(&folder).to_owned();
        let is_part = |part: &str| !matches!(part, "" | "." | "..") && !part.contains('\\');
        if !plain.split('/').all(is_part) || found.contains(&plain) {
            return Err(format!(
                "screens.{name}: {folder:?} is not a folder inside the project that is named once, such as src/components"
            ));
        }
        found.push(plain);
    }
    Ok(found)
}

fn screens<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Screens>, D::Error> {
    use serde::de::Error;
    let value = serde_json::Value::deserialize(from)?;
    let fault = |why: String| D::Error::custom(format!("screens: {why}"));
    if !value.is_object() {
        return Err(fault("it is an object with `pages` and `library`".into()));
    }
    let read = Screens::deserialize(value).map_err(|why| fault(why.to_string()))?;
    Ok(Some(Screens {
        pages: folders("pages", read.pages).map_err(D::Error::custom)?,
        library: folders("library", read.library).map_err(D::Error::custom)?,
    }))
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeployUnit {
    pub name: String,
    pub path: String,
}

impl DeployUnit {
    fn package<'a>(&self, known: &'a BTreeSet<String>) -> Option<&'a String> {
        if self.path == ROOT {
            known.get(ONE_PACKAGE)
        } else {
            graph::owner(known.iter(), &self.path)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectError(String);

impl fmt::Display for ProjectError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "hard-eng.json is not valid: {}", self.0)
    }
}

impl std::error::Error for ProjectError {}

fn text(root: &Path) -> Result<String, ProjectError> {
    let bytes = git::read_project_file(root, FILE).ok_or_else(|| {
        ProjectError(format!(
            "{FILE} is missing, is not a regular file, or cannot be read"
        ))
    })?;
    String::from_utf8(bytes).map_err(|_| ProjectError(format!("{FILE} is not valid UTF-8")))
}

/// The base branch that this text of the project file names, when the file is valid.
pub(crate) fn named_base(text: &str) -> Option<String> {
    Project::partial(text).ok()?.base_branch
}

/// The rules of `git check-ref-format` for a branch.
fn is_branch(name: &str) -> bool {
    let part = |part: &str| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock");
    !name.starts_with("-")
        && !name.starts_with("refs/")
        && !name.starts_with("origin/")
        && !matches!(name, "HEAD" | "@")
        && !name.ends_with('.')
        && !name.contains("..")
        && !name.contains("@{")
        && !name.contains(|c: char| c.is_control() || " ~^:?*[\\".contains(c))
        && name.split('/').all(part)
}

impl Project {
    pub fn read(root: &Path) -> Result<Project, ProjectError> {
        Project::from_json(&text(root)?)
    }

    /// The `base_branch` field. The file is optional, and here its deploy map is too.
    pub fn base_branch(root: &Path) -> Result<Option<String>, ProjectError> {
        Ok(Project::optional(root)?.and_then(|project| project.base_branch))
    }

    /// The `screens` field, read as `base_branch` is.
    pub fn screens(root: &Path) -> Result<Option<Screens>, ProjectError> {
        Ok(Project::optional(root)?.and_then(|project| project.screens))
    }

    fn optional(root: &Path) -> Result<Option<Project>, ProjectError> {
        if std::fs::symlink_metadata(root.join(FILE))
            .is_err_and(|e| e.kind() == ErrorKind::NotFound)
        {
            return Ok(None);
        }
        Project::partial(&text(root)?).map(Some)
    }

    /// The branch that the file of a commit names. A file that cannot be read there names none.
    pub(crate) fn base_branch_at(root: &Path, commit: &str) -> Option<String> {
        let bytes = git::blob_at(root, commit, FILE).ok()?;
        Project::partial(str::from_utf8(&bytes).ok()?)
            .ok()?
            .base_branch
    }

    /// A file that may leave out its deploy map.
    pub(crate) fn partial(text: &str) -> Result<Project, ProjectError> {
        let mut value: serde_json::Value =
            serde_json::from_str(text).map_err(|error| ProjectError(error.to_string()))?;
        if let Some(fields) = value.as_object_mut() {
            fields
                .entry("deploy_units")
                .or_insert_with(|| serde_json::json!([]));
        }
        Project::from_json(&value.to_string())
    }

    pub fn from_json(text: &str) -> Result<Project, ProjectError> {
        let project: Project =
            serde_json::from_str(text).map_err(|error| ProjectError(error.to_string()))?;
        if project.schema_version != 1 {
            return Err(ProjectError(format!(
                "schema_version {} is not supported",
                project.schema_version
            )));
        }
        if let Some(branch) = &project.base_branch
            && !is_branch(branch)
        {
            return Err(ProjectError(format!(
                "base_branch {branch:?} is not the short name of a branch, such as main"
            )));
        }
        let mut names = BTreeSet::new();
        let mut paths = BTreeSet::new();
        for unit in &project.deploy_units {
            let parts: Vec<&str> = unit.path.split('/').collect();
            let is_outside = |part: &&str| part.is_empty() || *part == "." || *part == "..";
            if unit.name.is_empty() || unit.path != ROOT && parts.iter().any(is_outside) {
                return Err(ProjectError(format!(
                    "deploy unit {:?} needs a name and a path inside the project",
                    unit.name
                )));
            }
            if !names.insert(unit.name.as_str()) || !paths.insert(unit.path.as_str()) {
                return Err(ProjectError(format!(
                    "deploy unit {:?} repeats a name or a path",
                    unit.name
                )));
            }
        }
        Ok(project)
    }

    /// `known` holds the package folders of the base and the head. A unit in a package goes with it, and a unit in none is always reached.
    pub fn units_for(&self, pick: &Pick, known: &BTreeSet<String>) -> Vec<&DeployUnit> {
        match pick {
            Pick::All { .. } => self.deploy_units.iter().collect(),
            Pick::Some { entries, removed } => self
                .deploy_units
                .iter()
                .filter(|unit| {
                    unit.package(known).is_none_or(|package| {
                        entries.contains_key(package) || removed.contains(package)
                    })
                })
                .collect(),
        }
    }
}
