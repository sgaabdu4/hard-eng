use crate::decision::Found;
use crate::install::gitlab::PIPELINE;
use crate::record::{Evidence, Kind, Outcome, Writer};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Tree,
    Diff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobSpec {
    pub name: String,
    pub class: Class,
    /// The key that the owner of the job computes for `Now`. Only a record with this key covers the job.
    pub key: Option<String>,
    pub scope: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Now {
    pub repo: String,
    pub workflow: String,
    pub run_id: String,
    pub tree: String,
    pub base: String,
    pub source_holds_base: bool,
}

/// Every field is host-attested or derived from host facts only; `inputs_read` says that the run tree holds the workflow and the tool lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Witness {
    pub repo: String,
    pub workflow: String,
    pub run_id: String,
    pub job: String,
    /// The number that the host gives the job.
    pub job_id: Option<u64>,
    pub tree: String,
    pub inputs_read: bool,
    pub head_holds_base: bool,
    pub attempt: u32,
    pub newest_attempt: u32,
    pub job_conclusion: Outcome,
    pub ran_steps: bool,
    pub scope: Option<Vec<String>>,
}

/// `witness` is host-attested; `found` and `scope` are run-written and may only make a job run again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prior {
    pub witness: Witness,
    pub found: Found,
    pub scope: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    NoPrior,
    BaseNotInSource,
    OtherRepository,
    CurrentRun,
    OtherWorkflow,
    OtherJob,
    OtherTree,
    OtherBase,
    OlderAttempt,
    ZeroAttempt,
    NotSuccess,
    HeadLacksBase,
    NoWork,
    NoRecord,
    RecordExpired,
    RecordUnreadable,
    RecordAmbiguous,
    ForgedWriter,
    OtherRun,
    OtherInputs,
    InputsUnknown,
    ScopeNotHeld,
    ScopeUnknown,
    EmptyScope,
    EmptyFact,
    StoreHit,
}

impl Reason {
    pub fn word(&self) -> &'static str {
        match self {
            Reason::NoPrior => "no-prior",
            Reason::BaseNotInSource => "base-not-in-source",
            Reason::OtherRepository => "other-repository",
            Reason::CurrentRun => "current-run",
            Reason::OtherWorkflow => "other-workflow",
            Reason::OtherJob => "other-job",
            Reason::OtherTree => "other-tree",
            Reason::OtherBase => "other-base",
            Reason::OlderAttempt => "older-attempt",
            Reason::ZeroAttempt => "zero-attempt",
            Reason::NotSuccess => "not-success",
            Reason::HeadLacksBase => "head-lacks-base",
            Reason::NoWork => "no-work",
            Reason::NoRecord => "no-record",
            Reason::RecordExpired => "record-expired",
            Reason::RecordUnreadable => "record-unreadable",
            Reason::RecordAmbiguous => "record-ambiguous",
            Reason::ForgedWriter => "forged-writer",
            Reason::OtherRun => "other-run",
            Reason::OtherInputs => "other-inputs",
            Reason::InputsUnknown => "inputs-unknown",
            Reason::ScopeNotHeld => "scope-not-held",
            Reason::ScopeUnknown => "scope-unknown",
            Reason::EmptyScope => "empty-scope",
            Reason::EmptyFact => "empty-fact",
            Reason::StoreHit => "store-hit",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Run {
        job: String,
        why: Reason,
    },
    Covered {
        job: String,
        run_id: String,
        attempt: u32,
    },
}

fn check(holds: bool, reason: Reason) -> Result<(), Reason> {
    if holds { Ok(()) } else { Err(reason) }
}

pub fn trust(now: &Now, job: &JobSpec, prior: &Prior) -> Result<(), Reason> {
    let witness = &prior.witness;
    check(now.source_holds_base, Reason::BaseNotInSource)?;
    check(
        witness.repo.eq_ignore_ascii_case(&now.repo),
        Reason::OtherRepository,
    )?;
    check(witness.run_id != now.run_id, Reason::CurrentRun)?;
    check(witness.workflow == now.workflow, Reason::OtherWorkflow)?;
    check(witness.job == job.name, Reason::OtherJob)?;
    check(witness.tree == now.tree, Reason::OtherTree)?;
    check(
        witness.attempt > 0 && witness.newest_attempt > 0,
        Reason::ZeroAttempt,
    )?;
    check(
        witness.attempt == witness.newest_attempt,
        Reason::OlderAttempt,
    )?;
    check(
        witness.job_conclusion == Outcome::Success,
        Reason::NotSuccess,
    )?;
    check(witness.ran_steps, Reason::NoWork)?;
    check(witness.head_holds_base, Reason::HeadLacksBase)?;
    check(witness.inputs_read, Reason::InputsUnknown)?;
    let record = match &prior.found {
        Found::Record(record) => record,
        Found::NoArtifact => return Err(Reason::NoRecord),
        Found::Expired => return Err(Reason::RecordExpired),
        Found::Unreadable(_) => return Err(Reason::RecordUnreadable),
        Found::Ambiguous => return Err(Reason::RecordAmbiguous),
    };
    check(
        matches!(&record.kind, Kind::CheckJob { job: named } if *named == job.name),
        Reason::OtherJob,
    )?;
    let (workflow, run_id, attempt) = match &record.writer {
        Writer::CiRun {
            workflow,
            run_id,
            attempt,
        } => (workflow.as_str(), run_id, attempt),
        // A pipeline has one attempt, and a job that runs again gets another number.
        Writer::GitlabJob {
            project,
            pipeline,
            job,
        } if project.eq_ignore_ascii_case(&now.repo)
            && witness.job_id.is_some_and(|id| *job == id.to_string()) =>
        {
            (PIPELINE, pipeline, &1)
        }
        _ => return Err(Reason::ForgedWriter),
    };
    check(workflow == now.workflow, Reason::ForgedWriter)?;
    check(*run_id == witness.run_id, Reason::OtherRun)?;
    check(*attempt > 0, Reason::ZeroAttempt)?;
    check(*attempt >= witness.newest_attempt, Reason::OlderAttempt)?;
    check(*attempt == witness.newest_attempt, Reason::ForgedWriter)?;
    check(record.result == Outcome::Success, Reason::NotSuccess)?;
    check(record.subject.tree == now.tree, Reason::OtherTree)?;
    check(
        job.class != Class::Diff || record.subject.base == now.base,
        Reason::OtherBase,
    )?;
    let key = job.key.as_ref().ok_or(Reason::InputsUnknown)?;
    check(
        crate::check::proves(&job.name, &record.inputs, key),
        Reason::OtherInputs,
    )?;
    check(!job.scope.is_empty(), Reason::EmptyScope)?;
    let Some(host_scope) = &witness.scope else {
        return Err(Reason::ScopeUnknown);
    };
    check(
        job.scope.iter().all(|unit| host_scope.contains(unit)),
        Reason::ScopeNotHeld,
    )?;
    check(
        job.scope.iter().all(|unit| prior.scope.contains(unit)),
        Reason::ScopeNotHeld,
    )?;
    check(
        !matches!(record.evidence, Evidence::StoreHit { .. }),
        Reason::StoreHit,
    )
}

fn holds_empty_text(prior: &Prior) -> bool {
    let is_empty_record = matches!(&prior.found, Found::Record(record)
        if record.subject.tree.is_empty() || record.inputs.is_empty());
    is_empty_record || prior.scope.iter().any(String::is_empty)
}

pub fn plan(now: &Now, jobs: &[JobSpec], priors: &BTreeMap<String, Vec<Prior>>) -> Vec<Verdict> {
    let malformed = priors
        .values()
        .flatten()
        .any(holds_empty_text)
        .then_some(Reason::EmptyFact);
    jobs.iter()
        .map(|job| {
            let seen = priors.get(&job.name).map_or(&[][..], Vec::as_slice);
            verdict(now, job, seen, malformed)
        })
        .collect()
}

fn verdict(now: &Now, job: &JobSpec, priors: &[Prior], malformed: Option<Reason>) -> Verdict {
    let name = job.name.clone();
    match malformed {
        Some(why) => Verdict::Run { job: name, why },
        None if ambiguous(now, priors) => Verdict::Run {
            job: name,
            why: Reason::RecordAmbiguous,
        },
        None => cover(now, job, priors),
    }
}

fn cover(now: &Now, job: &JobSpec, priors: &[Prior]) -> Verdict {
    let mut first = None;
    for prior in priors {
        match trust(now, job, prior) {
            Ok(()) => {
                return Verdict::Covered {
                    job: job.name.clone(),
                    run_id: prior.witness.run_id.clone(),
                    attempt: prior.witness.attempt,
                };
            }
            Err(reason) => {
                first.get_or_insert(reason);
            }
        }
    }
    Verdict::Run {
        job: job.name.clone(),
        why: first.unwrap_or(Reason::NoPrior),
    }
}

fn ambiguous(now: &Now, priors: &[Prior]) -> bool {
    priors
        .iter()
        .any(|prior| matches!(prior.found, Found::Ambiguous) && prior.witness.run_id != now.run_id)
}
