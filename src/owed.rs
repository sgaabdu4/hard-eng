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
    NoHost,
    NoKey,
    RunStopped,
    OtherInputs,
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
            Self::NoHost => "no-host",
            Self::NoKey => "no-key",
            Self::RunStopped => "run-stopped",
            Self::OtherInputs => "other-inputs",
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

pub fn command(
    job: &str,
    base: &str,
    root: Option<&Path>,
    records_dir: Option<&Path>,
) -> Option<String> {
    let host = jobs::host_job(job)?;
    let base = crate::git::shell_word(Path::new(base));
    let mut text = format!("hard-eng {host} --base {base}");
    for (flag, path) in [("--root", root), ("--records", records_dir)] {
        if let Some(path) = path {
            text.push_str(&format!(" {flag} {}", crate::git::shell_word(path)));
        }
    }
    Some(text)
}

fn judge(
    job: &str,
    record: Option<&Result<Record, String>>,
    key: Option<&str>,
    tree: &str,
    base: &str,
) -> Result<State, Why> {
    let key = key.ok_or(Why::NoKey)?;
    let why = match record {
        None => Why::NoRecord,
        Some(Err(error)) => Why::Unreadable(error.clone()),
        Some(Ok(r)) if !matches!(&r.kind, Kind::CheckJob { job: name } if name == job) => {
            Why::NoRecord
        }
        Some(Ok(r)) if r.subject.tree != tree => Why::OtherTree,
        Some(Ok(r)) if r.subject.base != base => Why::OtherBase,
        Some(Ok(r)) if r.inputs != key => Why::OtherInputs,
        Some(Ok(r)) => match r.result {
            Outcome::Success => return Ok(State::Passed),
            Outcome::Failure => return Ok(State::Failed),
            Outcome::Skipped | Outcome::Cancelled | Outcome::Neutral => Why::NotRun,
        },
    };
    Err(why)
}

pub fn ledger(
    expected: &[jobs::Expected],
    records: &BTreeMap<String, Result<Record, String>>,
    keys: &BTreeMap<String, Option<String>>,
    tree: &str,
    base: &str,
    root: Option<&Path>,
    records_dir: Option<&Path>,
) -> Vec<Line> {
    let verdict = |job: &str| {
        let key = keys.get(job).and_then(Option::as_deref);
        judge(job, records.get(job), key, tree, base)
    };
    let state = |job: &str| {
        let Some(command) = command(job, base, root, records_dir) else {
            return State::Owed {
                why: Why::NoHost,
                command: "no command exists yet".into(),
            };
        };
        if let Some(need) = jobs::needs(job)
            && expected.iter().any(|item| item.job == need)
            && verdict(need) != Ok(State::Passed)
        {
            return State::Owed {
                why: Why::NeedsJob(need.into()),
                command,
            };
        }
        verdict(job).unwrap_or_else(|why| State::Owed { why, command })
    };
    expected
        .iter()
        .map(|item| Line {
            job: item.job.clone(),
            state: state(&item.job),
        })
        .collect()
}

pub fn end_line(lines: &[Line]) -> String {
    let mut passed = 0;
    let mut failed = Vec::new();
    let mut owed = Vec::new();
    for line in lines {
        match &line.state {
            State::Passed => passed += 1,
            State::Failed => failed.push(line.job.as_str()),
            State::Owed { why, command } => {
                let reason = match why {
                    Why::NeedsJob(name) => format!("{} {name}", why.word()),
                    _ => why.word().to_owned(),
                };
                let run = if *why == Why::NoHost { "" } else { "run " };
                owed.push(format!("{} ({reason}) {run}{command}", line.job));
            }
        }
    }
    counts(passed, &failed, &owed)
}

fn counts(passed: usize, failed: &[&str], owed: &[String]) -> String {
    let mut text = format!("{passed} passed here, {} failed", failed.len());
    if !failed.is_empty() {
        text.push_str(": ");
        text.push_str(&failed.join(", "));
    }
    text.push_str(&format!(", {} owed", owed.len()));
    if !owed.is_empty() {
        text.push_str(": ");
        text.push_str(&owed.join(", "));
    }
    text
}

pub(crate) fn refused(
    expected: &[jobs::Expected],
    failures: &std::collections::BTreeSet<&str>,
    cause: &str,
) -> String {
    let mut failed = Vec::new();
    let mut owed = Vec::new();
    for item in expected {
        if failures.contains(item.job.as_str()) {
            failed.push(item.job.as_str());
        } else {
            owed.push(format!("{} (digest-refused)", item.job));
        }
    }
    let line = counts(0, &failed, &owed);
    let repair = match cause {
        "the store or records folder is inside the project" => {
            "Move the store and records folders outside the project."
        }
        "nothing is installed" => "Install the project packages.",
        "project is outside the repository" => "Run from a project inside the repository.",
        "index read failed" | "directory walk failed" | "a file could not be checked" => {
            "Retry with the project files available and unchanged."
        }
        _ if cause.ends_with(" lies above the project root and Bun reads it") => {
            "Move the project out from under that Bun input."
        }
        _ if cause.ends_with(" is a submodule or nested repository") => {
            "Move the nested repository outside the project."
        }
        _ if cause.ends_with(" points at nothing")
            || cause.ends_with(" points outside the project")
            || cause == "link leaves repository" =>
        {
            "Fix the link so it resolves to a project file or folder outside .git."
        }
        _ if cause.contains("UTF-8") => "Use UTF-8 names for project files and links.",
        _ if cause.ends_with(" is not a regular file") => "Move special files outside the project.",
        _ if cause.ends_with(" changed while reading") => {
            "Finish editing the file before retrying."
        }
        _ => "Fix the input error and make the project files readable before retrying.",
    };
    let cause = cause.replace(['\r', '\n'], " ");
    format!("{line}. Digest refused ({cause}). {repair}")
}
