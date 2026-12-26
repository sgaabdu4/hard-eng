//! Which commit of a branch passed a job on GitLab last. A job after it judges what came since, so a push that
//! failed cannot hide below a later one.

use crate::forms::{is_name, is_object_id};
use crate::git;
use crate::gitlab::{self, Gitlab, is_project_path};
use crate::host_write::url_path;
use crate::pipeline::HOSTS;
use crate::work::CheckError;
use serde::Deserialize;
use std::path::Path;
use std::process::ExitCode;

pub(crate) const FLAG: &str = "--last-passed";
const USAGE: &str = "usage: hard-eng stage --last-passed <check|verify>, in a job of GitLab";
/// The word for a branch where no commit is known to have passed.
const NONE: &str = "none";
/// The word before the oldest commit that was looked at, when none passed and older ones were not looked at.
const RED: &str = "red";
/// How many pipelines one answer of GitLab holds. Each one costs one more question.
const PAGE: usize = 100;

#[derive(Deserialize)]
struct Pipeline {
    id: u64,
    sha: String,
}

#[derive(Deserialize)]
struct Job {
    name: String,
    status: String,
    #[serde(rename = "ref")]
    branch: Option<String>,
    /// Only a pipeline of the branch itself counts.
    tag: Option<bool>,
    commit: Option<Commit>,
}

#[derive(Deserialize)]
struct Commit {
    id: String,
}

struct Asked {
    host: Gitlab,
    project: String,
    branch: String,
    head: String,
}

fn asked(get: &dyn Fn(&str) -> Option<String>) -> Result<Asked, String> {
    let given = |name: &str, holds: &dyn Fn(&str) -> bool| {
        let value = get(name).filter(|value| holds(value));
        value.ok_or_else(|| format!("{name} is not valid"))
    };
    let address = given("CI_SERVER_URL", &|_| true)?;
    let token = given("CI_JOB_TOKEN", &|token| !token.is_empty())?;
    let project = given("CI_PROJECT_PATH", &is_project_path)?;
    Ok(Asked {
        host: Gitlab::of_job(gitlab::address(&address)?, token).map_err(|error| error.0)?,
        project: format!("/projects/{}", project.replace('/', "%2F")),
        branch: given("CI_COMMIT_BRANCH", &is_name)?,
        head: given("CI_COMMIT_SHA", &is_object_id)?,
    })
}

impl Asked {
    /// Whether the job passed there. None where the pipeline is not one of the branch.
    fn has_passed(&self, pipeline: &Pipeline, job: &str) -> Result<Option<bool>, CheckError> {
        let path = format!("{}/pipelines/{}/jobs", self.project, pipeline.id);
        let mut jobs: Vec<Job> = self.host.all(&path)?;
        jobs.retain(|one| {
            one.tag == Some(false)
                && one.branch.as_ref() == Some(&self.branch)
                && one.commit.as_ref().is_some_and(|it| it.id == pipeline.sha)
        });
        let has_passed = |one: &Job| one.name == job && one.status == "success";
        Ok((!jobs.is_empty()).then(|| jobs.iter().any(has_passed)))
    }

    fn last(&self, root: &Path, job: &str) -> Result<String, CheckError> {
        let branch = url_path(&self.branch).replace('/', "%2F");
        let path = format!("{}/pipelines?ref={branch}&per_page={PAGE}", self.project);
        // A commit that this branch does not hold any more says nothing about it.
        let is_held = |commit: &str| {
            is_object_id(commit)
                && git::merge_base(root, commit, &self.head).is_ok_and(|shared| shared == commit)
        };
        let mut oldest: Option<Pipeline> = None;
        // A branch can be red for longer than one answer. The green pipelines alone reach further back.
        for more in ["", "&status=success"] {
            let pipelines: Vec<Pipeline> = self.host.json(&format!("{path}{more}"))?;
            let is_all = pipelines.len() < PAGE;
            for pipeline in pipelines.into_iter().filter(|one| is_held(&one.sha)) {
                match self.has_passed(&pipeline, job)? {
                    Some(true) => return Ok(pipeline.sha),
                    Some(false) if oldest.as_ref().is_none_or(|old| pipeline.id < old.id) => {
                        oldest = Some(pipeline);
                    }
                    _ => {}
                }
            }
            if is_all && more.is_empty() {
                return Ok(NONE.to_owned());
            }
        }
        let oldest = oldest.map(|old| format!("{RED} {}", old.sha));
        oldest.ok_or_else(|| {
            CheckError(format!(
                "the newest {PAGE} pipelines hold none of this branch"
            ))
        })
    }
}

/// The commit, `none`, or `red` with the oldest commit that was looked at. The error is one line.
pub fn answer(
    job: &str,
    root: &Path,
    get: &dyn Fn(&str) -> Option<String>,
) -> Result<String, String> {
    if !HOSTS.contains(&job) {
        return Err(USAGE.to_owned());
    }
    asked(get)?.last(root, job).map_err(|error| error.0)
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let [job] = words else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match answer(job, Path::new("."), &|name| std::env::var(name).ok()) {
        Ok(commit) => {
            println!("{commit}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("hard-eng stage: the last commit that passed is not known: {why}");
            ExitCode::FAILURE
        }
    }
}
