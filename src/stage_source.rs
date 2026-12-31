//! What the stage asks a host after a merge. GitHub answers from its runs, and GitLab from the pipelines of the
//! merge request, read with the token of the job.

use crate::git;
use crate::gitlab::{self, Gitlab};
use crate::host::{
    Artifact, ArtifactRun, CommitPull, Compared, EndRepo, HeadCommit, Host, HostError, Job,
    RepoName, Run, RunRef, RunRepository, Sha, Step, Stop,
};
use crate::install::gitlab::PIPELINE;
use crate::own_git;
use crate::record::Packed;
use crate::stage_host::RUN_STEP;
use crate::work::CheckError;
use serde::Deserialize;
use std::cell::OnceCell;
use std::path::Path;

pub trait Source {
    fn commit_pulls(&self, repo: &str, commit: &str) -> Result<Vec<CommitPull>, HostError>;
    fn runs(&self, repo: &str, head: &str) -> Result<Vec<Run>, HostError>;
    fn jobs(&self, repo: &str, run: u64, attempt: u32) -> Result<Vec<Job>, HostError>;
    fn artifacts(&self, repo: &str, run: u64) -> Result<Vec<Artifact>, HostError>;
    fn compare(&self, repo: &str, base: &str, head: &str) -> Result<Compared, HostError>;
    fn download(&self, repo: &str, artifact: u64) -> Result<Vec<u8>, HostError>;
    /// How this host packs the archives that `download` gives.
    fn packed(&self) -> Packed;
    fn stopped(&self) -> Option<Stop>;
}

impl Source for Host {
    fn commit_pulls(&self, repo: &str, commit: &str) -> Result<Vec<CommitPull>, HostError> {
        Host::commit_pulls(self, repo, commit)
    }

    fn runs(&self, repo: &str, head: &str) -> Result<Vec<Run>, HostError> {
        Host::runs(self, repo, head, "pull_request")
    }

    fn jobs(&self, repo: &str, run: u64, attempt: u32) -> Result<Vec<Job>, HostError> {
        Host::jobs(self, repo, run, attempt)
    }

    fn artifacts(&self, repo: &str, run: u64) -> Result<Vec<Artifact>, HostError> {
        Host::artifacts(self, repo, run)
    }

    fn compare(&self, repo: &str, base: &str, head: &str) -> Result<Compared, HostError> {
        Host::compare(self, repo, base, head)
    }

    fn download(&self, repo: &str, artifact: u64) -> Result<Vec<u8>, HostError> {
        Host::download(self, repo, artifact)
    }

    fn packed(&self) -> Packed {
        Packed::ByGithub
    }

    fn stopped(&self) -> Option<Stop> {
        Host::stopped(self)
    }
}

#[derive(Deserialize)]
struct Request {
    iid: u64,
    sha: Option<String>,
    source_branch: String,
    target_branch: String,
    source_project_id: Option<u64>,
    target_project_id: u64,
    merged_at: Option<String>,
    head_pipeline: Option<Pipeline>,
}

#[derive(Clone, Deserialize)]
struct Pipeline {
    id: u64,
    sha: String,
    status: String,
    source: String,
}

#[derive(Deserialize)]
struct PipelineJob {
    id: u64,
    name: String,
    status: String,
    duration: Option<f64>,
    commit: Option<Commit>,
    #[serde(default)]
    artifacts: Vec<Kept>,
}

#[derive(Deserialize)]
struct Commit {
    id: String,
}

#[derive(Deserialize)]
struct Kept {
    file_type: String,
}

/// The merged request of the pushed commit, with its newest pipeline.
struct Found {
    request: Request,
    pipeline: Pipeline,
}

/// The answers of GitLab in the words of GitHub. A pipeline has one attempt: a job that ran again takes the place of the first one.
pub struct GitlabJobs<'a> {
    host: Gitlab,
    root: &'a Path,
    pushed: &'a str,
    found: OnceCell<Option<Found>>,
}

fn failed(error: CheckError) -> HostError {
    HostError(error.0)
}

fn conclusion(status: &str) -> Option<String> {
    let word = match status {
        "success" => "success",
        "failed" => "failure",
        "canceled" => "cancelled",
        "skipped" => "skipped",
        _ => return None,
    };
    Some(word.to_owned())
}

fn status(conclusion: Option<&String>) -> String {
    let word = if conclusion.is_some() {
        "completed"
    } else {
        "in_progress"
    };
    word.to_owned()
}

impl<'a> GitlabJobs<'a> {
    /// `address`: the instance, as its runner names it. `token`: the one of the job.
    pub fn new(
        address: &str,
        token: String,
        root: &'a Path,
        pushed: &'a str,
    ) -> Result<GitlabJobs<'a>, String> {
        let host = Gitlab::of_job(gitlab::address(address)?, token).map_err(|error| error.0)?;
        Ok(GitlabJobs {
            host,
            root,
            pushed,
            found: OnceCell::new(),
        })
    }

    fn requests(&self, repo: &str, commit: &str) -> Result<Vec<Request>, HostError> {
        let path = format!(
            "{}/repository/commits/{commit}/merge_requests",
            project(repo)
        );
        self.host.all(&path).map_err(failed)
    }

    fn found(&self, repo: &str, head: &str) -> Result<Option<&Found>, HostError> {
        if self.found.get().is_none() {
            let listed = self.requests(repo, self.pushed)?;
            let mut named = listed.iter().filter(|one| one.sha.as_deref() == Some(head));
            let found = match (named.next(), named.next()) {
                (Some(one), None) => self.request(repo, one.iid)?,
                _ => None,
            };
            let _ = self.found.set(found);
        }
        let found = self.found.get().and_then(Option::as_ref);
        Ok(found.filter(|found| found.pipeline.sha == head))
    }

    fn request(&self, repo: &str, number: u64) -> Result<Option<Found>, HostError> {
        let path = format!("{}/merge_requests/{number}", project(repo));
        let request: Request = self.host.json(&path).map_err(failed)?;
        let Some(pipeline) = request.head_pipeline.clone() else {
            return Ok(None);
        };
        // After a squash no branch holds the head, so the clone of the job lacks it.
        if git::tree_of(self.root, &pipeline.sha).is_err() {
            let kept = format!("refs/merge-requests/{number}/head");
            let _ = own_git::fetched(self.root, &kept);
        }
        Ok(Some(Found { request, pipeline }))
    }

    fn listed(&self, repo: &str, run: u64) -> Result<Vec<PipelineJob>, HostError> {
        let path = format!("{}/pipelines/{run}/jobs", project(repo));
        self.host.all(&path).map_err(failed)
    }

    /// The request that `runs` found, for the run that it named.
    fn of(&self, run: u64) -> Result<&Found, HostError> {
        let found = self.found.get().and_then(Option::as_ref);
        found
            .filter(|found| found.pipeline.id == run)
            .ok_or_else(|| HostError("another pipeline".to_owned()))
    }
}

fn project(repo: &str) -> String {
    format!("/projects/{}", repo.replace('/', "%2F"))
}

impl Source for GitlabJobs<'_> {
    fn commit_pulls(&self, repo: &str, commit: &str) -> Result<Vec<CommitPull>, HostError> {
        let end = |git_ref: String, sha: String, id: Option<u64>| RunRef {
            git_ref,
            sha,
            repo: id.map(|id| EndRepo { id: Some(id) }),
        };
        let found = self.requests(repo, commit)?.into_iter();
        let pulls = found.map(|one| CommitPull {
            number: one.iid,
            merged_at: one.merged_at,
            head: end(
                one.source_branch,
                one.sha.unwrap_or_default(),
                one.source_project_id,
            ),
            base: end(
                one.target_branch,
                String::new(),
                Some(one.target_project_id),
            ),
            body: None,
        });
        Ok(pulls.collect())
    }

    fn runs(&self, repo: &str, head: &str) -> Result<Vec<Run>, HostError> {
        let Some(Found { request, pipeline }) = self.found(repo, head)? else {
            return Ok(Vec::new());
        };
        let tree = git::tree_of(self.root, head).ok();
        let conclusion = conclusion(&pipeline.status);
        let event = match pipeline.source.as_str() {
            "merge_request_event" => "pull_request",
            other => other,
        };
        Ok(vec![Run {
            id: pipeline.id,
            path: PIPELINE.to_owned(),
            head_sha: pipeline.sha.clone(),
            event: event.to_owned(),
            run_attempt: 1,
            status: status(conclusion.as_ref()),
            conclusion,
            head_repository: Some(RepoName {
                full_name: repo.to_owned(),
                id: request.source_project_id,
            }),
            head_commit: tree.map(|tree_id| HeadCommit {
                id: Some(pipeline.sha.clone()),
                tree_id,
            }),
            pull_requests: None,
            repository: Some(RunRepository {
                id: Some(request.target_project_id),
                full_name: Some(repo.to_owned()),
            }),
            head_branch: Some(request.source_branch.clone()),
            referenced_workflows: None,
        }])
    }

    fn jobs(&self, repo: &str, run: u64, attempt: u32) -> Result<Vec<Job>, HostError> {
        let branch = &self.of(run)?.request.source_branch;
        let jobs = self.listed(repo, run)?.into_iter().map(|job| {
            let conclusion = conclusion(&job.status);
            let ran = job.duration.is_some_and(|seconds| seconds > 0.0);
            let step = Step {
                name: RUN_STEP.into(),
                status: status(conclusion.as_ref()),
                conclusion: conclusion.clone(),
            };
            Job {
                id: Some(job.id),
                name: job.name,
                head_sha: job.commit.map(|commit| commit.id).unwrap_or_default(),
                run_attempt: Some(attempt),
                status: step.status.clone(),
                conclusion,
                steps: Some(if ran { vec![step] } else { Vec::new() }),
                run_id: Some(run),
                head_branch: Some(branch.clone()),
                started_at: None,
                completed_at: None,
            }
        });
        Ok(jobs.collect())
    }

    /// The archive of a job has the number of the job.
    fn artifacts(&self, repo: &str, run: u64) -> Result<Vec<Artifact>, HostError> {
        let Found { request, pipeline } = self.of(run)?;
        let archives = self.listed(repo, run)?.into_iter().map(|job| Artifact {
            id: job.id,
            name: format!("records-{}-1", job.name),
            expired: !job.artifacts.iter().any(|kept| kept.file_type == "archive"),
            workflow_run: Some(ArtifactRun {
                id: run,
                head_sha: pipeline.sha.clone(),
                repository_id: Some(request.target_project_id),
                head_repository_id: request.source_project_id,
                head_branch: Some(request.source_branch.clone()),
            }),
        });
        Ok(archives.collect())
    }

    fn compare(&self, _: &str, base: &str, head: &str) -> Result<Compared, HostError> {
        let shared = git::merge_base(self.root, base, head)
            .map_err(|_| HostError("the two commits are not in this clone".to_owned()))?;
        let is_held = shared == base;
        Ok(Compared {
            base_commit: Some(Sha {
                sha: base.to_owned(),
            }),
            merge_base_commit: Sha { sha: shared },
            behind_by: u64::from(!is_held),
            status: Some(if is_held { "ahead" } else { "diverged" }.to_owned()),
        })
    }

    fn download(&self, repo: &str, artifact: u64) -> Result<Vec<u8>, HostError> {
        let path = format!("{}/jobs/{artifact}/artifacts", project(repo));
        let bytes = self.host.redirected(&path).map_err(failed)?;
        bytes.ok_or_else(|| HostError(format!("GET {path}: the job has no archive")))
    }

    fn packed(&self) -> Packed {
        Packed::ByGitlab
    }

    fn stopped(&self) -> Option<Stop> {
        None
    }
}
