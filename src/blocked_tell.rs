use crate::blocked::{Blocked, Cause, Kind, Left, Next, Saved};
use std::path::Path;
use std::process::ExitCode;

/// Exit 1: the run is blocked. Exit 2: nothing is known about it.
pub(crate) fn command(file: &Path) -> ExitCode {
    match read(file) {
        Ok(saved) => {
            print!("{}", tell(&saved));
            ExitCode::FAILURE
        }
        Err(problem) => {
            eprintln!("hard-eng: {problem}");
            ExitCode::from(2)
        }
    }
}

fn read(file: &Path) -> Result<Saved, String> {
    let name = crate::git::shown(file);
    let text = std::fs::read_to_string(file).map_err(|error| format!("{name}: {error}"))?;
    Blocked::from_json(&text).map_err(|problems| format!("{name}: {problems}"))
}

/// What is told of one stop.
pub(crate) struct Told<'a> {
    pub causes: &'a [Cause],
    pub done: Vec<&'a str>,
    pub free: Vec<&'a str>,
    pub waits: Vec<&'a str>,
    pub next: &'a [Next],
    /// The commands of the free jobs, when they are known.
    pub commands: Option<&'a str>,
}

pub fn tell(saved: &Saved) -> String {
    let facts = saved.facts();
    lines(&Told {
        causes: &facts.causes,
        done: facts.done.iter().map(|done| done.job.as_str()).collect(),
        free: left(&facts.left, false).collect(),
        waits: left(&facts.left, true).collect(),
        next: &saved.own_next(),
        commands: None,
    })
}

pub(crate) fn lines(told: &Told<'_>) -> String {
    let causes = told.causes.iter().map(cause_words);
    let mut lines: Vec<String> = causes.map(|cause| format!("blocked: {cause}")).collect();
    lines.extend(listed("done", told.done.iter().copied()));
    lines.extend(listed("can run now", told.free.iter().copied()));
    lines.extend(listed("waits", told.waits.iter().copied()));
    lines.extend(told.next.iter().map(|next| {
        let commands = told.commands.filter(|_| *next == Next::DoLeftWork);
        let commands = commands.map_or_else(String::new, |found| format!(": {found}"));
        format!("next: {}{commands}", step(*next))
    }));
    lines.into_iter().map(|line| line + "\n").collect()
}

fn left(left: &[Left], needs_blocked: bool) -> impl Iterator<Item = &str> {
    left.iter()
        .filter(move |left| left.needs_blocked == needs_blocked)
        .map(|left| left.job.as_str())
}

pub(crate) fn listed<'a>(name: &str, jobs: impl Iterator<Item = &'a str>) -> Option<String> {
    let jobs: Vec<&str> = jobs.collect();
    (!jobs.is_empty()).then(|| format!("{name}: {}", jobs.join(", ")))
}

pub(crate) fn cause_words(cause: &Cause) -> String {
    match cause {
        Cause::RunnerStopped { job } => format!("{job}: its runner stopped"),
        Cause::Model {
            job,
            provider,
            kind,
        } => format!("{job}: provider {provider} {}", why(*kind)),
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
