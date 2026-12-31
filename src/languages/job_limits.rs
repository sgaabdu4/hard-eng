//! A GitHub job with no time limit can run for 6 hours, and the host then cancels it with no word.

use super::text_of;
use crate::deploy_start::{line_of, yaml};
use crate::report::Location;
use std::path::Path;

pub(super) const RULE: &str = "job-time-limit";
const MESSAGE: &str = "this job has no `timeout-minutes`, so GitHub lets it run for up to 6 hours and then cancels it with no word. Set `timeout-minutes` a little above its usual time";

/// Each job of the workflows that runs on a machine and names no limit. A job that calls another workflow takes the limits of that one.
pub(super) fn missing(root: &Path, workflows: &[String]) -> Vec<Location> {
    let mut found = Vec::new();
    for file in workflows {
        let Some(text) = text_of(root, file) else {
            continue;
        };
        let Ok(value) = yaml(&text) else {
            continue;
        };
        let jobs = value.get("jobs").and_then(|jobs| jobs.as_mapping());
        for (name, job) in jobs.into_iter().flatten() {
            let (Some(name), Some(job)) = (name.as_str(), job.as_mapping()) else {
                continue;
            };
            if job.contains_key("uses") || job.contains_key("timeout-minutes") {
                continue;
            }
            found.push(Location {
                file: file.clone(),
                line: Some(line_of(&text, name, file)),
                rule: Some(RULE.to_owned()),
                message: Some(MESSAGE.to_owned()),
            });
        }
    }
    found
}
