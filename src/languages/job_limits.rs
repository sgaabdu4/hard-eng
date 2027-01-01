//! A GitHub job with no time limit can run for 6 hours, and the host then cancels it with no word.

use super::before::old_texts;
use super::{Run, text_of};
use crate::deploy_start::{line_of, yaml};
use crate::report::Location;
use crate::work::CheckError;

pub(super) const RULE: &str = "job-time-limit";
const MESSAGE: &str = "this job has no `timeout-minutes`; GitHub waits 6 hours";

/// Each job of the changed workflows that runs on a machine and names no limit, and that the base did not
/// have so already. The base is read from the texts that the check holds, so no copy of it is made.
pub(super) fn missing(run: &Run<'_>, workflows: &[String]) -> Result<Vec<Location>, CheckError> {
    let mut found = Vec::new();
    for file in workflows {
        let Some(text) = text_of(run.root, file) else {
            continue;
        };
        let now = unlimited(&text);
        if now.is_empty() {
            continue;
        }
        let was = old_text(run, file, &text)?.map(|old| unlimited(&old));
        let old = was.unwrap_or_default();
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

/// The text of the file at the base: None for a new file.
fn old_text(run: &Run<'_>, file: &str, now: &str) -> Result<Option<String>, CheckError> {
    if !run.changes.iter().any(|change| change.path == file) {
        return Ok(Some(now.to_owned()));
    }
    let texts = old_texts(run)?;
    if let Some(bytes) = texts.held.get(file) {
        return Ok(String::from_utf8(bytes.clone()).ok());
    }
    Ok(texts.moved.get(file).and_then(|(_, text)| text.clone()))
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
