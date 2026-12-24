use crate::blocked::{Blocked, Cause, Kind, Left, Next, Saved};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: hard-eng blocked <record file>";

/// Exit 1: the run is blocked. Exit 2: nothing is known about it.
pub(crate) fn command(words: &[&str]) -> ExitCode {
    let [file] = words else {
        return refused(USAGE);
    };
    if file.starts_with('-') {
        return refused(USAGE);
    }
    match read(Path::new(file)) {
        Ok(saved) => {
            print!("{}", tell(&saved));
            ExitCode::FAILURE
        }
        Err(problem) => refused(&format!("hard-eng: {problem}")),
    }
}

fn refused(text: &str) -> ExitCode {
    eprintln!("{text}");
    ExitCode::from(2)
}

fn read(file: &Path) -> Result<Saved, String> {
    let name = crate::git::shown(file);
    let text = std::fs::read_to_string(file).map_err(|error| format!("{name}: {error}"))?;
    Blocked::from_json(&text).map_err(|problems| format!("{name}: {problems}"))
}

pub fn tell(saved: &Saved) -> String {
    let facts = saved.facts();
    let mut lines: Vec<String> = facts.causes.iter().map(cause).collect();
    let done = facts.done.iter().map(|done| done.job.as_str());
    lines.extend(listed("done", done));
    lines.extend(listed("can run now", left(&facts.left, false)));
    lines.extend(listed("waits", left(&facts.left, true)));
    let next = saved.own_next();
    lines.extend(next.iter().map(|next| format!("next: {}", step(*next))));
    lines.into_iter().map(|line| line + "\n").collect()
}

fn left(left: &[Left], needs_blocked: bool) -> impl Iterator<Item = &str> {
    left.iter()
        .filter(move |left| left.needs_blocked == needs_blocked)
        .map(|left| left.job.as_str())
}

fn listed<'a>(name: &str, jobs: impl Iterator<Item = &'a str>) -> Option<String> {
    let jobs: Vec<&str> = jobs.collect();
    (!jobs.is_empty()).then(|| format!("{name}: {}", jobs.join(", ")))
}

fn cause(cause: &Cause) -> String {
    match cause {
        Cause::RunnerStopped { job } => format!("blocked: {job}: its runner stopped"),
        Cause::Model {
            job,
            provider,
            kind,
        } => format!("blocked: {job}: provider {provider} {}", why(*kind)),
    }
}

fn why(kind: Kind) -> &'static str {
    match kind {
        Kind::Quota => "has no quota left",
        Kind::SignIn => "is not signed in",
        Kind::Connection => "cannot be reached",
        Kind::TimeOut => "took longer than its time limit",
        Kind::Silence => "gave no answer",
    }
}

fn step(next: Next) -> &'static str {
    match next {
        Next::StartRunner { .. } => "a person starts the runner",
        Next::SignIn { .. } => "a person signs in to the provider",
        Next::ApproveProvider { .. } => "a person approves another provider",
        Next::DoLeftWork => "run the jobs that can run now",
        Next::WaitOrChoose { .. } => "the agent app waits, or chooses another approved provider",
    }
}
