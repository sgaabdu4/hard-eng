//! The scripts that a job starts, with the files that they load.

use super::expr::Can;
use super::github::{self, Scene};
use super::signs;
use super::way::Read;
use crate::guard;
use crate::own_scripts;
use fancy_regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use yaml_serde::Value as Yaml;

const ENDINGS: [&str; 9] = [
    ".mjs", ".cjs", ".js", ".mts", ".ts", ".py", ".sh", ".rb", ".dart",
];
const MOST: usize = 400;
/// Programs that run the file which they get.
const STARTERS: [&str; 16] = [
    ".", "bash", "bun", "dart", "dash", "deno", "node", "python", "python3", "ruby", "sh",
    "source", "ts-node", "tsx", "uv", "zsh",
];
/// With one of these such a program runs no file of the project. For a shell `-e` only means that it stops at a fault.
const NOT_RUN: [&str; 6] = ["-c", "-e", "-m", "-n", "--check", "--test"];
const SHELLS: [&str; 6] = [".", "bash", "dash", "sh", "source", "zsh"];

/// What a step runs, with the folder that it starts in and the one of the action that holds it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Command {
    at: String,
    home: String,
    run: String,
}

/// Each command of a job, also those in the project's own actions.
pub(super) fn of_job(job: &Yaml, scene: &Scene<'_>, read: &Read<'_>) -> Vec<Command> {
    let usual = job.get("defaults").and_then(|it| folder(it.get("run")?));
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let steps = job.get("steps").and_then(Yaml::as_sequence);
    let steps = steps.into_iter().flatten();
    let steps = steps.filter(|step| github::step(step, scene) != Can::NO);
    of_steps(
        steps,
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

fn of_steps<'a>(
    steps: impl Iterator<Item = &'a Yaml>,
    usual: &str,
    home: &str,
    read: &Read<'_>,
    all: &mut (&mut Vec<Command>, &mut BTreeSet<String>),
) {
    for step in steps {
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
            && let Some(steps) = action
                .get("runs")
                .and_then(|it| it.get("steps")?.as_sequence())
        {
            of_steps(
                Box::new(steps.iter()) as Box<dyn Iterator<Item = _>>,
                "",
                &own,
                read,
                all,
            );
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

/// A command or a script that a job runs.
pub(super) struct Script {
    pub(super) text: String,
    /// What it starts, when a shell reads it.
    programs: Option<Vec<Vec<String>>>,
    /// The code of a script of another language that waits for runs of one commit.
    waiting: Option<String>,
}

/// The programs of a shell text, with an expression of the host as a value that only the run knows.
fn programs(text: &str) -> Vec<Vec<String>> {
    let mut parts = text.split("${{");
    let mut all = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        all.push_str("${X}");
        all.push_str(part.split_once("}}").map_or("", |(_, rest)| rest));
    }
    own_scripts::programs(&all)
}

/// The file that a program runs. One that is only read, checked or tested is none.
fn started(words: &[String]) -> Option<&str> {
    let (first, rest) = words.split_first()?;
    let name = first.rsplit('/').next().unwrap_or(first);
    if !STARTERS.contains(&name) {
        return Some(after_value(first)).filter(|path| path.contains('/'));
    }
    let is_out = |word: &str| NOT_RUN.contains(&word) && !(word == "-e" && SHELLS.contains(&name));
    // `run` belongs to `bun` and `deno`, `pipefail` to `-o`.
    let mut rest = rest
        .iter()
        .filter(|word| !["run", "pipefail"].contains(&word.as_str()));
    let file = rest.find(|word| !word.starts_with('-') || is_out(word))?;
    Some(after_value(file)).filter(|file| !file.starts_with('-'))
}

/// `/b.sh` of `$(dirname "$0")/b.sh`.
fn after_value(word: &str) -> &str {
    word.rsplit(guard::RUN_TIME).next().unwrap_or(word)
}

/// A command with each script of the project that it runs.
pub(super) fn reached(command: &Command, read: &Read<'_>) -> Vec<Script> {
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
        let programs = is_shell.then(|| programs(&text));
        let mut files = Vec::new();
        if let Some(programs) = &programs {
            let is_started = |name: &str| {
                let starts = |words: &Vec<String>| own_scripts::names(words, name, true);
                programs.iter().any(starts)
            };
            let split = named
                .into_iter()
                .partition(|((_, name), _)| is_started(name));
            let (now, later): (BTreeMap<_, _>, _) = split;
            named = later;
            waiting.extend(now.into_iter().map(|((at, _), script)| (script, at, true)));
            for file in programs.iter().filter_map(|words| started(words)) {
                let places = ["", &command.at, &home];
                files.extend(places.iter().filter_map(|at| joined(at, file)));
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
                let is_shell =
                    !ENDINGS.iter().any(|end| path.ends_with(end)) || path.ends_with(".sh");
                waiting.push((text, home.to_owned(), is_shell));
            }
        }
        let waiting = if programs.is_none() {
            Some(code(&text)).filter(|text| lists_one_commit(text))
        } else {
            None
        };
        all.push(Script {
            text,
            programs,
            waiting,
        });
    }
    all
}

impl Script {
    /// If it asks the host for runs of this workflow for one commit, which somebody else has to start.
    /// One that reads the last run of any commit waits for nobody, and one that stops old runs neither.
    pub(super) fn needs_runs(&self, path: &str, workflow: &Yaml) -> bool {
        let file = path.rsplit('/').next().unwrap_or(path);
        let title = workflow.get("name").and_then(Yaml::as_str);
        match &self.programs {
            Some(programs) => {
                let is_it = |name: &str| name == file || Some(name) == title || name == path;
                let cancels = |words: &Vec<String>| is_gh(words, "cancel");
                !programs.iter().any(cancels)
                    && programs.iter().any(|words| asks(words, file, &is_it))
            }
            None => self
                .waiting
                .as_ref()
                .is_some_and(|text| text.contains(file)),
        }
    }

    /// If it starts a run of this workflow itself.
    pub(super) fn starts_runs(&self, path: &str, workflow: &Yaml) -> bool {
        let file = path.rsplit('/').next().unwrap_or(path);
        if self.programs.is_none() {
            let text = code(&self.text);
            let forms = ["createWorkflowDispatch", "/dispatches"];
            return text.contains(file)
                && (matches(&text, &STARTS) || forms.iter().any(|form| text.contains(form)));
        }
        let title = workflow.get("name").and_then(Yaml::as_str);
        let is_it = |name: &String| name == file || Some(name.as_str()) == title || name == path;
        signs::started_workflows(&self.text).iter().any(is_it)
    }
}

/// How a script of another language lists runs, picks those of one commit, and starts one.
static LISTS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"actions/workflows/[^\s]*/runs|listWorkflowRuns|gh run list|["']run["'],\s*["']list["']"#,
    )
    .ok()
});
static ONE_COMMIT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"[?&]head_sha=|listWorkflowRuns(ForRepo)?\b[^)]*head_sha|head_?[sS]ha\s*={2,3}|={2,3}\s*[\w.]*head_?[sS]ha\b|--commit\b"#,
    )
    .ok()
});
static STARTS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"["']workflow["'],\s*["']run["']|(exec\w*|spawn\w*|run|system)\(\s*["'`]gh workflow run|\$\s*`gh workflow run|\bgh\(\s*["'`]workflow run"#,
    )
    .ok()
});

/// If a script of another language lists runs of one commit.
fn lists_one_commit(text: &str) -> bool {
    matches(text, &LISTS) && matches(text, &ONE_COMMIT)
}

fn matches(text: &str, form: &LazyLock<Option<Regex>>) -> bool {
    form.as_ref()
        .is_some_and(|form| form.is_match(text).unwrap_or(false))
}

/// The text without its lines of comment.
fn code(text: &str) -> String {
    let marks = ["#", "//", "*", "/*"];
    let is_code = |line: &&str| !marks.iter().any(|mark| line.trim_start().starts_with(mark));
    text.lines().filter(is_code).collect::<Vec<_>>().join("\n")
}

fn is_gh(words: &[String], verb: &str) -> bool {
    let is_program = words
        .first()
        .is_some_and(|word| word.rsplit('/').next() == Some("gh"));
    is_program && words.windows(2).any(|two| two == ["run", verb])
}

/// If one program asks for the runs of a workflow and of one commit.
fn asks(words: &[String], file: &str, is_it: &dyn Fn(&str) -> bool) -> bool {
    let value = |long: &str, short: &str| {
        let next = words
            .windows(2)
            .find(|two| two[0] == long || two[0] == short);
        let joined = words
            .iter()
            .find_map(|word| word.strip_prefix(long)?.strip_prefix('='));
        next.map(|two| two[1].as_str()).or(joined)
    };
    let is_compared = || words.iter().any(|word| matches(word, &ONE_COMMIT));
    if is_gh(words, "list") {
        let is_one = is_compared() || value("--commit", "-c").is_some();
        return is_one && value("--workflow", "-w").is_some_and(is_it);
    }
    let address = format!("actions/workflows/{file}/runs");
    let is_asked = words.iter().any(|word| word.contains(&address));
    let is_given = words.iter().any(|word| word.starts_with("head_sha="));
    is_asked && (is_compared() || is_given)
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
