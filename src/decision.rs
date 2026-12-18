use crate::record::{Kind, Outcome, Record, Writer};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    NoRecord,
    OtherSubject,
    NotCi,
    NotSuccess {
        workflow: String,
        run_id: String,
        attempt: u32,
        result: Outcome,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub workflow: String,
    pub job: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub workflow: String,
    pub job: String,
    pub reason: Reason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Refuse(Vec<Refusal>),
    NoExpectedJobs,
}

impl fmt::Display for Refusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let job = format!("{} (workflow {})", self.job, self.workflow);
        match &self.reason {
            Reason::NoRecord => write!(out, "job {job}: no record exists"),
            Reason::OtherSubject => {
                write!(out, "job {job}: every record is for another tree or base")
            }
            Reason::NotCi => write!(out, "job {job}: no record was written by a CI run"),
            Reason::NotSuccess {
                workflow,
                run_id,
                attempt,
                result,
            } => write!(
                out,
                "job {job}: attempt {attempt} of run {run_id} in {workflow} is {result:?}, not success"
            ),
        }
    }
}

pub fn decide(expected: &[Expected], tree: &str, base: &str, records: &[Record]) -> Decision {
    if expected.is_empty() {
        return Decision::NoExpectedJobs;
    }
    let refusals: Vec<Refusal> = expected
        .iter()
        .filter_map(|wanted| {
            check(wanted, tree, base, records).map(|reason| Refusal {
                workflow: wanted.workflow.clone(),
                job: wanted.job.clone(),
                reason,
            })
        })
        .collect();
    if refusals.is_empty() {
        Decision::Allow
    } else {
        Decision::Refuse(refusals)
    }
}

fn check(wanted: &Expected, tree: &str, base: &str, records: &[Record]) -> Option<Reason> {
    let of_job: Vec<&Record> = records
        .iter()
        .filter(|record| {
            matches!(&record.kind, Kind::CheckJob { job } if *job == wanted.job)
                && !matches!(&record.writer, Writer::CiRun { workflow, .. } if *workflow != wanted.workflow)
        })
        .collect();
    if of_job.is_empty() {
        return Some(Reason::NoRecord);
    }
    let right_subject =
        |record: &Record| record.subject.tree == tree && record.subject.base == base;
    if !of_job.iter().any(|record| right_subject(record)) {
        return Some(Reason::OtherSubject);
    }

    let mut runs: BTreeMap<(&str, &str), Run> = BTreeMap::new();
    for record in of_job {
        if let Writer::CiRun {
            workflow,
            run_id,
            attempt,
        } = &record.writer
        {
            let run = runs.entry((workflow, run_id)).or_insert_with(|| Run {
                newest: *attempt,
                at_newest: Vec::new(),
                touches_subject: false,
            });
            run.touches_subject |= right_subject(record);
            if *attempt > run.newest {
                run.newest = *attempt;
                run.at_newest.clear();
            }
            if *attempt == run.newest {
                run.at_newest.push(record);
            }
        }
    }
    runs.retain(|_, run| run.touches_subject);
    if runs.is_empty() {
        return Some(Reason::NotCi);
    }
    for ((workflow, run_id), run) in &runs {
        if let Some(record) = run
            .at_newest
            .iter()
            .find(|record| record.result != Outcome::Success)
        {
            return Some(Reason::NotSuccess {
                workflow: (*workflow).to_owned(),
                run_id: (*run_id).to_owned(),
                attempt: run.newest,
                result: record.result,
            });
        }
        if run.at_newest.iter().any(|record| !right_subject(record)) {
            return Some(Reason::OtherSubject);
        }
    }
    None
}

struct Run<'a> {
    newest: u32,
    at_newest: Vec<&'a Record>,
    touches_subject: bool,
}
