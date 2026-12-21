use crate::decision::Found;
use crate::git::{self, GitError};
use crate::host::{Artifact, Host, Job, Run};
use crate::jobs;
use crate::record::{Kind, Outcome, Record};
use crate::stage::{Class, JobSpec, Prior, Stage, Witness, identity};
use crate::tools::sha256_hex;
use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::Path;

const MAX_RECORD: u64 = 8 * 1024 * 1024;

pub struct Ask<'a> {
    pub root: &'a Path,
    pub repo: &'a str,
    pub workflow: &'a str,
    pub tool_lock: &'a str,
    pub base_branch: &'a str,
    pub release_branch: &'a str,
    pub candidates: &'a [String],
    pub jobs: &'a [JobSpec],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub head: String,
    pub job: Option<String>,
    pub fact: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Gathered {
    pub priors: BTreeMap<String, Vec<Prior>>,
    pub gaps: Vec<Gap>,
}

pub fn job_spec(
    root: &Path,
    tree: &str,
    workflow: &str,
    tool_lock: &str,
    name: &str,
    class: Class,
    scope: Vec<String>,
) -> Result<JobSpec, GitError> {
    Ok(JobSpec {
        name: name.to_owned(),
        class,
        definition: digest(root, tree, workflow)?,
        tools: digest(root, tree, tool_lock)?,
        scope,
    })
}

fn digest(root: &Path, tree: &str, path: &str) -> Result<String, GitError> {
    if git::files_at(root, tree, path)? != [path] {
        return Err(GitError(format!("{path} is not a file of tree {tree}")));
    }
    Ok(sha256_hex(format!("{tree}:{path}").as_bytes()))
}

const COMMIT_ID: &str = "the candidate is not a commit id";
const RUNS_UNREAD: &str = "runs: the reply is missing, unreadable or cut short";
const JOBS_UNREAD: &str = "jobs: the reply is missing, unreadable or cut short";
const COMPARE_UNREAD: &str = "compare: the reply is missing or unreadable";
const ARTIFACTS_UNREAD: &str = "artifacts: the reply is missing, unreadable or cut short";
const NO_RUN: &str = "runs.workflow_runs[]: no request run of the workflow";
const JOB_TWICE: &str = "jobs.jobs[].name: named twice";
const ARTIFACT_TWICE: &str = "artifacts.artifacts[].name: named twice";
const DOWNLOAD: &str = "the archive cannot be downloaded";
const NOT_LOCAL: &str = "the run commit is not local";
const SCOPE: &str = "the changed files of the request cannot be read";
const INPUTS: &str = "the definition or tool pin of the run tree cannot be read";
const NO_HOST_JOB: &str = "no host job runs this job";

struct Request {
    repo: String,
    repo_id: u64,
    stage: Stage,
    tree: String,
    base: String,
}

pub fn gather(ask: &Ask, host: &Host) -> Gathered {
    let mut gathered = Gathered::default();
    let mut heads: Vec<&String> = ask.candidates.iter().collect();
    heads.sort_unstable();
    heads.dedup();
    for head in heads {
        gather_one(ask, host, head, &mut gathered);
    }
    gathered
}

fn holds(holds: bool, fact: &'static str) -> Result<(), &'static str> {
    if holds { Ok(()) } else { Err(fact) }
}

fn commit_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64)
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn gather_one(ask: &Ask, host: &Host, head: &str, gathered: &mut Gathered) {
    let gap = |job: Option<&JobSpec>, fact| Gap {
        head: head.to_owned(),
        job: job.map(|spec| spec.name.clone()),
        fact,
    };
    let (run, request) = match run_and_request(ask, host, head) {
        Ok(found) => found,
        Err(fact) => return gathered.gaps.push(gap(None, fact)),
    };
    let Ok(host_jobs) = host.jobs(ask.repo, run.id, run.run_attempt) else {
        return gathered.gaps.push(gap(None, JOBS_UNREAD));
    };
    let mut archives: BTreeMap<&str, Result<Vec<u8>, &'static str>> = BTreeMap::new();
    for spec in ask.jobs {
        if let Some(host_job) = jobs::host_job(&spec.name) {
            archives
                .entry(host_job)
                .or_insert_with(|| job_holds(&host_jobs, host_job, &run).map(|()| Vec::new()));
        }
    }
    let mut scope = None;
    if archives.values().any(Result::is_ok) {
        if let Err(fact) = compare_holds(ask, host, &request, head) {
            return gathered.gaps.push(gap(None, fact));
        }
        let Ok(artifacts) = host.artifacts(ask.repo, run.id) else {
            return gathered.gaps.push(gap(None, ARTIFACTS_UNREAD));
        };
        for (host_job, archive) in &mut archives {
            if archive.is_ok() {
                *archive = download(ask, host, &run, &request, &artifacts, host_job);
            }
        }
        scope = git::changed_between(ask.root, &request.base, head, "").ok();
        if scope.is_none() {
            gathered.gaps.push(gap(None, SCOPE));
        }
    }
    for spec in ask.jobs {
        let Some(host_job) = jobs::host_job(&spec.name) else {
            gathered.gaps.push(gap(Some(spec), NO_HOST_JOB));
            continue;
        };
        let bytes = match archives.get(host_job) {
            Some(Ok(bytes)) => bytes,
            Some(Err(fact)) => {
                gathered.gaps.push(gap(Some(spec), fact));
                continue;
            }
            None => continue,
        };
        let inputs = run_inputs(ask, spec, &request);
        if inputs.is_none() {
            gathered.gaps.push(gap(Some(spec), INPUTS));
        }
        let found = open(bytes, &spec.name);
        let record_scope = match &found {
            Found::Record(record) => record.subject.paths.clone(),
            Found::NoArtifact | Found::Expired | Found::Unreadable(_) | Found::Ambiguous => {
                Vec::new()
            }
        };
        let prior = Prior {
            witness: Witness {
                repo: request.repo.clone(),
                stage: request.stage,
                workflow: run.path.clone(),
                run_id: run.id.to_string(),
                job: spec.name.clone(),
                tree: request.tree.clone(),
                inputs,
                head_holds_base: true,
                attempt: run.run_attempt,
                newest_attempt: run.run_attempt,
                job_conclusion: Outcome::Success,
                ran_steps: true,
                scope: scope.clone(),
            },
            found,
            scope: record_scope,
        };
        gathered
            .priors
            .entry(spec.name.clone())
            .or_default()
            .push(prior);
    }
}

fn run_and_request(ask: &Ask, host: &Host, head: &str) -> Result<(Run, Request), &'static str> {
    holds(commit_id(head), COMMIT_ID)?;
    let runs = host.runs(ask.repo, head).map_err(|_| RUNS_UNREAD)?;
    let run = runs
        .into_iter()
        .filter(|run| run.path == ask.workflow && run.event == "pull_request")
        .max_by_key(|run| run.id)
        .ok_or(NO_RUN)?;
    holds(run.head_sha == head, "runs.workflow_runs[].head_sha")?;
    let repository = run
        .repository
        .as_ref()
        .ok_or("runs.workflow_runs[].repository")?;
    let repo = repository
        .full_name
        .clone()
        .ok_or("runs.workflow_runs[].repository.full_name")?;
    holds(
        repo.eq_ignore_ascii_case(ask.repo),
        "runs.workflow_runs[].repository.full_name",
    )?;
    let repo_id = repository.id.ok_or("runs.workflow_runs[].repository.id")?;
    let head_repository = run
        .head_repository
        .as_ref()
        .ok_or("runs.workflow_runs[].head_repository")?;
    holds(
        head_repository.full_name.eq_ignore_ascii_case(ask.repo),
        "runs.workflow_runs[].head_repository.full_name",
    )?;
    holds(run.status == "completed", "runs.workflow_runs[].status")?;
    holds(
        run.conclusion.as_deref() == Some("success"),
        "runs.workflow_runs[].conclusion",
    )?;
    let commit = run
        .head_commit
        .as_ref()
        .ok_or("runs.workflow_runs[].head_commit")?;
    holds(
        commit.id.as_deref() == Some(head),
        "runs.workflow_runs[].head_commit.id",
    )?;
    let tree = git::tree_of(ask.root, head).map_err(|_| NOT_LOCAL)?;
    holds(
        commit.tree_id == tree,
        "runs.workflow_runs[].head_commit.tree_id",
    )?;
    let Some([pull]) = run.pull_requests.as_deref() else {
        return Err("runs.workflow_runs[].pull_requests");
    };
    holds(
        pull.head.sha == head,
        "runs.workflow_runs[].pull_requests[].head.sha",
    )?;
    let head_end = pull
        .head
        .repo
        .as_ref()
        .ok_or("runs.workflow_runs[].pull_requests[].head.repo")?;
    holds(
        head_end.id == Some(repo_id),
        "runs.workflow_runs[].pull_requests[].head.repo.id",
    )?;
    let base_end = pull
        .base
        .repo
        .as_ref()
        .ok_or("runs.workflow_runs[].pull_requests[].base.repo")?;
    holds(
        base_end.id == Some(repo_id),
        "runs.workflow_runs[].pull_requests[].base.repo.id",
    )?;
    let stage = if pull.base.git_ref == ask.base_branch {
        Stage::TaskRequest
    } else if pull.base.git_ref == ask.release_branch {
        Stage::ReleaseRequest
    } else {
        return Err("runs.workflow_runs[].pull_requests[].base.ref");
    };
    holds(
        commit_id(&pull.base.sha),
        "runs.workflow_runs[].pull_requests[].base.sha",
    )?;
    let request = Request {
        repo,
        repo_id,
        stage,
        tree,
        base: pull.base.sha.clone(),
    };
    Ok((run, request))
}

fn job_holds(host_jobs: &[Job], host_job: &str, run: &Run) -> Result<(), &'static str> {
    let mut named = host_jobs.iter().filter(|job| job.name == host_job);
    let job = match (named.next(), named.next()) {
        (Some(job), None) => job,
        (None, _) => return Err("jobs.jobs[].name"),
        (Some(_), Some(_)) => return Err(JOB_TWICE),
    };
    holds(job.run_id == Some(run.id), "jobs.jobs[].run_id")?;
    holds(job.head_sha == run.head_sha, "jobs.jobs[].head_sha")?;
    holds(
        job.run_attempt == Some(run.run_attempt),
        "jobs.jobs[].run_attempt",
    )?;
    holds(job.status == "completed", "jobs.jobs[].status")?;
    holds(
        job.conclusion.as_deref() == Some("success"),
        "jobs.jobs[].conclusion",
    )?;
    let steps = job
        .steps
        .as_deref()
        .filter(|steps| !steps.is_empty())
        .ok_or("jobs.jobs[].steps")?;
    for step in steps {
        holds(step.status == "completed", "jobs.jobs[].steps[].status")?;
        holds(
            step.conclusion.as_deref() == Some("success"),
            "jobs.jobs[].steps[].conclusion",
        )?;
    }
    Ok(())
}

fn compare_holds(
    ask: &Ask,
    host: &Host,
    request: &Request,
    head: &str,
) -> Result<(), &'static str> {
    let compared = host
        .compare(ask.repo, &request.base, head)
        .map_err(|_| COMPARE_UNREAD)?;
    let base = compared.base_commit.as_ref().ok_or("compare.base_commit")?;
    holds(base.sha == request.base, "compare.base_commit.sha")?;
    holds(
        compared.merge_base_commit.sha == request.base,
        "compare.merge_base_commit.sha",
    )?;
    holds(
        compared.status.as_deref() == Some("ahead"),
        "compare.status",
    )
}

fn run_inputs(ask: &Ask, spec: &JobSpec, request: &Request) -> Option<String> {
    let earlier = job_spec(
        ask.root,
        &request.tree,
        ask.workflow,
        ask.tool_lock,
        &spec.name,
        spec.class,
        Vec::new(),
    )
    .ok()?;
    Some(identity(&earlier, &request.tree, &request.base))
}

fn download(
    ask: &Ask,
    host: &Host,
    run: &Run,
    request: &Request,
    artifacts: &[Artifact],
    host_job: &str,
) -> Result<Vec<u8>, &'static str> {
    let wanted = format!("records-{host_job}-{}", run.run_attempt);
    let mut named = artifacts.iter().filter(|artifact| artifact.name == wanted);
    let artifact = match (named.next(), named.next()) {
        (Some(artifact), None) => artifact,
        (None, _) => return Err("artifacts.artifacts[].name"),
        (Some(_), Some(_)) => return Err(ARTIFACT_TWICE),
    };
    holds(!artifact.expired, "artifacts.artifacts[].expired")?;
    let owner = artifact
        .workflow_run
        .as_ref()
        .ok_or("artifacts.artifacts[].workflow_run")?;
    holds(owner.id == run.id, "artifacts.artifacts[].workflow_run.id")?;
    holds(
        owner.head_sha == run.head_sha,
        "artifacts.artifacts[].workflow_run.head_sha",
    )?;
    holds(
        owner.repository_id == Some(request.repo_id),
        "artifacts.artifacts[].workflow_run.repository_id",
    )?;
    holds(
        owner.head_repository_id == Some(request.repo_id),
        "artifacts.artifacts[].workflow_run.head_repository_id",
    )?;
    host.download(ask.repo, artifact.id).map_err(|_| DOWNLOAD)
}

fn open(bytes: &[u8], job: &str) -> Found {
    if job == jobs::ANALYZE {
        return Found::Unreadable("the analyzer report is not read by the stage adapter".into());
    }
    let mut archive = match zip::ZipArchive::new(Cursor::new(bytes)) {
        Ok(archive) => archive,
        Err(error) => return Found::Unreadable(format!("not a zip archive: {error}")),
    };
    let own = format!("{job}.json");
    let mut records = Vec::new();
    for index in 0..archive.len() {
        let mut entry = match archive.by_index(index) {
            Ok(entry) => entry,
            Err(error) => return Found::Unreadable(format!("an entry cannot be opened: {error}")),
        };
        let name = match entry.name() {
            Ok(name) => name.into_owned(),
            Err(error) => return Found::Unreadable(format!("an entry name is not valid: {error}")),
        };
        if !entry.is_file() || name.rsplit('/').next() != Some(own.as_str()) {
            continue;
        }
        let mut text = String::new();
        if let Err(error) = (&mut entry).take(MAX_RECORD).read_to_string(&mut text) {
            return Found::Unreadable(format!("{name} cannot be read: {error}"));
        }
        match Record::from_json(&text) {
            Ok(record) => records.push(record),
            Err(error) => return Found::Unreadable(format!("{name} is not a record: {error}")),
        }
    }
    let mut mine = records
        .into_iter()
        .filter(|record| matches!(&record.kind, Kind::CheckJob { job: named } if named == job));
    match (mine.next(), mine.next()) {
        (Some(record), None) => Found::Record(Box::new(record)),
        (None, _) => Found::NoArtifact,
        _ => Found::Ambiguous,
    }
}
