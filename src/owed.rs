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
    cause: &crate::key::Unnamed,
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
    use crate::key::Repair;
    let repair = match cause.1 {
        Repair::Records => "Move the store and records folders outside the project.",
        Repair::Install => "Install the project packages.",
        Repair::Repository => "Run from a project inside the repository.",
        Repair::Retry => "Retry with the project files available and unchanged.",
        Repair::Ancestor => "Move the project out from under that Bun input.",
        Repair::Nested => "Move the nested repository outside the project.",
        Repair::Link => "Fix the link so it resolves to a project file or folder outside .git.",
        Repair::Name => "Use UTF-8 names for project files and links.",
        Repair::Special => "Move special files outside the project.",
        Repair::Changed => "Finish editing the file before retrying.",
        Repair::Read => "Fix the input error and make the project files readable before retrying.",
        Repair::ProjectFile => "Use a regular project file with no links in its path.",
        Repair::Unsupported => {
            "The key does not read this setting yet. The jobs stay owed until it does."
        }
        Repair::Json => "Fix the JSON in the settings file.",
        Repair::Extends => "Set extends to a path or a list of paths.",
        Repair::Chain => "Reduce the settings chain to at most 64 files.",
        Repair::Graph => "Fix the workspace package names and dependencies.",
        Repair::Text => "Save the settings file as UTF-8 text.",
        Repair::Bunfig => "Fix the TOML in the Bun settings file.",
        Repair::Preload => "Use a plain ./ path to a project file for the preload.",
        Repair::Source => "Keep the source file in a package named by the test key.",
        Repair::Tool => "Make the pinned Bun executable readable.",
    };
    let cause = cause.0.replace(['\r', '\n'], " ");
    format!("{line}. Digest refused ({cause}). {repair}")
}

#[test]
fn a_refusal_keeps_failures_and_prints_one_line_for_each_repair() {
    let expected = [jobs::FORMAT, jobs::TEST].map(|job| jobs::Expected {
        workflow: jobs::WORKFLOW.into(),
        job: job.into(),
    });
    let failed = std::collections::BTreeSet::from([jobs::FORMAT]);
    use crate::key::Repair;
    for (kind, repair) in [
        (
            Repair::Read,
            "Fix the input error and make the project files readable before retrying.",
        ),
        (Repair::Install, "Install the project packages."),
        (
            Repair::Repository,
            "Run from a project inside the repository.",
        ),
        (
            Repair::Retry,
            "Retry with the project files available and unchanged.",
        ),
        (Repair::Changed, "Finish editing the file before retrying."),
        (Repair::Text, "Save the settings file as UTF-8 text."),
        (Repair::Bunfig, "Fix the TOML in the Bun settings file."),
        (Repair::Tool, "Make the pinned Bun executable readable."),
        (
            Repair::Source,
            "Keep the source file in a package named by the test key.",
        ),
    ] {
        let cause = kind.refuse("a\nb\rc");
        assert_eq!(
            refused(&expected, &failed, &cause),
            format!(
                "0 passed here, 1 failed: js-format, 1 owed: js-test (digest-refused). Digest refused (a b c). {repair}"
            )
        );
    }
}
