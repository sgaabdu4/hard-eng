//! The jobs of the project itself that a request waits for, and the steps in them that repeat what the program does.

use super::expr::Can;
use super::github::{self, Calls, DEEPEST_CALL, Files, Inputs, Run, Scene, Workflow};
use super::way::{self, Read};
use super::{Project, Start, WORKFLOWS, scripts, signs, yaml};
use crate::guard;
use crate::jobs;
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value as Yaml;

/// Programs that `check` or `verify` runs, with the words that make them a check. No word stands for each run.
const HELD: [(&str, &[&str]); 21] = [
    ("actionlint", &[]),
    ("bash", &["-n"]),
    ("biome", &["check", "ci", "format", "lint"]),
    ("dart", &["analyze", "format"]),
    ("eslint", &[]),
    ("fallow", &[]),
    ("flutter", &["analyze"]),
    ("gitleaks", &[]),
    ("knip", &[]),
    ("mypy", &[]),
    ("osv-scanner", &[]),
    ("oxfmt", &[]),
    ("oxlint", &[]),
    ("prettier", &[]),
    ("py_compile", &[]),
    ("pyrefly", &[]),
    ("pyright", &[]),
    ("ruff", &[]),
    ("shellcheck", &[]),
    ("tsc", &["--noEmit"]),
    ("zizmor", &[]),
];
/// Programs that start the one that they name, with the words between.
const STARTERS: [&str; 13] = [
    "bun", "bunx", "npm", "npx", "pnpm", "pnpx", "poetry", "python", "python3", "uv", "uvx",
    "yarn", "pipx",
];
const STEPS: [&str; 7] = ["-m", "dlx", "exec", "run", "tool", "x", "--"];
/// Options of these programs that take the next word.
const TAKES: [&str; 5] = ["--package", "-p", "--with", "--directory", "--cwd"];

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Own {
    pub(crate) minutes: Option<u64>,
    /// If its limit stands elsewhere: in an expression, or in the workflow that it calls.
    pub(crate) is_limited_elsewhere: bool,
    /// What it does, to know it again under another name.
    pub(crate) body: String,
    /// If a request has to wait for it.
    pub(crate) is_waited_for: bool,
    pub(crate) repeats: BTreeSet<String>,
}

/// The file and the name of the job.
pub(crate) type Place = (String, String);

fn is_deploy(name: &str, job: &Yaml) -> bool {
    let shown = job.get("name").and_then(Yaml::as_str).unwrap_or(name);
    let steps = job.get("steps").and_then(Yaml::as_sequence);
    let mut steps = steps.into_iter().flatten();
    let goes = |step: &Yaml| {
        let text = |field| step.get(field).and_then(Yaml::as_str);
        text("run").is_some_and(signs::is_script) || text("uses").is_some_and(signs::is_action)
    };
    let called = job.get("uses").and_then(Yaml::as_str);
    (signs::is_name(name) || signs::is_name(shown))
        && (github::environment(job).is_some()
            || called.is_some_and(|it| !it.starts_with("./"))
            || steps.any(goes))
}

/// The word that names the program, without its folder and its version.
fn plain(word: &str) -> &str {
    let name = word.rsplit('/').next().unwrap_or(word);
    name.split(['@', '=']).next().unwrap_or(name)
}

fn held(words: &[String]) -> Option<String> {
    let (first, rest) = words.split_first()?;
    let name = plain(first);
    if let Some((name, all)) = HELD.iter().find(|(held, _)| *held == name) {
        let first = rest.iter().position(|word| !word.starts_with('-'));
        let is_near = |at| first.is_none_or(|first| at <= first);
        let mut words = rest.iter().enumerate();
        let word = words.find_map(|(at, word)| {
            let is_held = all.contains(&&**word) && (word.starts_with("--") || is_near(at));
            is_held.then_some(word)
        });
        return match word {
            _ if all.is_empty() => Some((*name).to_owned()),
            Some(word) if word.starts_with("--") => Some((*name).to_owned()),
            Some(word) => Some(format!("{name} {word}")),
            None => None,
        };
    }
    if !STARTERS.contains(&name) {
        return None;
    }
    let mut at = 0;
    while let Some(word) = rest.get(at) {
        if TAKES.contains(&&**word) {
            at += 2;
        } else if STEPS.contains(&&**word) || word.starts_with('-') {
            at += 1;
        } else {
            break;
        }
    }
    held(rest.get(at..)?)
}

fn repeats(job: &Yaml, read: &Read<'_>) -> BTreeSet<String> {
    let runs = scripts::of_job(job).into_iter();
    let texts = runs.map(|run| scripts::shell(&run, read));
    let found = texts.flat_map(|text| guard::programs(&signs::plain(&text)));
    found.filter_map(|words| held(&words)).collect()
}

struct Reader<'a> {
    files: &'a Files,
    found: BTreeSet<Place>,
}

impl Reader<'_> {
    fn waits(&mut self, workflow: &Workflow<'_>, run: &Run<'_>, inputs: &Inputs, above: &[&str]) {
        let runs = workflow.runs(run, inputs);
        let calls = Calls {
            files: self.files,
            seen: BTreeMap::new(),
        };
        let down = [above, &[workflow.file]].concat();
        for (name, job) in &workflow.jobs {
            if runs.get(name) == Some(&Can::NO) || is_deploy(name, job) {
                continue;
            }
            let called = calls
                .called(job, &Scene::of(run, inputs, job))
                .filter(|(inner, ..)| down.len() <= DEEPEST_CALL && !down.contains(&inner.file));
            if let Some((inner, _, inputs)) = called {
                self.waits(&inner, run, &inputs, &down);
            } else {
                self.found.insert((workflow.file.to_owned(), name.clone()));
            }
        }
    }
}

/// If a request is open when this run starts.
fn is_before_the_merge(start: &Start) -> bool {
    match start {
        Start::Request(_) | Start::Queue(_) => true,
        Start::Unclear(start) => is_before_the_merge(start),
        _ => false,
    }
}

/// Each job outside of the workflow that the program writes.
pub(crate) fn jobs(project: &Project<'_>, read: &Read<'_>) -> BTreeMap<Place, Own> {
    let texts = project.texts.iter();
    let files: Files = texts
        .filter(|(path, _)| path.starts_with(WORKFLOWS))
        .filter(|(path, text)| *path != jobs::WORKFLOW || !text.contains("hard-eng"))
        .filter_map(|(path, text)| Some((path.clone(), yaml(text).ok()?)))
        .collect();
    let mut reader = Reader {
        files: &files,
        found: BTreeSet::new(),
    };
    way::runs(project, &files, |path, text, run| {
        if is_before_the_merge(run.start) {
            let inputs = Inputs::new();
            reader.waits(&Workflow::of(path, text), run, &inputs, &[]);
        }
    });
    let ways = way::ways(project, read).into_iter();
    let asked = ways.filter(|way| way.start == way::REQUEST);
    let by_hand: BTreeSet<String> = asked.filter_map(|way| Some(way.asked?.0)).collect();
    let mut all = BTreeMap::new();
    for (path, text) in &files {
        for (name, job) in Workflow::of(path, text).jobs {
            let place = (path.clone(), name);
            let limit = job.get("timeout-minutes");
            let minutes = limit.and_then(Yaml::as_u64);
            let what = ["steps", "uses", "with"].map(|field| job.get(field));
            let own = Own {
                minutes,
                is_limited_elsewhere: job.get("uses").is_some()
                    || (limit.is_some() && minutes.is_none()),
                body: format!("{what:?}"),
                is_waited_for: reader.found.contains(&place) || by_hand.contains(path),
                repeats: repeats(job, read),
            };
            all.insert(place, own);
        }
    }
    all
}
