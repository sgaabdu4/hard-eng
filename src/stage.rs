use crate::decision::Found;
use crate::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use crate::tools::sha256_hex;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    TaskRequest,
    BasePush,
    ReleaseRequest,
    ReleasePush,
}

impl Stage {
    pub fn earlier(self) -> &'static [Stage] {
        match self {
            Stage::TaskRequest => &[],
            Stage::BasePush => &[Stage::TaskRequest],
            Stage::ReleaseRequest => &[Stage::TaskRequest, Stage::BasePush],
            Stage::ReleasePush => &[Stage::TaskRequest, Stage::BasePush, Stage::ReleaseRequest],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Tree,
    Diff,
    Staging,
    Production,
}

impl Class {
    fn word(self) -> &'static str {
        match self {
            Class::Tree => "tree",
            Class::Diff => "diff",
            Class::Staging => "staging",
            Class::Production => "production",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobSpec {
    pub name: String,
    pub class: Class,
    pub definition: String,
    pub tools: String,
    /// The key that the owner of the job computes for `Now`. Only a record with this key covers the job.
    pub key: Option<String>,
    pub scope: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Now {
    pub repo: String,
    pub stage: Stage,
    pub workflow: String,
    pub run_id: String,
    pub tree: String,
    pub base: String,
    pub source_holds_base: bool,
}

/// Every field is host-attested or derived from host facts only; `inputs` is `identity` of the host-attested tree, base and that tree's files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Witness {
    pub repo: String,
    pub stage: Stage,
    pub workflow: String,
    pub run_id: String,
    pub job: String,
    pub tree: String,
    pub inputs: Option<String>,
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
    SameStage,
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
    JobKeyMismatch,
    StoreHit,
    LiveJob,
    StagingOnRelease,
    ProductionOffRelease,
}

impl Reason {
    pub fn word(&self) -> &'static str {
        match self {
            Reason::NoPrior => "no-prior",
            Reason::BaseNotInSource => "base-not-in-source",
            Reason::OtherRepository => "other-repository",
            Reason::SameStage => "same-stage",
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
            Reason::JobKeyMismatch => "job-key-mismatch",
            Reason::StoreHit => "store-hit",
            Reason::LiveJob => "live-job",
            Reason::StagingOnRelease => "staging-on-release",
            Reason::ProductionOffRelease => "production-off-release",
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
    Refused {
        job: String,
        reason: Reason,
    },
}

pub fn identity(job: &JobSpec, tree: &str, base: &str) -> String {
    let mut parts = vec![
        job.name.as_str(),
        job.class.word(),
        job.definition.as_str(),
        job.tools.as_str(),
        tree,
    ];
    if job.class == Class::Diff {
        parts.push(base);
    }
    let mut text = String::new();
    for part in parts {
        text.push_str(&part.len().to_string());
        text.push(':');
        text.push_str(part);
    }
    sha256_hex(text.as_bytes())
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
    check(
        now.stage.earlier().contains(&witness.stage),
        Reason::SameStage,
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
    check(
        matches!(witness.stage, Stage::BasePush | Stage::ReleasePush) || witness.head_holds_base,
        Reason::HeadLacksBase,
    )?;
    let wanted = identity(job, &now.tree, &now.base);
    let Some(host_inputs) = &witness.inputs else {
        return Err(Reason::InputsUnknown);
    };
    check(*host_inputs == wanted, Reason::OtherInputs)?;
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
    let Writer::CiRun {
        workflow,
        run_id,
        attempt,
    } = &record.writer
    else {
        return Err(Reason::ForgedWriter);
    };
    check(*workflow == now.workflow, Reason::ForgedWriter)?;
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

impl Now {
    fn required(&self) -> Vec<&str> {
        let Now {
            repo,
            stage: _,
            workflow,
            run_id,
            tree,
            base: _,
            source_holds_base: _,
        } = self;
        vec![repo, workflow, run_id, tree]
    }
}

impl JobSpec {
    fn required<'a>(&'a self, base: &'a str) -> Vec<&'a str> {
        let JobSpec {
            name,
            class,
            definition,
            tools,
            key,
            scope,
        } = self;
        let mut facts = vec![name.as_str(), definition, tools];
        facts.extend(key.as_deref());
        facts.extend(scope.iter().map(String::as_str));
        if *class == Class::Diff {
            facts.push(base);
        }
        facts
    }
}

impl Witness {
    fn required(&self) -> Vec<&str> {
        let Witness {
            repo,
            stage: _,
            workflow,
            run_id,
            job,
            tree,
            inputs,
            head_holds_base: _,
            attempt: _,
            newest_attempt: _,
            job_conclusion: _,
            ran_steps: _,
            scope,
        } = self;
        let mut facts = vec![repo.as_str(), workflow, run_id, job, tree];
        facts.extend(inputs.as_deref());
        facts.extend(scope.iter().flatten().map(String::as_str));
        facts
    }
}

impl Prior {
    fn required(&self) -> Vec<&str> {
        let Prior {
            witness,
            found,
            scope,
        } = self;
        let mut facts = witness.required();
        facts.extend(scope.iter().map(String::as_str));
        match found {
            Found::Record(record) => facts.extend(record_required(record)),
            Found::NoArtifact | Found::Expired | Found::Unreadable(_) | Found::Ambiguous => {}
        }
        facts
    }
}

fn record_required(record: &Record) -> Vec<&str> {
    let Record {
        kind,
        writer,
        subject,
        inputs,
        result: _,
        evidence: _,
    } = record;
    let Subject {
        tree,
        base: _,
        paths: _,
    } = subject;
    let mut facts = vec![tree.as_str(), inputs];
    match kind {
        Kind::CheckJob { job } => facts.push(job),
        Kind::Review { target } => facts.push(target),
        Kind::Approval { act } => facts.push(act),
    }
    match writer {
        Writer::CiRun {
            workflow,
            run_id,
            attempt: _,
        } => facts.extend([workflow.as_str(), run_id]),
        Writer::GitlabJob {
            project,
            pipeline,
            job,
        } => facts.extend([project.as_str(), pipeline, job]),
        Writer::DeveloperMachine {} => {}
        Writer::Person { login } => facts.push(login),
    }
    facts
}

fn well_formed(
    now: &Now,
    jobs: &[JobSpec],
    priors: &BTreeMap<String, Vec<Prior>>,
) -> Result<(), Reason> {
    let mut facts = now
        .required()
        .into_iter()
        .chain(jobs.iter().flat_map(|job| job.required(&now.base)))
        .chain(priors.values().flatten().flat_map(Prior::required));
    check(!facts.any(str::is_empty), Reason::EmptyFact)?;
    check(
        priors
            .iter()
            .all(|(key, list)| list.iter().all(|prior| prior.witness.job == *key)),
        Reason::JobKeyMismatch,
    )
}

pub fn plan(now: &Now, jobs: &[JobSpec], priors: &BTreeMap<String, Vec<Prior>>) -> Vec<Verdict> {
    let malformed = well_formed(now, jobs, priors).err();
    let newest = newest_attempts(priors.values().flatten());
    jobs.iter()
        .map(|job| {
            let seen: Vec<Prior> = priors
                .get(&job.name)
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .map(|prior| consistent(prior, &newest))
                .collect();
            verdict(now, job, &seen, malformed)
        })
        .collect()
}

fn newest_attempts<'a>(priors: impl Iterator<Item = &'a Prior>) -> BTreeMap<&'a str, Option<u32>> {
    let mut newest = BTreeMap::new();
    for prior in priors {
        let witness = &prior.witness;
        let top = newest.entry(witness.run_id.as_str()).or_insert(Some(0));
        *top = if witness.attempt == 0 || witness.newest_attempt == 0 {
            None
        } else {
            top.map(|top| top.max(witness.attempt).max(witness.newest_attempt))
        };
    }
    newest
}

fn consistent(prior: &Prior, newest: &BTreeMap<&str, Option<u32>>) -> Prior {
    let mut seen = prior.clone();
    if let Some(top) = newest.get(prior.witness.run_id.as_str()) {
        seen.witness.newest_attempt = top.unwrap_or(0);
    }
    seen
}

fn verdict(now: &Now, job: &JobSpec, priors: &[Prior], malformed: Option<Reason>) -> Verdict {
    let name = job.name.clone();
    match (job.class, now.stage) {
        (Class::Staging, Stage::ReleaseRequest | Stage::ReleasePush) => Verdict::Refused {
            job: name,
            reason: Reason::StagingOnRelease,
        },
        (Class::Production, Stage::TaskRequest | Stage::BasePush | Stage::ReleaseRequest) => {
            Verdict::Refused {
                job: name,
                reason: Reason::ProductionOffRelease,
            }
        }
        (Class::Staging | Class::Production, _) => Verdict::Run {
            job: name,
            why: Reason::LiveJob,
        },
        (Class::Tree | Class::Diff, _) => match malformed {
            Some(why) => Verdict::Run { job: name, why },
            None if ambiguous(now, priors) => Verdict::Run {
                job: name,
                why: Reason::RecordAmbiguous,
            },
            None => cover(now, job, priors),
        },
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
    let held: Vec<&Prior> = priors
        .iter()
        .filter(|prior| earlier_record(now, prior))
        .collect();
    held.iter().enumerate().any(|(index, prior)| {
        matches!(prior.found, Found::Ambiguous)
            || held.iter().skip(index + 1).any(|other| {
                other.witness.run_id == prior.witness.run_id
                    && other.witness.attempt == prior.witness.attempt
            })
    })
}

fn earlier_record(now: &Now, prior: &Prior) -> bool {
    now.stage.earlier().contains(&prior.witness.stage)
        && prior.witness.run_id != now.run_id
        && matches!(prior.found, Found::Record(_) | Found::Ambiguous)
}
