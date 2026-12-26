//! Files that a tool installed for agents belong to the tool. No job but secrets and packages judges them, and a check names them.
//! The rules for documents ask their own question and read the pages of a skill that no installer's record names.

use crate::docs;
use crate::git::{self, Change};
use crate::unjudged::{NO_JOB, START, places};
use crate::work::{self, CheckError, has_modules_folder};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

const AGENTS: [&str; 3] = [".agents", ".claude", ".codex"];
const SKILLS: &str = "skills";
const HOOKS: &str = ".hooks/";
/// Programs of the older Hard Eng, which stand in `.hooks/` at the root.
const OLDER: [&str; 4] = ["hard-eng.py", "failures.py", "polling.py", "previews.py"];

fn skills_at(parts: &[&str]) -> Option<usize> {
    parts.windows(3).position(
        |three| matches!(three, [agent, folder, _] if AGENTS.contains(agent) && *folder == SKILLS),
    )
}

pub(crate) fn is_in_skills(path: &str) -> bool {
    skills_folder(path).is_some()
}

/// The folder of installed skills that holds the path, with a slash at its end.
pub(crate) fn skills_folder(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('/').collect();
    let at = skills_at(&parts)?;
    Some(parts.get(..at + 2)?.join("/") + "/")
}

fn holds_older(root: &Path) -> bool {
    OLDER
        .iter()
        .any(|name| git::is_project_file(root, &format!("{HOOKS}{name}")))
}

fn is_of_older(root: &Path, path: &str) -> bool {
    path.starts_with(HOOKS) && holds_older(root)
}

pub(crate) fn is_foreign(root: &Path, path: &str) -> bool {
    is_in_skills(path) || is_of_older(root, path)
}

/// Code can move into these folders, so a change that takes a source away still counts each new one there.
pub(crate) fn moved<'a>(
    root: &Path,
    changes: &'a [Change],
    base_files: &[String],
) -> BTreeSet<&'a str> {
    let is_taken = changes
        .iter()
        .any(|change| change.deleted && work::is_own_source(root, &change.path));
    changes
        .iter()
        .filter(|change| {
            is_taken
                && !change.deleted
                && crate::tsc::is_source(&change.path)
                && !has_modules_folder(&change.path)
                && is_foreign(root, &change.path)
                && !base_files.contains(&change.path)
        })
        .map(|change| change.path.as_str())
        .collect()
}

/// One line for each cause that left a changed file out.
pub(crate) fn lines(root: &Path, changes: &[Change], base_files: &[String]) -> Vec<String> {
    let changed = |is_one: &dyn Fn(&str) -> bool| -> Vec<&str> {
        changes
            .iter()
            .map(|change| change.path.as_str())
            .filter(|path| !has_modules_folder(path) && is_one(path))
            .collect()
    };
    let causes = [
        (
            "the older Hard Eng",
            changed(&|path| is_of_older(root, path)),
        ),
        (
            "skills of agents",
            changed(&|path| {
                is_in_skills(path) && !docs::is_judged_skill_page(root, changes, base_files, path)
            }),
        ),
    ];
    causes
        .into_iter()
        .filter_map(|(cause, files)| {
            let shown = places("changed", &files)?;
            Some(format!("{START}{NO_JOB}: {cause}, {shown}"))
        })
        .collect()
}

/// Fallow stops a run at a hidden folder with a source file that it does not read, unless its settings name the folder.
pub(crate) fn unread_by_fallow(root: &Path, settings: &str) -> Result<String, CheckError> {
    let bad = || CheckError("the settings of Fallow have not the expected form".into());
    let mut settings: Value = serde_json::from_str(settings).map_err(|_| bad())?;
    let patterns = settings
        .get_mut("ignorePatterns")
        .and_then(Value::as_array_mut)
        .ok_or_else(bad)?;
    patterns.extend(
        AGENTS
            .iter()
            .map(|agent| Value::from(format!("**/{agent}/{SKILLS}/**"))),
    );
    if holds_older(root) {
        patterns.push(Value::from(format!("{HOOKS}**")));
    }
    Ok(settings.to_string())
}
