//! The scripts that a job starts, with the files that they load.

use super::github;
use super::way::Read;
use std::collections::BTreeSet;
use yaml_serde::Value as Yaml;

const ENDINGS: [&str; 10] = [
    ".mjs", ".cjs", ".js", ".mts", ".ts", ".py", ".sh", ".rb", ".dart", ".ps1",
];
const MOST: usize = 400;

/// Each command of a job, behind the folder that it runs in.
pub(super) fn of_job(job: &Yaml) -> Vec<String> {
    let folder = |holder: &Yaml| Some(holder.get("working-directory")?.as_str()?.to_owned());
    let usual = job.get("defaults").and_then(|it| folder(it.get("run")?));
    let steps = job.get("steps").and_then(Yaml::as_sequence);
    let steps = steps.into_iter().flatten();
    steps
        .filter_map(|step| {
            let run = step.get("run")?.as_str()?;
            let at = folder(step).or_else(|| usual.clone()).unwrap_or_default();
            Some(format!("{at}\n{run}"))
        })
        .collect()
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
    ENDINGS.iter().any(|end| word.ends_with(end)) && !word.contains("$")
}

/// The endings of scripts that a shell reads.
const SHELLS: [&str; 4] = ["bash", "ps1", "sh", "zsh"];

/// The command of a job with the text of each script of the project that it reaches.
pub(super) fn whole(command: &str, read: &Read<'_>) -> String {
    let texts = texts(command, read).into_iter();
    texts.map(|(_, text)| text).collect::<Vec<_>>().join("\n")
}

/// The same in parts, each with whether a shell reads it.
pub(super) fn texts(command: &str, read: &Read<'_>) -> Vec<(bool, String)> {
    let (folder, run) = command.split_once('\n').unwrap_or(("", command));
    let mut all = run.to_owned();
    let mut named: BTreeSet<(String, String)> = BTreeSet::new();
    for at in BTreeSet::from(["", folder]) {
        let Some(place) = joined(at, "package.json") else {
            continue;
        };
        let text = read(&place).and_then(|text| serde_json::from_str(&text).ok());
        let text: serde_json::Value = text.unwrap_or_default();
        for (name, script) in text["scripts"].as_object().into_iter().flatten() {
            if let Some(script) = script.as_str() {
                named.insert((name.clone(), script.to_owned()));
            }
        }
    }
    // A named script can start the next one by its name.
    loop {
        let spoken: BTreeSet<String> = words(&all).map(str::to_owned).collect();
        let (now, later): (BTreeSet<_>, _) = named
            .into_iter()
            .partition(|(name, _)| spoken.contains(name));
        if now.is_empty() {
            break;
        }
        for (_, script) in now {
            all.push('\n');
            all.push_str(&script);
        }
        named = later;
    }
    let mut found = vec![(true, all.clone())];
    let mut seen = BTreeSet::new();
    let mut waiting: Vec<String> = Vec::new();
    for word in words(&all).filter(|word| is_script(word)) {
        let word = word.replace('\\', "/");
        waiting.extend(["", folder].iter().filter_map(|at| joined(at, &word)));
    }
    while let Some(path) = waiting.pop() {
        if seen.len() >= MOST || !seen.insert(path.clone()) {
            continue;
        }
        let Some(text) = read(&path) else { continue };
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        for word in words(&text).filter(|word| word.starts_with("./") || word.starts_with("../")) {
            let Some(path) = joined(folder, word) else {
                continue;
            };
            if is_script(word) {
                waiting.push(path);
            } else if !word.contains('$') {
                let ends = ENDINGS.iter().map(|end| format!("{path}{end}"));
                let inside = ENDINGS.iter().map(|end| format!("{path}/index{end}"));
                waiting.extend(ends.chain(inside).filter(|path| read(path).is_some()));
            }
        }
        let ending = path
            .rsplit('/')
            .next()
            .and_then(|name| name.rsplit_once('.'));
        let is_shell = ending.is_none_or(|(_, ending)| SHELLS.contains(&ending));
        found.push((is_shell, text));
    }
    found
}

/// If a script asks the host for the runs of a workflow.
pub(super) fn looks_for_runs(text: &str) -> bool {
    let is_asked = text.contains("actions/workflows/") && text.contains("/runs");
    let forms = [
        "gh run ",
        "listWorkflowRuns",
        "'run', 'list'",
        "\"run\", \"list\"",
    ];
    is_asked || forms.iter().any(|form| text.contains(form))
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
