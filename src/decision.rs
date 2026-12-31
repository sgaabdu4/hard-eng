use crate::evals::Fault;
use crate::host::{Job, Pull};
use crate::jobs;
use crate::packages::unix_seconds;
use crate::record::{Kind, Outcome, Record, Writer, decimal};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    Record(Box<Record>),
    NoArtifact,
    Expired,
    Unreadable(String),
    Ambiguous,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFact {
    pub id: u64,
    pub head_sha: String,
    pub attempt: u32,
    pub status: String,
    /// The end of the whole run, with the jobs that the project added to it.
    pub conclusion: Option<String>,
    pub head_repo: Option<String>,
    /// Whether the host names the asked pull request for this run.
    pub is_named: bool,
    /// For a GitLab pipeline, the number of the newest job of each name. `None` for GitHub.
    pub job_ids: Option<BTreeMap<String, u64>>,
}

pub struct Facts<'a> {
    pub repo: &'a str,
    pub workflow: &'a str,
    pub first: &'a Pull,
    pub last: &'a Pull,
    pub expected: &'a [String],
    pub head_tree: &'a str,
    pub run: Option<&'a RunFact>,
    pub jobs: &'a [Job],
    pub records: &'a BTreeMap<String, Found>,
    /// What the review and the proofs of the head leave open.
    pub unsettled: &'a [Reason],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    NotOpen(String),
    OtherRepository(String),
    Fork(Option<String>),
    Prototype(String),
    WorkflowChanged(Vec<String>),
    HeadMoved { was: String, now: String },
    BaseMoved { was: String, now: String },
    NoRun,
    RunNamesNoRequest(u64),
    RunNotFinished(String),
    NoHostJob,
    JobMissing,
    JobAmbiguous,
    JobOtherHead,
    JobNotFinished(String),
    JobSkipped,
    JobCancelled,
    JobNeutral,
    JobFailed(String),
    JobUnknownResult(String),
    OlderAttempt { record: u32, run: u32 },
    OtherRun { record: String, run: u64 },
    ForgedWriter,
    NoRecord,
    RecordExpired,
    RecordUnreadable(String),
    RecordAmbiguous,
    OtherTree,
    OtherBase,
    RecordNotSuccess,
    ReviewMissing { next: String },
    ReviewOutdated { read: String, next: String },
    ReviewOpen { points: usize, next: String },
    ReviewUnreadable { file: String, next: String },
    LookMissing { next: String },
    LookOpen { points: usize, next: String },
    DesignUnapproved { what: String, next: String },
    PlanMissing { why: String, next: String },
    ProofMissing { file: String, next: String },
    ProofFailed { file: String, why: String },
    ConfigElsewhere(String),
    ConfigInvalid { commit: String, why: String },
    NotReady,
    IncludeElsewhere(String),
    PipelineFault(Vec<String>),
    MergedResults(String),
    ForbiddenVariable(Vec<String>),
    VariablesUnread(u16),
    OlderJob { record: String, run: u64 },
    Worded(String),
    Eval(Fault),
    ProjectRed { check: String, ended: String },
    ProjectOpen { check: String, status: String },
    TooSlow { job: String, took: u64, limit: u64 },
}

impl Reason {
    pub fn word(&self) -> &'static str {
        match self {
            Reason::NotOpen(_) => "not-open",
            Reason::OtherRepository(_) => "other-repository",
            Reason::Fork(_) => "fork",
            Reason::Prototype(_) => "prototype",
            Reason::WorkflowChanged(_) => "workflow-changed",
            Reason::HeadMoved { .. } => "head-moved",
            Reason::BaseMoved { .. } => "base-moved",
            Reason::NoRun => "no-run",
            Reason::RunNamesNoRequest(_) => "run-names-no-request",
            Reason::RunNotFinished(_) => "run-not-finished",
            Reason::NoHostJob => "no-host-job",
            Reason::JobMissing => "job-missing",
            Reason::JobAmbiguous => "job-ambiguous",
            Reason::JobOtherHead => "job-other-head",
            Reason::JobNotFinished(_) => "job-not-finished",
            Reason::JobSkipped => "job-skipped",
            Reason::JobCancelled => "job-cancelled",
            Reason::JobNeutral => "job-neutral",
            Reason::JobFailed(_) => "job-failed",
            Reason::JobUnknownResult(_) => "job-unknown-result",
            Reason::OlderAttempt { .. } => "older-attempt",
            Reason::OtherRun { .. } => "other-run",
            Reason::ForgedWriter => "forged-writer",
            Reason::NoRecord => "no-record",
            Reason::RecordExpired => "record-expired",
            Reason::RecordUnreadable(_) => "record-unreadable",
            Reason::RecordAmbiguous => "record-ambiguous",
            Reason::OtherTree => "other-tree",
            Reason::OtherBase => "other-base",
            Reason::RecordNotSuccess => "record-not-success",
            Reason::ReviewMissing { .. } => "review-missing",
            Reason::ReviewOutdated { .. } => "review-outdated",
            Reason::ReviewOpen { .. } => "review-open",
            Reason::ReviewUnreadable { .. } => "review-unreadable",
            Reason::LookMissing { .. } => "look-missing",
            Reason::LookOpen { .. } => "look-open",
            Reason::DesignUnapproved { .. } => "design-yes-missing",
            Reason::PlanMissing { .. } => "plan-missing",
            Reason::ProofMissing { .. } => "proof-missing",
            Reason::ProofFailed { .. } => "proof-failed",
            Reason::ConfigElsewhere(_) => "config-elsewhere",
            Reason::ConfigInvalid { .. } => "config-invalid",
            Reason::NotReady => "not-ready",
            Reason::IncludeElsewhere(_) => "include-elsewhere",
            Reason::PipelineFault(_) => "pipeline-fault",
            Reason::MergedResults(_) => "merged-results",
            Reason::ForbiddenVariable(_) => "forbidden-variable",
            Reason::VariablesUnread(_) => "variables-unread",
            Reason::OlderJob { .. } => "older-attempt",
            Reason::Worded(_) => "text-refused",
            Reason::Eval(fault) => fault.word.text(),
            Reason::ProjectRed { .. } => "project-check-red",
            Reason::ProjectOpen { .. } => "project-check-open",
            Reason::TooSlow { .. } => "ci-too-slow",
        }
    }

    pub(crate) fn sentence(&self) -> String {
        match self {
            Reason::NotOpen(state) => format!("the pull request is {state}, not open"),
            Reason::OtherRepository(name) => format!("the pull request belongs to {name}, not to the repository asked for"),
            Reason::Fork(None) => "the head repository is gone or hidden; only a pull request inside one repository is supported".into(),
            Reason::Fork(Some(name)) => format!("the head repository is {name}; only a pull request inside one repository is supported"),
            Reason::Prototype(branch) => format!("the head branch {branch:?} is a prototype branch, and nothing ships from it. Next step: build the change again on a task branch from the base branch, and open a new pull request from it"),
            Reason::WorkflowChanged(files) => format!(
                "a person decides: this pull request adds, changes or removes {}, and a pull request cannot change its own judge",
                files.join(", ")
            ),
            Reason::HeadMoved { was, now } => format!("the head commit moved from {was} to {now} while the program read the host"),
            Reason::BaseMoved { was, now } => format!("the base commit moved from {was} to {now} while the program read the host"),
            Reason::NoRun => "the host has no finished pull request run of the trusted workflow for this head commit".into(),
            Reason::RunNamesNoRequest(run) => format!("the newest run {run} for the head commit names no pull request, so it can be the run of a request with another base. Next step: push a new commit to the head branch, so that the host runs the workflow for this request, then run the command again"),
            Reason::RunNotFinished(status) => format!("the run is {status}, not completed"),
            Reason::NoHostJob => "the program's rules name no host job that makes this record".into(),
            Reason::JobMissing => "the newest attempt of the run has no host job of the name that makes this record".into(),
            Reason::JobAmbiguous => "the newest attempt of the run has more than one host job of the name that makes this record".into(),
            Reason::JobOtherHead => "the host's job ran for another commit".into(),
            Reason::JobNotFinished(status) => format!("the job is {status}, not completed"),
            Reason::JobSkipped => "the host says the job was skipped, and only success counts".into(),
            Reason::JobCancelled => "the host says the job was cancelled, and only success counts".into(),
            Reason::JobNeutral => "the host says the job ended neutral, and only success counts".into(),
            Reason::JobFailed(result) => format!("the host says the job ended with {result}, and only success counts"),
            Reason::JobUnknownResult(result) => format!("the host gave the result {result:?}, which the program does not know"),
            Reason::OlderAttempt { record, run } => format!("the record was written by attempt {record}, and the newest attempt is {run}"),
            Reason::OtherRun { record, run } => format!("the record names run {record}, and it was downloaded from run {run}"),
            Reason::ForgedWriter => "the record does not name this run of the trusted workflow as its writer".into(),
            Reason::NoRecord => "the artifact of the host job that makes this record holds no record of this job".into(),
            Reason::RecordExpired => "the record artifact of this job has expired".into(),
            Reason::RecordUnreadable(why) => format!("the record artifact cannot be read: {why}"),
            Reason::RecordAmbiguous => "the record artifact holds more than one record for this job".into(),
            Reason::OtherTree => "the record is for another tree than the head commit's".into(),
            Reason::OtherBase => "the record is for another base commit than the pull request's".into(),
            Reason::RecordNotSuccess => "the record's own result is not success".into(),
            Reason::ReviewMissing { next } => format!("this machine holds no review of the head commit. Next step: {next}"),
            Reason::ReviewOutdated { read, next } => format!("the last review read the commit {read}, and the head commit has another tree or base. Next step: {next}"),
            Reason::ReviewOpen { points, next } => format!("the review of the head commit has {points} open must-fix point{}. Next step: {next}", if *points == 1 { "" } else { "s" }),
            Reason::ReviewUnreadable { file, next } => format!("the stored review {file} is damaged, so no stored review counts. Next step: {next}"),
            Reason::LookMissing { next } => format!("the change alters screens, and this machine holds no look of a separate reader at each of them. Next step: {next}"),
            Reason::LookOpen { points, next } => format!("the look at the changed screens has {points} open point{}. Next step: {next}", if *points == 1 { "" } else { "s" }),
            Reason::DesignUnapproved { what, next } => format!("{what} needs a yes of the person, and this machine holds none. Next step: {next}"),
            Reason::PlanMissing { why, next } => crate::plan_owed::told(why, next),
            Reason::ProofMissing { file, next } => format!("no stored run proves the regression rows of {file} for the tree and the base of this pull request. Next step: {next}"),
            Reason::ProofFailed { file, why } => format!("the criteria file {file} does not hold at the head commit: {why}"),
            Reason::ConfigElsewhere(file) => format!("the project takes its pipeline from {file:?}, and only .gitlab-ci.yml of this repository is read"),
            Reason::ConfigInvalid { commit, why } => format!("GitLab does not accept the pipeline configuration of commit {commit}: {why:?}"),
            Reason::Worded(why) => why.clone(),
            Reason::NotReady => "the host has not yet computed the commits of the merge request, or they disagree. Next step: wait a short time, then run the command again".into(),
            Reason::PipelineFault(faults) => format!("the pipeline configuration can weaken the jobs that judge. {}", faults.join(" ")),
            Reason::IncludeElsewhere(what) => format!("the pipeline configuration takes a part that the program cannot follow: {what:?}. Only local files of this repository and templates of GitLab are read"),
            Reason::MergedResults(reference) => format!("the newest merge request pipeline runs on {reference:?}, a merged result or a merge train, and only a pipeline on the source head counts. Next step: turn merged results pipelines off for the project, then start a new pipeline"),
            Reason::ForbiddenVariable(names) => format!("the pipeline was started with the variable {}, which can change what a job does. Next step: start a new pipeline without it", names.join(", ")),
            Reason::VariablesUnread(status) => format!("the variables of the pipeline were not read (the host answered {status}), so a started variable cannot be ruled out. Next step: use a token of a Maintainer of the project"),
            Reason::OlderJob { record, run } => format!("the record was written by job {record}, and the newest job of that name is {run}"),
            Reason::Eval(fault) => fault.why.clone(),
            Reason::ProjectRed { check, ended } => format!("{check} ended with {ended} for the head commit, and a red check of the project stops a merge too. Next step: read its log, repair the cause and push, or run it again when the cause was outside the change"),
            Reason::ProjectOpen { check, status } => format!("{check} is {status} for the head commit, not completed. Next step: wait for its end, then run the command again"),
            Reason::TooSlow { job, took, limit } => format!("job {job} took {}, the project's limit (ci_seconds in hard-eng.json) is {}. Make it faster, or raise the limit in its own request.", minutes(*took), minutes(*limit)),
        }
    }
}

fn minutes(seconds: u64) -> String {
    match (seconds / 60, seconds % 60) {
        (minutes, 0) => format!("{minutes} min"),
        (minutes, rest) => format!("{minutes} min {rest} s"),
    }
}

/// The host jobs of the expected ones that ran longer than the limit, from their start to their end.
pub(crate) fn too_slow(jobs: &[Job], expected: &[String], limit: Option<u64>) -> Vec<Reason> {
    let Some(limit) = limit else {
        return Vec::new();
    };
    let is_expected = |job: &&Job| {
        let mut hosts = expected.iter().filter_map(|name| jobs::host_job(name));
        hosts.any(|host| job.name == host)
    };
    let slow = |job: &Job| {
        let at = |time: &Option<String>| time.as_deref().and_then(unix_seconds);
        let took = at(&job.completed_at)? - at(&job.started_at)?;
        let took = u64::try_from(took).ok().filter(|took| *took > limit)?;
        let job = job.name.clone();
        Some(Reason::TooSlow { job, took, limit })
    };
    jobs.iter().filter(is_expected).filter_map(slow).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub job: Option<String>,
    pub reason: Reason,
}

impl fmt::Display for Refusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.job {
            Some(job) => write!(
                out,
                "{}: job {job}: {}",
                self.reason.word(),
                self.reason.sentence()
            ),
            None => write!(out, "{}: {}", self.reason.word(), self.reason.sentence()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    NothingExpected,
    Refuse(Vec<Refusal>),
}

pub fn about_all(reason: Reason) -> Refusal {
    Refusal { job: None, reason }
}

pub fn decide(facts: &Facts<'_>) -> Decision {
    if let Some(reason) = pull_problem(facts) {
        return Decision::Refuse(vec![about_all(reason)]);
    }
    let mut refusals = host_refusals(facts);
    if refusals.is_empty() {
        refusals.extend(whole_run_problem(facts).map(about_all));
    }
    refusals.extend(facts.unsettled.iter().cloned().map(about_all));
    if !refusals.is_empty() {
        Decision::Refuse(refusals)
    } else if facts.expected.is_empty() {
        Decision::NothingExpected
    } else {
        Decision::Allow
    }
}

fn host_refusals(facts: &Facts<'_>) -> Vec<Refusal> {
    if facts.expected.is_empty() {
        return Vec::new();
    }
    let Some(run) = facts.run else {
        return vec![about_all(Reason::NoRun)];
    };
    if !run.is_named {
        return vec![about_all(Reason::RunNamesNoRequest(run.id))];
    }
    if run.status != "completed" {
        return vec![about_all(Reason::RunNotFinished(run.status.clone()))];
    }
    facts
        .expected
        .iter()
        .filter_map(|name| {
            job_problem(facts, run, name).map(|reason| Refusal {
                job: Some(name.clone()),
                reason,
            })
        })
        .collect()
}

/// Whether an end of a run, a job or an app stops a merge.
pub(crate) fn is_green(conclusion: &str) -> bool {
    matches!(conclusion, "success" | "skipped" | "neutral")
}

/// The run can hold jobs that the project added, and none of them has a record.
fn whole_run_problem(facts: &Facts<'_>) -> Option<Reason> {
    let run = facts.run.filter(|_| !facts.expected.is_empty())?;
    let ended = run.conclusion.as_deref().unwrap_or("no result");
    if is_green(ended) {
        return None;
    }
    let is_red = |job: &&Job| !job.conclusion.as_deref().is_some_and(is_green);
    let red: Vec<String> = facts
        .jobs
        .iter()
        .filter(is_red)
        .map(|job| job.name.escape_default().to_string())
        .collect();
    let check = match red.as_slice() {
        [] => "the run of the trusted workflow".to_owned(),
        names => format!("the project's own part of the run ({})", names.join(", ")),
    };
    Some(Reason::ProjectRed {
        check,
        ended: ended.to_owned(),
    })
}

pub fn pull_gate(repo: &str, first: &Pull) -> Option<Reason> {
    if first.state != "open" {
        return Some(Reason::NotOpen(first.state.clone()));
    }
    let base_repo = first.base.repo.as_ref().map(|repo| repo.full_name.as_str());
    if !base_repo.is_some_and(|name| name.eq_ignore_ascii_case(repo)) {
        return Some(Reason::OtherRepository(
            base_repo.unwrap_or("an unknown repository").to_owned(),
        ));
    }
    let head_repo = first.head.repo.as_ref().map(|repo| repo.full_name.as_str());
    if !head_repo.is_some_and(|name| name.eq_ignore_ascii_case(repo)) {
        return Some(Reason::Fork(head_repo.map(str::to_owned)));
    }
    let prototype = first.head.git_ref.as_deref().filter(|branch| {
        branch
            .split_once('/')
            .is_some_and(|(part, _)| part.eq_ignore_ascii_case("proto"))
    });
    prototype.map(|branch| Reason::Prototype(branch.to_owned()))
}

fn pull_problem(facts: &Facts<'_>) -> Option<Reason> {
    let first = facts.first;
    if let Some(reason) = pull_gate(facts.repo, facts.last) {
        return Some(reason);
    }
    if facts.last.head.sha != first.head.sha {
        return Some(Reason::HeadMoved {
            was: first.head.sha.clone(),
            now: facts.last.head.sha.clone(),
        });
    }
    if facts.last.base.sha != first.base.sha {
        return Some(Reason::BaseMoved {
            was: first.base.sha.clone(),
            now: facts.last.base.sha.clone(),
        });
    }
    let run = facts.run?;
    if run.head_sha != first.head.sha {
        return Some(Reason::HeadMoved {
            was: run.head_sha.clone(),
            now: first.head.sha.clone(),
        });
    }
    if !run
        .head_repo
        .as_deref()
        .is_some_and(|name| name.eq_ignore_ascii_case(facts.repo))
    {
        return Some(Reason::Fork(run.head_repo.clone()));
    }
    None
}

fn job_problem(facts: &Facts<'_>, run: &RunFact, name: &str) -> Option<Reason> {
    let Some(host) = jobs::host_job(name) else {
        return Some(Reason::NoHostJob);
    };
    let mut named = facts.jobs.iter().filter(|job| job.name == host);
    let job = named.next();
    let Some(job) = job else {
        return Some(Reason::JobMissing);
    };
    if named.next().is_some() {
        return Some(Reason::JobAmbiguous);
    }
    if job.head_sha != facts.first.head.sha {
        return Some(Reason::JobOtherHead);
    }
    if job
        .run_attempt
        .is_some_and(|attempt| attempt != run.attempt)
    {
        return Some(Reason::OlderAttempt {
            record: job.run_attempt.unwrap_or(0),
            run: run.attempt,
        });
    }
    if job.status != "completed" {
        return Some(Reason::JobNotFinished(job.status.clone()));
    }
    match job.conclusion.as_deref() {
        Some("success") => {}
        Some("skipped") => return Some(Reason::JobSkipped),
        Some("cancelled") => return Some(Reason::JobCancelled),
        Some("neutral") => return Some(Reason::JobNeutral),
        Some(result @ ("failure" | "timed_out" | "action_required")) => {
            return Some(Reason::JobFailed(result.to_owned()));
        }
        other => {
            return Some(Reason::JobUnknownResult(other.unwrap_or("none").to_owned()));
        }
    }
    let record = match facts.records.get(name) {
        Some(Found::Record(record)) => record,
        Some(Found::Expired) => return Some(Reason::RecordExpired),
        Some(Found::Unreadable(why)) => return Some(Reason::RecordUnreadable(why.clone())),
        Some(Found::Ambiguous) => return Some(Reason::RecordAmbiguous),
        Some(Found::NoArtifact) | None => return Some(Reason::NoRecord),
    };
    record_problem(facts, run, name, record)
}

fn record_problem(facts: &Facts<'_>, run: &RunFact, name: &str, record: &Record) -> Option<Reason> {
    if !matches!(&record.kind, Kind::CheckJob { job } if job == name) {
        return Some(Reason::NoRecord);
    }
    match &record.writer {
        Writer::GitlabJob {
            project,
            pipeline,
            job,
        } if project.eq_ignore_ascii_case(facts.repo) => {
            let ids = run.job_ids.as_ref();
            let Some(newest) = jobs::host_job(name).and_then(|host| ids?.get(host)) else {
                return Some(Reason::ForgedWriter);
            };
            if *pipeline != run.id.to_string() {
                return Some(Reason::OtherRun {
                    record: pipeline.clone(),
                    run: run.id,
                });
            }
            match decimal(job) {
                Some(written) if written == *newest => {}
                Some(written) if written < *newest => {
                    return Some(Reason::OlderJob {
                        record: job.clone(),
                        run: *newest,
                    });
                }
                _ => return Some(Reason::ForgedWriter),
            }
        }
        Writer::CiRun {
            workflow,
            run_id,
            attempt,
        } if run.job_ids.is_none() && *workflow == facts.workflow => {
            if *run_id != run.id.to_string() {
                return Some(Reason::OtherRun {
                    record: run_id.clone(),
                    run: run.id,
                });
            }
            if *attempt < run.attempt {
                return Some(Reason::OlderAttempt {
                    record: *attempt,
                    run: run.attempt,
                });
            }
            if *attempt != run.attempt {
                return Some(Reason::ForgedWriter);
            }
        }
        _ => return Some(Reason::ForgedWriter),
    }
    if record.subject.tree != facts.head_tree {
        return Some(Reason::OtherTree);
    }
    if record.subject.base != facts.first.base.sha {
        return Some(Reason::OtherBase);
    }
    if record.result != Outcome::Success {
        return Some(Reason::RecordNotSuccess);
    }
    None
}
