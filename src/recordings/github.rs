//! The jobs of GitHub workflows: the steps that run a suite, and the uploads after them.

use super::need::{Gap, Uploads};
use super::suites::{At, Suite, Walk};
use super::upload::{self, Failed};
use super::{Ci, Project, joined, line_of_key};
use std::collections::BTreeSet;
use yaml_serde::Value;

const UPLOAD: &str = "actions/upload-artifact@";
/// As deep as a runner nests composite actions.
const NESTING: usize = 10;

pub(super) fn judge(project: &Project<'_>, ci: &mut Ci) {
    let workflows = project.files.iter().filter(|path| {
        let name = path.strip_prefix(".github/workflows/");
        name.is_some_and(|name| {
            !name.contains('/') && (name.ends_with(".yml") || name.ends_with(".yaml"))
        })
    });
    for path in workflows {
        let Some(text) = project.text(path) else {
            continue;
        };
        let Ok(workflow) = yaml_serde::from_str::<Value>(&text) else {
            if project.has_suite() {
                ci.notes.insert(format!(
                    "{path} cannot be read as YAML, so its recording is not judged"
                ));
            }
            continue;
        };
        let jobs = workflow.get("jobs").and_then(Value::as_mapping);
        for (name, job) in jobs.into_iter().flatten() {
            let Some(name) = name.as_str() else {
                continue;
            };
            if let Some(used) = job.get("uses").and_then(Value::as_str) {
                if !used.starts_with("./") && project.has_suite() {
                    ci.notes.insert(format!(
                        "{path} job {name} uses a workflow outside this repository, so its recording is not judged"
                    ));
                }
                continue;
            }
            let line = line_of_key(&text, Some("jobs"), name);
            judge_job(
                project,
                ci,
                &Job {
                    path,
                    name,
                    line,
                    job,
                    workflow: &workflow,
                },
            );
        }
    }
}

struct Job<'a> {
    path: &'a str,
    name: &'a str,
    line: u32,
    job: &'a Value,
    workflow: &'a Value,
}

/// A step of a job, or of a composite action that a step of the job uses.
struct Step {
    value: Value,
    /// The number and the `if` of each step that leads here, this one last.
    levels: Vec<(usize, Option<String>)>,
    /// The id of the outermost step and of this one.
    ids: (Option<String>, Option<String>),
    is_allowed: bool,
    in_action: bool,
}

fn text_of(value: &Value, key: &str) -> Option<String> {
    let found = value.get(key)?;
    match found {
        Value::Bool(flag) => Some(flag.to_string()),
        _ => found.as_str().map(str::to_owned),
    }
}

/// The folder in the workspace that the repository is checked out into.
fn checkout_folder(job: &Value) -> String {
    let steps = job.get("steps").and_then(Value::as_sequence);
    let own = steps.into_iter().flatten().find_map(|step| {
        let used = step.get("uses")?.as_str()?;
        let with = step.get("with")?;
        let is_own = used.starts_with("actions/checkout@") && with.get("repository").is_none();
        let folder = with.get("path")?.as_str()?;
        is_own.then(|| joined("", folder))?
    });
    own.unwrap_or_default()
}

fn below<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    if folder.is_empty() {
        return Some(path);
    }
    let rest = path.strip_prefix(folder)?;
    rest.strip_prefix('/').or(rest.is_empty().then_some(rest))
}

struct Steps<'a> {
    project: &'a Project<'a>,
    checkout: String,
    found: Vec<Step>,
    count: usize,
    actions: BTreeSet<String>,
}

impl Steps<'_> {
    fn add(&mut self, list: Option<&Value>, outer: &Step) {
        for value in list.and_then(Value::as_sequence).into_iter().flatten() {
            self.count += 1;
            let mut levels = outer.levels.clone();
            levels.push((self.count, text_of(value, "if")));
            let id = text_of(value, "id");
            let step = Step {
                value: value.clone(),
                ids: (outer.ids.0.clone().or_else(|| id.clone()), id),
                is_allowed: outer.is_allowed
                    || text_of(value, "continue-on-error").as_deref() == Some("true"),
                in_action: outer.in_action,
                levels,
            };
            let action = self.action(&step);
            match action {
                Some(steps) => self.add(
                    Some(&steps),
                    &Step {
                        in_action: true,
                        ..step
                    },
                ),
                None => self.found.push(step),
            }
        }
    }

    /// The steps of a composite action of this repository.
    fn action(&mut self, step: &Step) -> Option<Value> {
        let used = step.value.get("uses")?.as_str()?;
        if !used.starts_with("./") || step.levels.len() > NESTING {
            return None;
        }
        let folder = joined("", used)?;
        let folder = below(&folder, &self.checkout)?;
        let (path, text) = ["action.yml", "action.yaml"].iter().find_map(|name| {
            let path = joined(folder, name)?;
            let text = self.project.text(&path)?;
            Some((path, text))
        })?;
        let action: Value = yaml_serde::from_str(&text).ok()?;
        let steps = action.get("runs")?.get("steps")?.clone();
        self.actions.insert(path);
        Some(steps)
    }
}

/// The uploads of a job that come after a test step.
struct Later<'a> {
    test: &'a Step,
    steps: &'a [Step],
    checkout: &'a str,
}

impl Later<'_> {
    /// Whether this step runs after the test step failed.
    fn runs(&self, step: &Step) -> (Option<bool>, Option<String>) {
        let shared = self
            .test
            .levels
            .iter()
            .zip(&step.levels)
            .take_while(|(one, two)| one.0 == two.0)
            .count();
        let id = if shared == 0 {
            &self.test.ids.0
        } else {
            &self.test.ids.1
        };
        let state = Failed {
            step: id.as_deref(),
            is_allowed: self.test.is_allowed,
        };
        let mut result = Some(true);
        let mut stops = None;
        for (at, (_, condition)) in step.levels.iter().enumerate().skip(shared) {
            // Inside an action, a step with no `if` runs when the action runs.
            if at > shared && condition.is_none() {
                continue;
            }
            let found = upload::runs(condition.as_deref(), &state);
            if found != Some(true) {
                stops.clone_from(condition);
                result = match (result, found) {
                    (Some(false), _) | (_, Some(false)) => Some(false),
                    _ => None,
                };
            }
        }
        (result, stops)
    }

    fn uploads(&self) -> impl Iterator<Item = (&Step, Vec<String>)> {
        self.steps.iter().filter_map(|step| {
            let used = step.value.get("uses")?.as_str()?;
            used.starts_with(UPLOAD).then_some(())?;
            let paths = text_of(step.value.get("with")?, "path")?;
            Some((step, paths.lines().map(str::to_owned).collect()))
        })
    }
}

impl Uploads for Later<'_> {
    fn keeps(&self, path: Option<&str>) -> Option<bool> {
        let path = path.and_then(|path| joined(self.checkout, path));
        let mut is_told = true;
        for (step, paths) in self.uploads() {
            let holds = path
                .as_deref()
                .map_or(Some(true), |path| upload::holds(&paths, path));
            match (holds, self.runs(step).0) {
                (Some(true), Some(true)) => return Some(true),
                (Some(false), _) | (_, Some(false)) => {}
                _ => is_told = false,
            }
        }
        is_told.then_some(false)
    }
}

fn judge_job(project: &Project<'_>, ci: &mut Ci, job: &Job<'_>) {
    let Job { path, name, .. } = job;
    let mut steps = Steps {
        project,
        checkout: checkout_folder(job.job),
        found: Vec::new(),
        count: 0,
        actions: BTreeSet::new(),
    };
    let top = Step {
        value: Value::Null,
        levels: Vec::new(),
        ids: (None, None),
        is_allowed: false,
        in_action: false,
    };
    steps.add(job.job.get("steps"), &top);
    let defaults = |from: &Value| {
        let run = from.get("defaults")?.get("run")?;
        text_of(run, "working-directory")
    };
    let default = defaults(job.job).or_else(|| defaults(job.workflow));
    let mut walk = Walk::new(project);
    let mut runs: Vec<(usize, Suite)> = Vec::new();
    for (at, step) in steps.found.iter().enumerate() {
        let Some(command) = step.value.get("run").and_then(Value::as_str) else {
            continue;
        };
        let given = text_of(&step.value, "working-directory");
        let folder = given.or_else(|| default.clone().filter(|_| !step.in_action));
        let folder = match folder {
            Some(folder) if folder.contains("${{") => None,
            Some(folder) => joined("", &folder)
                .and_then(|folder| below(&folder, &steps.checkout).map(str::to_owned)),
            None => Some(String::new()),
        };
        let at_step = At {
            folder,
            outputs: Vec::new(),
        };
        walk.run(&plain(command), &at_step, 0);
        runs.extend(walk.found.drain(..).map(|suite| (at, suite)));
    }
    ci.notes.extend(
        std::mem::take(&mut walk.notes)
            .into_iter()
            .map(|note| format!("{path} job {name}: {note}")),
    );
    if runs.is_empty() {
        return;
    }
    let mut gap = Gap::default();
    let mut stopped = None;
    for (at, suite) in &runs {
        let Some(test) = steps.found.get(*at) else {
            continue;
        };
        let later = Later {
            test,
            steps: steps.found.get(at + 1..).unwrap_or_default(),
            checkout: &steps.checkout,
        };
        let found: Vec<_> = later.uploads().map(|(step, _)| later.runs(step)).collect();
        if !gap.add(suite, &later) {
            let condition = found.iter().find(|(runs, _)| runs.is_none());
            let condition = condition.and_then(|(_, condition)| condition.as_deref());
            ci.notes.insert(format!(
                "{path} job {name}: only a run can tell whether the upload keeps the recording (`{}`), so it is not judged",
                condition.unwrap_or("path")
            ));
        }
        stopped = stopped.or_else(|| {
            let mut never = found.into_iter().filter(|(runs, _)| *runs == Some(false));
            never.next().map(|(_, condition)| condition)
        });
    }
    if gap.has_browser_output() && reads_secret(job) {
        gap.drop_browser_output();
        ci.notes.insert(format!(
            "{path} job {name} reads a stored secret, and rule workflow-secret-upload forbids to upload its browser output, so its recording is not judged"
        ));
    }
    let add = format!(
        "Add after the test step: - {{uses: actions/upload-artifact@v7, if: failure(), with: {{path: {}}}}}",
        gap.paths()
    );
    // The lines stand first, so that a cut of a long line keeps them.
    let goes_on = runs
        .iter()
        .any(|(at, _)| steps.found.get(*at).is_some_and(|test| test.is_allowed));
    let add = match stopped {
        _ if goes_on => format!("{add}. The test step has continue-on-error, so use if: always()"),
        Some(Some(condition)) => {
            format!("{add}. A step with `if: {condition}` does not run after a failed test")
        }
        Some(None) => format!("{add}. A step with no `if` does not run after a failed test"),
        None => add,
    };
    if let Some(message) = gap.said(name, &add) {
        let mut sources = walk.used;
        sources.extend(steps.actions);
        sources.insert((*path).to_owned());
        ci.add(path, job.line, message, &sources);
    }
}

/// The shell reader takes a value of the host as text that only the run knows.
fn plain(command: &str) -> String {
    let mut text = command
        .replace("${{ github.workspace }}", "/@root")
        .replace("$GITHUB_WORKSPACE", "/@root")
        .replace("${GITHUB_WORKSPACE}", "/@root");
    while let Some(start) = text.find("${{")
        && let Some(length) = text.get(start..).and_then(|rest| rest.find("}}"))
    {
        text.replace_range(start..start + length + 2, "$HOST_VALUE");
    }
    text
}

/// The same reads that rule workflow-secret-upload counts.
fn reads_secret(job: &Job<'_>) -> bool {
    fn reads(value: &Value) -> bool {
        match value {
            Value::String(text) => text.split("${{").skip(1).any(|expression| {
                let expression = expression.split("}}").next().unwrap_or_default();
                let lower = expression
                    .to_ascii_lowercase()
                    .replace(['"', '\'', ' '], "");
                let takes = lower.split("secrets").skip(1).any(|rest| {
                    let named = rest.strip_prefix('.').or_else(|| rest.strip_prefix('['));
                    named.is_some_and(|name| !name.starts_with("github_token"))
                });
                takes || lower.contains("tojson(secrets)")
            }),
            Value::Sequence(items) => items.iter().any(reads),
            Value::Mapping(map) => map.iter().any(|(_, value)| reads(value)),
            _ => false,
        }
    }
    reads(job.job) || job.workflow.get("env").is_some_and(reads)
}
