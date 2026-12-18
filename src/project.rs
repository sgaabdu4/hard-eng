use crate::graph::Pick;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::Path;

const FILE: &str = "hard-eng.json";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub schema_version: u32,
    pub deploy_units: Vec<DeployUnit>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeployUnit {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectError(String);

impl fmt::Display for ProjectError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "hard-eng.json is not valid: {}", self.0)
    }
}

impl std::error::Error for ProjectError {}

impl Project {
    pub fn read(root: &Path) -> Result<Project, ProjectError> {
        let text = fs::read_to_string(root.join(FILE))
            .map_err(|error| ProjectError(format!("the file cannot be read: {error}")))?;
        Project::from_json(&text)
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
        let mut names = BTreeSet::new();
        let mut paths = BTreeSet::new();
        for unit in &project.deploy_units {
            let parts: Vec<&str> = unit.path.split('/').collect();
            if unit.name.is_empty()
                || parts
                    .iter()
                    .any(|part| part.is_empty() || *part == "." || *part == "..")
            {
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

    pub fn units_for(&self, pick: &Pick) -> Vec<&DeployUnit> {
        match pick {
            Pick::All { .. } => self.deploy_units.iter().collect(),
            Pick::Some { entries, removed } => self
                .deploy_units
                .iter()
                .filter(|unit| entries.contains_key(&unit.path) || removed.contains(&unit.path))
                .collect(),
        }
    }
}
