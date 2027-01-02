//! A GitHub job with no time limit can run for 6 hours, and the host then cancels it with no word.

use super::before::{Texts, old_texts, read_already};
use super::{Run, is_workflow, text_of};
use crate::deploy_start::{line_of, yaml};
use crate::git;
use crate::report::Location;
use crate::work::CheckError;
use crate::work::has_modules_folder;
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value;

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
    let (bases, new) = old_of(run, &changed)?;
    // The jobs with no limit of each workflow that the change touched or deleted, read only when a new one asks.
    let mut left: Option<Vec<(String, Value)>> = None;
    let mut found = Vec::new();
    for (file, text, now) in asked {
        let was = if changed.contains(file) {
            bases.get(file.as_str()).cloned().flatten()
        } else {
            Some(text.clone())
        };
        let old = was.map(|old| unlimited(&old)).unwrap_or_default();
        let is_old = |name: &str| old.iter().any(|(had, _)| had == name);
        let mut fresh: Vec<&(String, Value)> =
            now.iter().filter(|(name, _)| !is_old(name)).collect();
        // A job that moved unchanged into a new workflow is old.
        if !fresh.is_empty() && new.contains(file.as_str()) {
            if left.is_none() {
                left = Some(left_jobs(run, &new)?);
            }
            fresh.retain(|job| !left.iter().flatten().any(|had| had == *job));
        }
        for (name, _) in fresh {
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

/// The jobs with no limit that left a workflow that the change touched or deleted, but for those in `new`: the base had them there, and they stand there no longer.
fn left_jobs(run: &Run<'_>, new: &BTreeSet<String>) -> Result<Vec<(String, Value)>, CheckError> {
    let held = read_already(run);
    let mut texts = Vec::new();
    let mut unread = Vec::new();
    for change in run.changes {
        let path = &change.path;
        if !is_workflow(path) || has_modules_folder(path) || new.contains(path) {
            continue;
        }
        let read = run.old_workflows.and_then(|read| read.get(path));
        if let Some(bytes) = held.as_ref().and_then(|texts| texts.held.get(path)) {
            let was = String::from_utf8(bytes.clone()).ok();
            texts.extend(was.map(|was| (path.clone(), was)));
        } else if let Some(Some(was)) = read {
            texts.push((path.clone(), was.clone()));
        } else {
            unread.push(path.clone());
        }
    }
    for (path, bytes) in git::texts_at(run.root, run.base, &unread)? {
        texts.extend(String::from_utf8(bytes).ok().map(|was| (path, was)));
    }
    let mut left = Vec::new();
    for (path, was) in texts {
        let stands = text_of(run.root, &path).map_or_else(Vec::new, |now| jobs(&now));
        let gone = unlimited(&was)
            .into_iter()
            .filter(|job| !stands.iter().any(|(had, _)| had == job));
        left.extend(gone);
    }
    Ok(left)
}

/// The text at the base of each changed workflow, None for a new one, and which of them the base had not at their path.
type Old = (BTreeMap<String, Option<String>>, BTreeSet<String>);

/// The check read them for its added lines; elsewhere only these files are read, unless another job read all changed files already, or a file may have moved.
fn old_of(run: &Run<'_>, files: &[String]) -> Result<Old, CheckError> {
    let mut new = BTreeSet::new();
    if files.is_empty() {
        return Ok((BTreeMap::new(), new));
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
                _ => {
                    new.insert(file.clone());
                    match read_already(run) {
                        Some(texts) => from(&texts, file),
                        None if may_have_moved => from(&*old_texts(run)?, file),
                        None => None,
                    }
                }
            };
            found.insert(file.clone(), was);
        }
        return Ok((found, new));
    }
    if let Some(texts) = read_already(run) {
        new.extend(
            files
                .iter()
                .filter(|file| !texts.held.contains_key(*file))
                .cloned(),
        );
        let found = files
            .iter()
            .map(|file| (file.clone(), from(&texts, file)))
            .collect();
        return Ok((found, new));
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
    new.extend(
        files
            .iter()
            .filter(|file| !held.contains_key(*file))
            .cloned(),
    );
    let found = files
        .iter()
        .map(|file| {
            let was = match (&all, held.get(file)) {
                (_, Some(bytes)) => text(bytes),
                (Some(texts), None) => from(texts, file),
                (None, None) => None,
            };
            (file.clone(), was)
        })
        .collect();
    Ok((found, new))
}

/// The name and the steps of each job that runs on a machine and names no limit.
fn unlimited(text: &str) -> Vec<(String, Value)> {
    let jobs = jobs(text).into_iter();
    jobs.filter_map(|(job, has_limit)| (!has_limit).then_some(job))
        .collect()
}

/// Each job that runs on a machine, with its name, its steps and whether it names a limit. A job that calls another workflow takes the limits of that one.
fn jobs(text: &str) -> Vec<((String, Value), bool)> {
    let Ok(value) = yaml(text) else {
        return Vec::new();
    };
    let jobs = value.get("jobs").and_then(|jobs| jobs.as_mapping());
    let mut found = Vec::new();
    for (name, job) in jobs.into_iter().flatten() {
        let (Some(name), Some(job)) = (name.as_str(), job.as_mapping()) else {
            continue;
        };
        if !job.contains_key("uses") {
            let steps = job.get("steps").cloned().unwrap_or(Value::Null);
            let has_limit = job.contains_key("timeout-minutes");
            found.push(((name.to_owned(), steps), has_limit));
        }
    }
    found
}
