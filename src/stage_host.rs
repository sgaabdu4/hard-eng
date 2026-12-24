use crate::decision::Found;
use crate::forms::is_object_id;
use crate::git::{self, GitError};
use crate::host::{Artifact, ArtifactRun, CommitPull, Host, Job, Run, Step};
use crate::jobs;
use crate::record::{self, Kind, Outcome, Record, Unread, read_archive};
use crate::stage::{Class, JobSpec, Prior, Stage, Witness, identity};
use crate::tools::sha256_hex;
use crate::verify::Reports;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::path::Path;

pub struct Ask<'a> {
    pub root: &'a Path,
    pub repo: &'a str,
    pub workflow: &'a str,
    pub tool_lock: &'a str,
    pub base_branch: &'a str,
    pub release_branch: &'a str,
    pub pushed: &'a str,
    pub before: &'a str,
    pub prefix: &'a str,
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
    /// The commit that a request run took as its base, when that is not the one it was given.
    pub shared: Option<String>,
    pub priors: BTreeMap<String, Vec<Prior>>,
    /// By request head: the coverage reports that the verify archive of its run holds for the tree of that run.
    pub reports: BTreeMap<String, Reports>,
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
        key: None,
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
const PULLS_UNREAD: &str = "pulls: the reply is missing, unreadable or cut short";
const REQUEST_TWICE: &str = "pulls[].head.sha: named twice";
const NO_RUN: &str = "runs.workflow_runs[]: no request run of the workflow";
const RUN_TWICE: &str = "runs.workflow_runs[].id: named twice";
const JOB_TWICE: &str = "jobs.jobs[].name: named twice";
const ARTIFACT_TWICE: &str = "artifacts.artifacts[].name: named twice";
const DOWNLOAD: &str = "the archive cannot be downloaded";
const NOT_LOCAL: &str = "the run tree is not in the local store";
const SCOPE: &str = "the changed files of the request cannot be read";
const INPUTS: &str = "the definition or tool pin of the run tree cannot be read";
const NO_HOST_JOB: &str = "no host job runs this job";

struct Request {
    repo_id: Option<u64>,
    stage: Stage,
    tree: String,
    fault: Option<&'static str>,
}

struct JobFacts {
    attempt: u32,
    conclusion: Outcome,
    ran_steps: bool,
    fault: Option<&'static str>,
}

enum Seen {
    Facts(JobFacts),
    Doubled,
}

struct Archive {
    read: Result<Result<record::Archive, Unread>, Found>,
    gap: Option<&'static str>,
    fault: bool,
}

#[derive(Default)]
struct Newest {
    top: u32,
    zero: bool,
}

impl Newest {
    fn see(&mut self, attempt: Option<u32>) {
        if let Some(attempt) = attempt {
            self.zero |= attempt == 0;
            self.top = self.top.max(attempt);
        }
    }

    fn attempt(&self) -> u32 {
        if self.zero { 0 } else { self.top }
    }
}

pub fn gather(ask: &Ask, host: &Host) -> Gathered {
    let mut gathered = Gathered::default();
    let mut heads: Vec<&String> = ask.candidates.iter().collect();
    heads.sort_unstable();
    heads.dedup();
    let pulls = OnceCell::new();
    for head in heads {
        gather_one(ask, host, head, &pulls, &mut gathered);
    }
    gathered
}

fn pulls_of<'a>(
    ask: &Ask,
    host: &Host,
    pulls: &'a OnceCell<Option<Vec<CommitPull>>>,
) -> Option<&'a [CommitPull]> {
    pulls
        .get_or_init(|| host.commit_pulls(ask.repo, ask.pushed).ok())
        .as_deref()
}

fn holds(holds: bool, fact: &'static str) -> Result<(), &'static str> {
    if holds { Ok(()) } else { Err(fact) }
}

fn records_attempt(name: &str) -> Option<u32> {
    let (_, attempt) = name.strip_prefix("records-")?.rsplit_once('-')?;
    attempt.parse().ok()
}

fn gather_one(
    ask: &Ask,
    host: &Host,
    head: &str,
    pulls: &OnceCell<Option<Vec<CommitPull>>>,
    gathered: &mut Gathered,
) {
    let gap = |job: Option<&JobSpec>, fact| Gap {
        head: head.to_owned(),
        job: job.map(|spec| spec.name.clone()),
        fact,
    };
    if !is_object_id(head) {
        return gathered.gaps.push(gap(None, COMMIT_ID));
    }
    let Ok(runs) = host.runs(ask.repo, head) else {
        return gathered.gaps.push(gap(None, RUNS_UNREAD));
    };
    let Some(run) = runs
        .iter()
        .filter(|run| run.path == ask.workflow && run.event == "pull_request")
        .max_by_key(|run| run.id)
    else {
        return gathered.gaps.push(gap(None, NO_RUN));
    };
    let mut newest = Newest::default();
    let mut entries = 0;
    for entry in runs.iter().filter(|entry| entry.id == run.id) {
        entries += 1;
        newest.see(Some(entry.run_attempt));
    }
    let request = match request_of(ask, run, head, entries, pulls_of(ask, host, pulls)) {
        Ok(request) => request,
        Err(fact) => return gathered.gaps.push(gap(None, fact)),
    };
    if let Some(fact) = request.fault {
        gathered.gaps.push(gap(None, fact));
    }
    let Ok(host_jobs) = host.jobs(ask.repo, run.id, run.run_attempt) else {
        if request.fault.is_none() {
            gathered.gaps.push(gap(None, JOBS_UNREAD));
        }
        return;
    };
    for job in &host_jobs {
        newest.see(job.run_attempt);
    }
    let mut seen: BTreeMap<&str, Result<Seen, &'static str>> = BTreeMap::new();
    for spec in ask.jobs {
        if let Some(host_job) = jobs::host_job(&spec.name) {
            seen.entry(host_job)
                .or_insert_with(|| job_facts(&host_jobs, host_job, run));
        }
    }
    let read: Vec<(&str, &JobFacts)> = seen
        .iter()
        .filter_map(|(host_job, entry)| match entry {
            Ok(Seen::Facts(facts)) => Some((*host_job, facts)),
            Ok(Seen::Doubled) | Err(_) => None,
        })
        .collect();
    let mut fault = request.fault;
    let mut head_holds_base = false;
    let mut scope = None;
    if fault.is_none() && read.iter().any(|(_, facts)| facts.fault.is_none()) {
        match compare_holds(ask, host, head) {
            Ok(shared) => {
                head_holds_base = true;
                gathered.shared = shared;
                scope = git::changed_between(ask.root, ask.before, &request.tree, "").ok();
            }
            Err(fact) => {
                gathered.gaps.push(gap(None, fact));
                fault = Some(fact);
            }
        }
    }
    let mut archives: BTreeMap<&str, Archive> = BTreeMap::new();
    if !read.is_empty() {
        match host.artifacts(ask.repo, run.id) {
            Ok(artifacts) => {
                for artifact in &artifacts {
                    newest.see(records_attempt(&artifact.name));
                }
                for (host_job, _) in &read {
                    archives.insert(
                        host_job,
                        archive(ask, host, run, &request, &artifacts, host_job),
                    );
                }
            }
            Err(_) => {
                if fault.is_none() {
                    gathered.gaps.push(gap(None, ARTIFACTS_UNREAD));
                }
                for (host_job, _) in &read {
                    archives.insert(
                        host_job,
                        Archive {
                            read: Err(Found::Unreadable("the artifact list cannot be read".into())),
                            gap: None,
                            fault: false,
                        },
                    );
                }
            }
        }
    }
    if head_holds_base && scope.is_none() {
        gathered.gaps.push(gap(None, SCOPE));
    }
    let mut job_gap = |spec, fact| {
        if fault.is_none() {
            gathered.gaps.push(gap(Some(spec), fact));
        }
    };
    let mut priors: Vec<Prior> = Vec::new();
    for spec in ask.jobs {
        let Some(host_job) = jobs::host_job(&spec.name) else {
            job_gap(spec, NO_HOST_JOB);
            continue;
        };
        let witness = |inputs, facts: Option<&JobFacts>| Witness {
            repo: ask.repo.to_owned(),
            stage: request.stage,
            workflow: ask.workflow.to_owned(),
            run_id: run.id.to_string(),
            job: spec.name.clone(),
            tree: request.tree.clone(),
            inputs,
            head_holds_base: head_holds_base && facts.is_some(),
            attempt: facts.map_or(run.run_attempt, |facts| facts.attempt),
            newest_attempt: newest.attempt(),
            job_conclusion: facts.map_or(Outcome::Failure, |facts| facts.conclusion),
            ran_steps: facts.is_some_and(|facts| facts.ran_steps),
            scope: facts.and(scope.clone()),
        };
        let (facts, archive) = match (seen.get(host_job), archives.get(host_job)) {
            (Some(Ok(Seen::Facts(facts))), Some(archive)) => (facts, archive),
            (Some(Ok(Seen::Doubled)), _) => {
                job_gap(spec, JOB_TWICE);
                priors.push(Prior {
                    witness: witness(None, None),
                    found: Found::Ambiguous,
                    scope: Vec::new(),
                });
                continue;
            }
            (Some(Err(fact)), _) => {
                job_gap(spec, fact);
                continue;
            }
            _ => continue,
        };
        if let Some(fact) = facts.fault.or(archive.gap) {
            job_gap(spec, fact);
        }
        let inputs = if fault.is_none() && facts.fault.is_none() && !archive.fault {
            let inputs = run_inputs(ask, spec, &request);
            if inputs.is_none() {
                job_gap(spec, INPUTS);
            }
            inputs
        } else {
            None
        };
        let found = match &archive.read {
            Ok(read) => open(read, &spec.name),
            Err(found) => found.clone(),
        };
        let record_scope = match &found {
            Found::Record(record) => record
                .subject
                .paths
                .iter()
                .map(|path| format!("{}{path}", ask.prefix))
                .collect(),
            Found::NoArtifact | Found::Expired | Found::Unreadable(_) | Found::Ambiguous => {
                Vec::new()
            }
        };
        priors.push(Prior {
            witness: witness(inputs, Some(facts)),
            found,
            scope: record_scope,
        });
    }
    if let Some(Ok(Ok(read))) = archives.remove(jobs::VERIFY_HOST).map(|kept| kept.read) {
        let own = read
            .reports
            .into_iter()
            .filter(|report| report.tree == request.tree);
        gathered.reports.insert(
            head.to_owned(),
            own.map(|report| (report.start, report.bytes)).collect(),
        );
    }
    for prior in priors {
        gathered
            .priors
            .entry(prior.witness.job.clone())
            .or_default()
            .push(prior);
    }
}

fn request_of(
    ask: &Ask,
    run: &Run,
    head: &str,
    entries: usize,
    pulls: Option<&[CommitPull]>,
) -> Result<Request, &'static str> {
    holds(run.head_sha == head, "runs.workflow_runs[].head_sha")?;
    let head_repository = run
        .head_repository
        .as_ref()
        .ok_or("runs.workflow_runs[].head_repository")?;
    holds(
        head_repository.full_name.eq_ignore_ascii_case(ask.repo),
        "runs.workflow_runs[].head_repository.full_name",
    )?;
    holds(run.status == "completed", "runs.workflow_runs[].status")?;
    let mut named = pulls
        .ok_or(PULLS_UNREAD)?
        .iter()
        .filter(|pull| pull.head.sha == head);
    let pull = match (named.next(), named.next()) {
        (Some(pull), None) => pull,
        (None, _) => return Err("pulls[].head.sha"),
        (Some(_), Some(_)) => return Err(REQUEST_TWICE),
    };
    let stage = if pull.base.git_ref == ask.base_branch {
        Stage::TaskRequest
    } else if pull.base.git_ref == ask.release_branch {
        Stage::ReleaseRequest
    } else {
        return Err("pulls[].base.ref");
    };
    let commit = run
        .head_commit
        .as_ref()
        .ok_or("runs.workflow_runs[].head_commit")?;
    let tree = commit.tree_id.clone();
    holds(
        is_object_id(&tree) && git::tree_of(ask.root, &tree).is_ok_and(|stored| stored == tree),
        NOT_LOCAL,
    )?;
    if let Ok(named) = git::tree_of(ask.root, head) {
        holds(named == tree, "runs.workflow_runs[].head_commit.tree_id")?;
    }
    let repo_id = run.repository.as_ref().and_then(|repository| repository.id);
    Ok(Request {
        repo_id,
        stage,
        tree,
        fault: run_fault(ask, run, pull, head, entries).err(),
    })
}

fn run_fault(
    ask: &Ask,
    run: &Run,
    pull: &CommitPull,
    head: &str,
    entries: usize,
) -> Result<(), &'static str> {
    holds(entries == 1, RUN_TWICE)?;
    let repository = run
        .repository
        .as_ref()
        .ok_or("runs.workflow_runs[].repository")?;
    let repo = repository
        .full_name
        .as_deref()
        .ok_or("runs.workflow_runs[].repository.full_name")?;
    holds(
        repo.eq_ignore_ascii_case(ask.repo),
        "runs.workflow_runs[].repository.full_name",
    )?;
    let repo_id = repository.id.ok_or("runs.workflow_runs[].repository.id")?;
    holds(
        run.head_repository
            .as_ref()
            .is_some_and(|named| named.id == Some(repo_id)),
        "runs.workflow_runs[].head_repository.id",
    )?;
    holds(
        run.conclusion.as_deref() == Some("success"),
        "runs.workflow_runs[].conclusion",
    )?;
    let branch = run
        .head_branch
        .as_deref()
        .filter(|branch| !branch.is_empty())
        .ok_or("runs.workflow_runs[].head_branch")?;
    holds(pull.head.git_ref == branch, "pulls[].head.ref")?;
    for called in run.referenced_workflows.iter().flatten() {
        let path = called
            .path
            .as_deref()
            .ok_or("runs.workflow_runs[].referenced_workflows[].path")?;
        let sha = called
            .sha
            .as_deref()
            .ok_or("runs.workflow_runs[].referenced_workflows[].sha")?;
        let pinned = path.split_once('@').is_some_and(|(text, commit)| {
            let here = text
                .to_ascii_lowercase()
                .starts_with(&format!("{}/", ask.repo.to_ascii_lowercase()));
            !text.is_empty()
                && commit.len() == 40
                && is_object_id(commit)
                && commit == sha
                && (!here || commit == run.head_sha)
        });
        holds(pinned, "runs.workflow_runs[].referenced_workflows[].sha")?;
    }
    holds(
        run.head_commit
            .as_ref()
            .is_some_and(|commit| commit.id.as_deref() == Some(head)),
        "runs.workflow_runs[].head_commit.id",
    )?;
    let head_end = pull.head.repo.as_ref().ok_or("pulls[].head.repo")?;
    holds(head_end.id == Some(repo_id), "pulls[].head.repo.id")?;
    let base_end = pull.base.repo.as_ref().ok_or("pulls[].base.repo")?;
    holds(base_end.id == Some(repo_id), "pulls[].base.repo.id")
}

fn job_facts(host_jobs: &[Job], host_job: &str, run: &Run) -> Result<Seen, &'static str> {
    let mut named = host_jobs.iter().filter(|job| job.name == host_job);
    let job = match (named.next(), named.next()) {
        (Some(job), None) => job,
        (None, _) => return Err("jobs.jobs[].name"),
        (Some(_), Some(_)) => return Ok(Seen::Doubled),
    };
    holds(job.head_sha == run.head_sha, "jobs.jobs[].head_sha")?;
    let attempt = job.run_attempt.ok_or("jobs.jobs[].run_attempt")?;
    let conclusion = match job.conclusion.as_deref() {
        Some("success") => Outcome::Success,
        Some("failure" | "timed_out" | "action_required") => Outcome::Failure,
        Some("cancelled") => Outcome::Cancelled,
        Some("skipped") => Outcome::Skipped,
        Some("neutral") => Outcome::Neutral,
        _ => return Err("jobs.jobs[].conclusion"),
    };
    let steps = job.steps.as_deref().ok_or("jobs.jobs[].steps")?;
    let ran_steps = !steps.is_empty()
        && steps.iter().all(|step| {
            step.status == "completed"
                && step
                    .conclusion
                    .as_deref()
                    .is_some_and(|word| word != "skipped")
        });
    Ok(Seen::Facts(JobFacts {
        attempt,
        conclusion,
        ran_steps,
        fault: job_fault(job, run, steps).err(),
    }))
}

fn job_fault(job: &Job, run: &Run, steps: &[Step]) -> Result<(), &'static str> {
    holds(job.run_id == Some(run.id), "jobs.jobs[].run_id")?;
    holds(
        job.head_branch == run.head_branch,
        "jobs.jobs[].head_branch",
    )?;
    holds(
        job.run_attempt == Some(run.run_attempt),
        "jobs.jobs[].run_attempt",
    )?;
    holds(job.status == "completed", "jobs.jobs[].status")?;
    holds(
        job.conclusion.as_deref() == Some("success"),
        "jobs.jobs[].conclusion",
    )?;
    holds(!steps.is_empty(), "jobs.jobs[].steps")?;
    for step in steps {
        holds(step.status == "completed", "jobs.jobs[].steps[].status")?;
        holds(
            step.conclusion.as_deref() == Some("success"),
            "jobs.jobs[].steps[].conclusion",
        )?;
    }
    Ok(())
}

/// The merge of an earlier release is a commit that the base branch lacks. When its files are those of the newest commit
/// that both have, the head holds all of it.
fn brings_nothing(root: &Path, before: &str, head: &str, shared: &str) -> bool {
    git::merge_base(root, before, head).is_ok_and(|found| found == shared)
        && git::tree_of(root, shared)
            .is_ok_and(|files| git::tree_of(root, before).is_ok_and(|own| own == files))
}

/// Says that the head holds all of `before`, and names the shared commit when `before` is the merge of an earlier release.
fn compare_holds(ask: &Ask, host: &Host, head: &str) -> Result<Option<String>, &'static str> {
    let compared = host
        .compare(ask.repo, ask.before, head)
        .map_err(|_| COMPARE_UNREAD)?;
    let base = compared.base_commit.as_ref().ok_or("compare.base_commit")?;
    holds(base.sha == ask.before, "compare.base_commit.sha")?;
    let shared = &compared.merge_base_commit.sha;
    if *shared != ask.before {
        holds(
            brings_nothing(ask.root, ask.before, head, shared),
            "compare.merge_base_commit.sha",
        )?;
        holds(
            compared.status.as_deref() == Some("diverged"),
            "compare.status",
        )?;
        return Ok(Some(shared.clone()));
    }
    holds(compared.behind_by == 0, "compare.behind_by")?;
    holds(
        compared.status.as_deref() == Some("ahead"),
        "compare.status",
    )?;
    Ok(None)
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
    Some(identity(&earlier, &request.tree, ask.before))
}

fn owner_fault(owner: &ArtifactRun, run: &Run, request: &Request) -> Result<(), &'static str> {
    holds(
        owner.head_branch == run.head_branch,
        "artifacts.artifacts[].workflow_run.head_branch",
    )?;
    holds(
        owner.repository_id == request.repo_id,
        "artifacts.artifacts[].workflow_run.repository_id",
    )?;
    holds(
        owner.head_repository_id == request.repo_id,
        "artifacts.artifacts[].workflow_run.head_repository_id",
    )
}

fn archive(
    ask: &Ask,
    host: &Host,
    run: &Run,
    request: &Request,
    artifacts: &[Artifact],
    host_job: &str,
) -> Archive {
    let refused = |found: Found, fact| Archive {
        read: Err(found),
        gap: Some(fact),
        fault: false,
    };
    let other_run = || Found::Unreadable("the artifact belongs to another run".into());
    let wanted = format!("records-{host_job}-{}", run.run_attempt);
    let mut named = artifacts.iter().filter(|artifact| artifact.name == wanted);
    let artifact = match (named.next(), named.next()) {
        (Some(artifact), None) => artifact,
        (None, _) => return refused(Found::NoArtifact, "artifacts.artifacts[].name"),
        (Some(_), Some(_)) => return refused(Found::Ambiguous, ARTIFACT_TWICE),
    };
    if artifact.expired {
        return refused(Found::Expired, "artifacts.artifacts[].expired");
    }
    let Some(owner) = artifact.workflow_run.as_ref() else {
        return refused(other_run(), "artifacts.artifacts[].workflow_run");
    };
    if owner.id != run.id {
        return refused(other_run(), "artifacts.artifacts[].workflow_run.id");
    }
    if owner.head_sha != run.head_sha {
        return refused(other_run(), "artifacts.artifacts[].workflow_run.head_sha");
    }
    let fault = owner_fault(owner, run, request).err();
    match host.download(ask.repo, artifact.id) {
        Ok(bytes) => Archive {
            read: Ok(read_archive(&bytes)),
            gap: fault,
            fault: fault.is_some(),
        },
        Err(_) => Archive {
            read: Err(Found::Unreadable(DOWNLOAD.into())),
            gap: fault.or(Some(DOWNLOAD)),
            fault: fault.is_some(),
        },
    }
}

fn open(read: &Result<record::Archive, Unread>, job: &str) -> Found {
    if job == jobs::ANALYZE {
        return Found::Unreadable("the analyzer report is not read by the stage adapter".into());
    }
    let archive = match read {
        Ok(archive) => archive,
        Err(unread) => {
            return Found::Unreadable(format!("the archive is not read: {}", unread.word()));
        }
    };
    let own = format!("{job}.json");
    let mut records = Vec::new();
    for (name, text) in &archive.records {
        if name.rsplit('/').next() != Some(own.as_str()) {
            continue;
        }
        match Record::from_json(text) {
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
