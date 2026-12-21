use crate::jobs;
use crate::record::{Kind, Outcome, Record};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub enum State {
    Passed,
    Failed,
    Owed { why: Why, command: String },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Why {
    NoRecord,
    OtherTree,
    OtherBase,
    NotRun,
    NeedsJob(String),
    Unreadable(String),
}

impl Why {
    pub fn word(&self) -> &'static str {
        match self {
            Self::NoRecord => "no-record",
            Self::OtherTree => "other-tree",
            Self::OtherBase => "other-base",
            Self::NotRun => "not-run",
            Self::NeedsJob(_) => "needs-job",
            Self::Unreadable(_) => "unreadable",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Line {
    pub job: String,
    pub state: State,
}

pub fn command(job: &str, base: &str) -> Option<String> {
    let host = jobs::host_job(job)?;
    let base = crate::git::shell_word(Path::new(base));
    Some(format!("hard-eng {host} --base {base}"))
}

fn owed(job: &str, base: &str, why: Why) -> State {
    match command(job, base) {
        Some(command) => State::Owed { why, command },
        None => State::Failed,
    }
}

fn judge(job: &str, record: Option<&Result<Record, String>>, tree: &str, base: &str) -> State {
    let why = match record {
        None => Why::NoRecord,
        Some(Err(error)) => Why::Unreadable(error.clone()),
        Some(Ok(r)) if !matches!(&r.kind, Kind::CheckJob { job: name } if name == job) => {
            Why::NoRecord
        }
        Some(Ok(r)) if r.subject.tree != tree => Why::OtherTree,
        Some(Ok(r)) if r.subject.base != base => Why::OtherBase,
        Some(Ok(r)) => match r.result {
            Outcome::Success => return State::Passed,
            Outcome::Failure => return State::Failed,
            Outcome::Skipped | Outcome::Cancelled | Outcome::Neutral => Why::NotRun,
        },
    };
    owed(job, base, why)
}

pub fn ledger(
    expected: &[jobs::Expected],
    records: &BTreeMap<String, Result<Record, String>>,
    tree: &str,
    base: &str,
) -> Vec<Line> {
    let mut lines: Vec<Line> = expected
        .iter()
        .map(|item| Line {
            job: item.job.clone(),
            state: judge(&item.job, records.get(&item.job), tree, base),
        })
        .collect();
    if lines
        .iter()
        .any(|line| line.job == jobs::TEST && line.state != State::Passed)
    {
        for line in &mut lines {
            if line.job == jobs::COVERED {
                line.state = owed(&line.job, base, Why::NeedsJob(jobs::TEST.into()));
            }
        }
    }
    lines
}

pub fn end_line(lines: &[Line]) -> String {
    let mut passed = 0;
    let mut failed = 0;
    let mut owed = Vec::new();
    for line in lines {
        match &line.state {
            State::Passed => passed += 1,
            State::Failed => failed += 1,
            State::Owed { why, command } => {
                let reason = match why {
                    Why::NeedsJob(name) => format!("{} {name}", why.word()),
                    _ => why.word().to_owned(),
                };
                owed.push(format!("{} ({reason}) run {command}", line.job));
            }
        }
    }
    let mut text = format!("{passed} passed here, {failed} failed, {} owed", owed.len());
    if !owed.is_empty() {
        text.push_str(": ");
        text.push_str(&owed.join(", "));
    }
    text
}
