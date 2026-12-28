//! The scripts that a job starts, with the files that they load.

use super::github;
use super::way::Read;
use crate::own_scripts;
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value as Yaml;

const ENDINGS: [&str; 9] = [
    ".mjs", ".cjs", ".js", ".mts", ".ts", ".py", ".sh", ".rb", ".dart",
];
const MOST: usize = 400;

/// What a step runs, with the folder that it starts in and the one of the action that holds it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Command {
    at: String,
    home: String,
    run: String,
}

/// Each command of a job, also those in the project's own actions.
pub(super) fn of_job(job: &Yaml, read: &Read<'_>) -> Vec<Command> {
    let usual = job.get("defaults").and_then(|it| folder(it.get("run")?));
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    of_steps(
        job,
        &usual.unwrap_or_default(),
        "",
        read,
        &mut (&mut found, &mut seen),
    );
    found
}

fn folder(holder: &Yaml) -> Option<String> {
    Some(holder.get("working-directory")?.as_str()?.to_owned())
}

fn of_steps(
    holder: &Yaml,
    usual: &str,
    home: &str,
    read: &Read<'_>,
    all: &mut (&mut Vec<Command>, &mut BTreeSet<String>),
) {
    let steps = holder.get("steps").and_then(Yaml::as_sequence);
    for step in steps.into_iter().flatten() {
        if let Some(run) = step.get("run").and_then(Yaml::as_str) {
            all.0.push(Command {
                at: folder(step).unwrap_or_else(|| usual.to_owned()),
                home: home.to_owned(),
                run: run.to_owned(),
            });
        }
        let uses = step.get("uses").and_then(Yaml::as_str).unwrap_or_default();
        let own = ["./", "$/"]
            .iter()
            .find_map(|start| uses.strip_prefix(start));
        let Some(own) = own.and_then(|path| joined("", path)) else {
            continue;
        };
        if !all.1.insert(own.clone()) {
            continue;
        }
        let text = ["action.yml", "action.yaml"]
            .iter()
            .find_map(|name| read(&joined(&own, name)?));
        if let Some(action) = text.and_then(|text| super::yaml(&text).ok())
            && let Some(runs) = action.get("runs")
        {
            of_steps(runs, "", &own, read, all);
        }
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || "'\"`;|&()=,<>{}".contains(c))
        .filter(|word| !word.is_empty())
}

/// `a/b/../c` without its dots. `None` is a place outside of the project.
fn joined(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in folder.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

fn is_script(word: &str) -> bool {
    ENDINGS.iter().any(|end| word.ends_with(end)) && !word.contains('$')
}

/// The files that a script of another language loads, by their place beside it.
fn loaded(home: &str, text: &str, read: &Read<'_>) -> Vec<String> {
    let mut found = Vec::new();
    for word in words(text).filter(|word| word.starts_with("./") || word.starts_with("../")) {
        let Some(path) = joined(home, word) else {
            continue;
        };
        if is_script(word) {
            found.push(path);
        } else if !word.contains('$') {
            let ends = ENDINGS.iter().map(|end| format!("{path}{end}"));
            let inside = ENDINGS.iter().map(|end| format!("{path}/index{end}"));
            found.extend(ends.chain(inside).filter(|path| read(path).is_some()));
        }
    }
    found
}

/// The text of a command and of each script of the project that it reaches, one by one.
pub(super) fn reached(command: &Command, read: &Read<'_>) -> Vec<String> {
    let mut named: BTreeMap<(String, String), String> = BTreeMap::new();
    for at in BTreeSet::from(["", &command.at]) {
        let text = joined(at, "package.json").and_then(|path| read(&path));
        let text = text.and_then(|text| serde_json::from_str(&text).ok());
        let text: serde_json::Value = text.unwrap_or_default();
        for (name, script) in text["scripts"].as_object().into_iter().flatten() {
            if let Some(script) = script.as_str() {
                named.insert((at.to_owned(), name.clone()), script.to_owned());
            }
        }
    }
    let mut all = Vec::new();
    let mut seen = BTreeSet::new();
    // The text, the folder of its file, and if a shell reads it.
    let mut waiting = vec![(command.run.clone(), command.home.clone(), true)];
    while let Some((text, home, is_shell)) = waiting.pop() {
        let mut files = Vec::new();
        if is_shell {
            let programs = own_scripts::programs(&text);
            let started = |name: &str| {
                let starts = |words: &Vec<String>| own_scripts::names(words, name, true);
                programs.iter().any(starts)
            };
            let (now, later) = named.into_iter().partition(|((_, name), _)| started(name));
            named = later;
            let now: BTreeMap<_, _> = now;
            waiting.extend(now.into_iter().map(|((at, _), script)| (script, at, true)));
            for word in words(&text).filter(|word| is_script(word)) {
                let places = ["", &command.at, &home];
                files.extend(places.iter().filter_map(|at| joined(at, word)));
            }
        } else {
            files = loaded(&home, &text, read);
        }
        for path in files {
            if seen.len() < MOST
                && seen.insert(path.clone())
                && let Some(text) = read(&path)
            {
                let home = path.rsplit_once('/').map_or("", |(folder, _)| folder);
                waiting.push((text, home.to_owned(), path.ends_with(".sh")));
            }
        }
        all.push(text);
    }
    all
}

/// If a script asks the host for the runs of one commit that somebody else has to start.
/// One that reads the last run of any commit waits for nobody, and one that starts the runs itself ends with the limit of its own job.
pub(super) fn needs_runs(text: &str) -> bool {
    let has = |forms: &[&str]| forms.iter().any(|form| text.contains(form));
    let is_asked = text.contains("actions/workflows/") && text.contains("/runs")
        || has(&[
            "gh run list",
            "listWorkflowRuns",
            "'run', 'list'",
            "\"run\", \"list\"",
        ]);
    let starts = has(&[
        "gh workflow run",
        "/dispatches",
        "createWorkflowDispatch",
        "'workflow', 'run'",
        "\"workflow\", \"run\"",
    ]);
    is_asked && !starts && names_commit(text)
}

/// If the runs are those of one commit: `head_sha=`, `head_sha: sha`, `headSha == sha` or `--commit sha`.
fn names_commit(text: &str) -> bool {
    let is_followed = |name: &str, by: &str| {
        text.match_indices(name).any(|(at, _)| {
            let rest = text.get(at + name.len()..).unwrap_or_default();
            rest.trim_start().starts_with(|c| by.contains(c))
        })
    };
    is_followed("head_sha", "=:,}") || is_followed("headSha", "=") || text.contains("--commit")
}

/// How many runs of a workflow must be green: one for each choice in the name of a job that the script names too.
pub(super) fn runs_named(workflow: &Yaml, script: &str) -> u64 {
    let jobs = workflow.get("jobs").and_then(Yaml::as_mapping);
    let mut names = Vec::new();
    for job in jobs.into_iter().flat_map(|jobs| jobs.values()) {
        if let Some(name) = job.get("name") {
            github::texts(name, &mut names);
        }
    }
    let on = github::triggers(workflow);
    let inputs = on.and_then(|on| on.get("workflow_dispatch")?.get("inputs")?.as_mapping());
    let spoken: BTreeSet<&str> = script
        .split(|c: char| !c.is_alphanumeric() && !"_-".contains(c))
        .collect();
    let counts = inputs.into_iter().flatten().filter_map(|(input, stated)| {
        let mark = format!("inputs.{}", input.as_str()?);
        if !names.iter().any(|name| name.contains(&mark)) {
            return None;
        }
        let options = stated.get("options")?.as_sequence()?;
        let is_named = |option: &&Yaml| option.as_str().is_some_and(|it| spoken.contains(it));
        u64::try_from(options.iter().filter(is_named).count()).ok()
    });
    counts.max().unwrap_or(1).max(1)
}
