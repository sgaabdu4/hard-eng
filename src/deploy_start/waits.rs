//! The runs that a request waits for, read from the workflows of a project.

use super::github::{self, Files, Run};
use super::scripts;
use super::{OTHERS, Project, Start};
use std::collections::BTreeSet;
use yaml_serde::Value as Yaml;

pub(crate) type Read<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// The start of the names of branches that stay, such as `release/2`.
const STAY: [&str; 5] = ["maintenance", "release", "releases", "stable", "support"];

/// If work on one change goes to this branch, and not only what is merged.
fn is_of_one_change(branch: &str) -> bool {
    let is_kept = |(start, _): (&str, &str)| STAY.contains(&start);
    OTHERS.contains(&branch) || branch.split_once('/').is_some_and(|name| !is_kept(name))
}

/// If a request is open when this run starts. A push to a branch of work brings its run into the request too.
fn is_before_the_merge(start: &Start) -> bool {
    match start {
        Start::Request(_) | Start::Queue(_) => true,
        Start::Push(branch) => is_of_one_change(branch),
        Start::Unclear(start) => is_before_the_merge(start),
        _ => false,
    }
}

/// Each run that starts while a request is open.
pub(super) fn runs(
    project: &Project<'_>,
    files: &Files,
    mut each: impl FnMut(&str, &Yaml, &Run<'_>),
) {
    for (path, text) in files {
        let mut names: BTreeSet<String> = github::branches(&github::reached(files, path));
        names.extend(project.base_branch.map(str::to_owned));
        for (event, filter) in github::events(text) {
            for (start, _, actions) in github::starts(project, &event, filter, &names) {
                if !is_before_the_merge(&start) {
                    continue;
                }
                for default in project.defaults(&names) {
                    let run = Run {
                        event: &event,
                        start: &start,
                        branch: start.branch().unwrap_or(&default),
                        head: None,
                        actions: actions.clone(),
                        default: &default,
                    };
                    each(path, text, &run);
                }
            }
        }
    }
}

/// The workflows that a person can start and whose run for this commit a script of the job looks for.
pub(super) fn asked<'a>(job: &Yaml, files: &'a Files, read: &Read<'_>) -> BTreeSet<&'a str> {
    let commands = scripts::of_job(job).into_iter();
    let texts = commands.map(|command| scripts::whole(&command, read));
    let texts: Vec<String> = texts.filter(|text| scripts::looks_for_runs(text)).collect();
    let by_hand = files.iter().filter(|(_, text)| {
        let events = github::events(text);
        events.iter().any(|(name, _)| name == "workflow_dispatch")
    });
    let is_asked = |path: &&str| {
        let name = path.rsplit('/').next().unwrap_or(path);
        texts.iter().any(|text| text.contains(name))
    };
    let paths = by_hand.map(|(path, _)| path.as_str());
    paths.filter(is_asked).collect()
}
