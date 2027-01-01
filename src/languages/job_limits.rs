//! A GitHub job with no time limit can run for 6 hours, and the host then cancels it with no word.

use super::before::{Texts, old_texts, read_already};
use super::{Run, text_of};
use crate::deploy_start::{line_of, yaml};
use crate::git;
use crate::report::Location;
use crate::work::CheckError;
use std::collections::BTreeMap;

pub(super) const RULE: &str = "job-time-limit";
const MESSAGE: &str = "this job has no `timeout-minutes`; GitHub waits 6 hours";

/// Each job of the changed workflows that runs on a machine and names no limit, and that the base did not
/// have so already. The base is read from the texts that the check holds, so no copy of it is made.
pub(super) fn missing(run: &Run<'_>, workflows: &[String]) -> Result<Vec<Location>, CheckError> {
    let mut asked = Vec::new();
    for file in workflows {
        let Some(text) = text_of(run.root, file) else {
            continue;
        };
        let now = unlimited(&text);
        if !now.is_empty() {
            asked.push((file, text, now));
        }
    }
    let changed: Vec<String> = asked
        .iter()
        .map(|(file, ..)| (*file).clone())
        .filter(|file| run.changes.iter().any(|change| change.path == *file))
        .collect();
    let bases = old_of(run, &changed)?;
    let mut found = Vec::new();
    for (file, text, now) in asked {
        let was = if changed.contains(file) {
            bases.get(file.as_str()).cloned().flatten()
        } else {
            Some(text.clone())
        };
        let old = was.map(|old| unlimited(&old)).unwrap_or_default();
        for name in now.iter().filter(|name| !old.contains(name)) {
            found.push(Location {
                file: file.clone(),
                line: Some(line_of(&text, name, file)),
                rule: Some(RULE.to_owned()),
                message: Some(MESSAGE.to_owned()),
            });
        }
    }
    Ok(found)
}

/// The text at the base of each changed workflow, None for a new one. The check read them for its added lines; elsewhere only these files are read, unless another job read all changed files already, or a file may have moved.
fn old_of(run: &Run<'_>, files: &[String]) -> Result<BTreeMap<String, Option<String>>, CheckError> {
    if files.is_empty() {
        return Ok(BTreeMap::new());
    }
    let text = |bytes: &Vec<u8>| String::from_utf8(bytes.clone()).ok();
    let from = |texts: &Texts, file: &String| {
        let held = texts.held.get(file).map(text);
        let moved = || texts.moved.get(file).and_then(|(_, was)| was.clone());
        held.unwrap_or_else(moved)
    };
    if let Some(read) = run.old_workflows {
        // An old text can only have come here when a file was deleted, or when a changed workflow lost most of its base text.
        let may_have_moved = run.changes.iter().any(|change| change.deleted)
            || read.iter().any(|(path, was)| {
                let was = was.as_deref().unwrap_or_default();
                !was.is_empty()
                    && text_of(run.root, path).is_none_or(|now| git::mostly_left(was, &now))
            });
        let mut found = BTreeMap::new();
        for file in files {
            let was = match read.get(file) {
                // The check holds an empty text for a file that is new at its path.
                Some(Some(was)) if !was.is_empty() => Some(was.clone()),
                // A file the base lacks is new, unless an old one moved here or aside for it.
                _ => match read_already(run) {
                    Some(texts) => from(&texts, file),
                    None if may_have_moved => from(&*old_texts(run)?, file),
                    None => None,
                },
            };
            found.insert(file.clone(), was);
        }
        return Ok(found);
    }
    if let Some(texts) = read_already(run) {
        return Ok(files
            .iter()
            .map(|file| (file.clone(), from(&texts, file)))
            .collect());
    }
    let held: BTreeMap<String, Vec<u8>> = git::texts_at(run.root, run.base, files)?
        .into_iter()
        .collect();
    let is_moved = run.changes.iter().any(|change| change.deleted)
        && files.iter().any(|file| !held.contains_key(file));
    let all = if is_moved {
        Some(old_texts(run)?)
    } else {
        None
    };
    Ok(files
        .iter()
        .map(|file| {
            let was = match (&all, held.get(file)) {
                (_, Some(bytes)) => text(bytes),
                (Some(texts), None) => from(texts, file),
                (None, None) => None,
            };
            (file.clone(), was)
        })
        .collect())
}

/// The names of the jobs that run on a machine and name no limit. A job that calls another workflow takes the limits of that one.
fn unlimited(text: &str) -> Vec<String> {
    let Ok(value) = yaml(text) else {
        return Vec::new();
    };
    let jobs = value.get("jobs").and_then(|jobs| jobs.as_mapping());
    let mut names = Vec::new();
    for (name, job) in jobs.into_iter().flatten() {
        let (Some(name), Some(job)) = (name.as_str(), job.as_mapping()) else {
            continue;
        };
        if !job.contains_key("uses") && !job.contains_key("timeout-minutes") {
            names.push(name.to_owned());
        }
    }
    names
}
