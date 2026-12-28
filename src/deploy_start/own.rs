//! The jobs of the project itself that a request waits for, and the steps in them that repeat what the program does.

use super::expr::Can;
use super::github::{self, Calls, DEEPEST_CALL, Files, Inputs, Run, Scene, Workflow};
use super::waits::{self, Read};
use super::{Project, WORKFLOWS, scripts, signs, yaml};
use crate::guard;
use crate::install::pin;
use crate::jobs;
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value as Yaml;

/// Programs whose work `check` or `verify` does, with the words that make them a check. No word stands for each run.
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
    ("ruff", &["check", "format"]),
    ("shellcheck", &[]),
    ("tsc", &["--noEmit"]),
    ("zizmor", &[]),
];
/// The ones of these that the program does not start: it does their work with another tool.
const OWN_TOOL: [&str; 12] = [
    "bash",
    "biome",
    "eslint",
    "gitleaks",
    "knip",
    "mypy",
    "oxfmt",
    "oxlint",
    "prettier",
    "py_compile",
    "pyright",
    "tsc",
];
/// Actions that bring something to a host and do not say so in their name, beside the ones that do.
const DEPLOY_ACTIONS: [&str; 10] = [
    "FirebaseExtended/action-hosting-deploy",
    "Azure/static-web-apps-deploy",
    "cloudflare/wrangler-action",
    "cloudflare/pages-action",
    "nwtgck/actions-netlify",
    "amondnet/vercel-action",
    "pulumi/actions",
    "actions/deploy-pages",
    "superfly/flyctl-actions",
    "peaceiris/actions-gh-pages",
];
/// A formatter that writes files looks at nothing. Only with one of these words is it a check.
const LOOKS: [(&str, &[&str]); 4] = [
    (
        "dart format",
        &["--set-exit-if-changed", "--output=none", "--output", "-o"],
    ),
    ("oxfmt", &["--check", "-c", "--list-different"]),
    ("prettier", &["--check", "-c", "--list-different", "-l"]),
    ("ruff format", &["--check", "--diff"]),
];
/// With one of these words a program writes files, gets ready, or only tells of itself.
const LOOKS_AT_NOTHING: [&str; 12] = [
    "--apply",
    "--fix",
    "--fix-only",
    "--help",
    "--init",
    "--install-types",
    "--print-config",
    "--version",
    "--write",
    "-V",
    "-h",
    "-w",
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

/// Each workflow text with what it says, so one check parses it once.
pub(crate) type Parsed = BTreeMap<String, Option<Yaml>>;

/// The file and the name of the job.
pub(crate) type Place = (String, String);

fn is_deploy(name: &str, job: &Yaml) -> bool {
    let shown = job.get("name").and_then(Yaml::as_str).unwrap_or(name);
    let steps = job.get("steps").and_then(Yaml::as_sequence);
    let steps = steps.into_iter().flatten();
    let text = |field| {
        steps
            .clone()
            .filter_map(move |step| step.get(field)?.as_str())
    };
    let is_known = |uses: &str| {
        let action = uses.split('@').next().unwrap_or(uses);
        let is_same = |known: &&str| known.eq_ignore_ascii_case(action);
        DEPLOY_ACTIONS.iter().any(is_same) || signs::is_action(uses)
    };
    let called = job.get("uses").and_then(Yaml::as_str);
    // A preview can have any name.
    text("run").any(signs::is_host_program)
        || text("uses").any(is_known)
        || (signs::is_name(name) || signs::is_name(shown))
            && (github::environment(job).is_some()
                || called.is_some_and(|uses| github::local(uses).is_none())
                || text("run").any(signs::is_script))
}

/// If the program does the work of this one with a tool of another name.
pub(crate) fn is_done_by_another(program: &str) -> bool {
    OWN_TOOL.contains(&program.split(' ').next().unwrap_or(program))
}

/// If this text of a file that a job can start may change what is said of the job: a check, or a look at the runs.
pub(crate) fn may_tell(path: &str, text: &str) -> bool {
    path.ends_with(".sh") && HELD.iter().any(|(name, _)| text.contains(name))
        || scripts::is_script(path) && scripts::looks_for_runs(text)
}

fn is_look(name: &str, rest: &[String]) -> bool {
    let has = |all: &[&str]| rest.iter().any(|word| all.contains(&&**word));
    let first = rest.iter().find(|word| !word.starts_with('-'));
    let whole = format!("{name} {}", first.map_or("", String::as_str));
    let writer = LOOKS
        .iter()
        .find(|(writer, _)| *writer == name || *writer == whole);
    !has(&LOOKS_AT_NOTHING) && writer.is_none_or(|(_, looks)| has(looks))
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
        if !is_look(name, rest) {
            return None;
        }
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

fn programs(job: &Yaml, read: &Read<'_>) -> Vec<Vec<String>> {
    let runs = scripts::of_job(job).into_iter();
    let texts = runs.map(|run| scripts::shell(&run, read));
    let found = texts.flat_map(|text| guard::programs(&signs::plain(&text)));
    found.collect()
}

/// `no-local-backend` asks for a job that starts the backend with the program, so this one needs no yes of a person. Beside it the job can only get ready.
fn is_stack(programs: &[Vec<String>]) -> bool {
    let starts = |words: &[String]| match words {
        [first, stack, dashes, _, ..] => {
            plain(first) == "hard-eng" && stack == "stack" && dashes == "--"
        }
        _ => false,
    };
    // The words of a script of package.json stand beside its name.
    let is_ready = |words: &[String]| match words {
        [first, ..] if first == "cd" => true,
        [first, second, ..] => {
            scripts::RUNNERS.contains(&&**first)
                && ["ci", "i", "install", "run", "test"].contains(&&**second)
        }
        _ => false,
    };
    let is_own = |words: &Vec<String>| starts(words) || is_ready(words);
    programs.iter().any(|words| starts(words)) && programs.iter().all(is_own)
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

/// Each job outside of the workflow that the program writes.
pub(crate) fn jobs(
    project: &Project<'_>,
    read: &Read<'_>,
    parsed: &mut Parsed,
) -> BTreeMap<Place, Own> {
    let texts = project.texts.iter();
    let files: Files = texts
        .filter(|(path, _)| path.starts_with(WORKFLOWS))
        .filter(|(path, text)| *path != jobs::WORKFLOW || pin::is_changed(text))
        .filter_map(|(path, text)| {
            let said = parsed.entry(text.clone());
            let said = said.or_insert_with(|| yaml(text).ok()).clone();
            Some((path.clone(), said?))
        })
        .collect();
    let mut reader = Reader {
        files: &files,
        found: BTreeSet::new(),
    };
    waits::runs(project, &files, |path, text, run| {
        reader.waits(&Workflow::of(path, text), run, &Inputs::new(), &[]);
    });
    let waiting = reader.found.iter().filter_map(|(file, name)| {
        let jobs = files.get(file)?.get("jobs")?;
        Some(waits::asked(jobs.get(name)?, &files, read))
    });
    let by_hand: BTreeSet<&str> = waiting.flatten().collect();
    let mut all = BTreeMap::new();
    for (path, text) in &files {
        for (name, job) in Workflow::of(path, text).jobs {
            let place = (path.clone(), name);
            let limit = job.get("timeout-minutes");
            let minutes = limit.and_then(Yaml::as_u64);
            let programs = programs(job, read);
            let what = ["steps", "uses", "with"].map(|field| job.get(field));
            let own = Own {
                minutes,
                is_limited_elsewhere: job.get("uses").is_some()
                    || (limit.is_some() && minutes.is_none()),
                body: format!("{what:?}"),
                is_waited_for: !is_stack(&programs)
                    && (reader.found.contains(&place)
                        || by_hand.contains(path.as_str()) && !is_deploy(&place.1, job)),
                repeats: programs.iter().filter_map(|words| held(words)).collect(),
            };
            all.insert(place, own);
        }
    }
    all
}
