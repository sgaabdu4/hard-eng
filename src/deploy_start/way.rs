//! How long the checks of a project can take before a change is live, read from the limits in its workflows.

use super::expr::{Can, Value};
use super::github::{self, Calls, DEEPEST_CALL, Files, Inputs, Run, Scene, Workflow};
use super::{Project, Start, WORKFLOWS, scripts, yaml};
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value as Yaml;

/// GitHub stops a job without a limit of its own after this many minutes.
const NO_LIMIT: u64 = 360;
/// The longest way through the workflow that the program writes itself, with the jobs for a Mac.
pub const OWN_WAY: u64 = 85;
/// Each check of a request, and then the way to live, must be through in this time when it uses all of its limits.
pub const LIMIT: u64 = 30;

/// The kind of run that starts while a request is open.
pub(super) const REQUEST: &str = "a pull request";

pub(crate) type Read<'a> = dyn Fn(&str) -> Option<String> + 'a;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub file: String,
    pub job: String,
    pub minutes: u64,
    pub is_limited: bool,
}

/// The longest way through one workflow, or through the runs that a check waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    pub file: String,
    pub start: &'static str,
    pub minutes: u64,
    pub slowest: Step,
    /// Runs started by hand that a job of this workflow asks for: the file and how many of them.
    pub asked: Option<(String, u64)>,
}

#[derive(Debug, Clone, Default)]
struct Span {
    minutes: u64,
    slowest: Option<Step>,
    scripts: Vec<String>,
}

struct Reader<'a> {
    files: &'a Files,
    read: &'a Read<'a>,
}

fn minutes(value: Option<&Yaml>, scene: &Scene<'_>) -> Option<u64> {
    let read = |value: &Value| {
        let number = match value {
            Value::Number(number) => Some(*number),
            Value::Text(text) => text.trim().parse().ok(),
            _ => None,
        }?;
        format!("{:.0}", number.ceil()).parse::<u64>().ok()
    };
    let known: Option<Vec<u64>> = github::written(value?, scene).iter().map(read).collect();
    known?.into_iter().max()
}

/// How often a job runs one after another because of its matrix.
fn turns(job: &Yaml, scene: &Scene<'_>) -> u64 {
    let strategy = job.get("strategy");
    let matrix = strategy.and_then(|it| it.get("matrix")?.as_mapping());
    let Some(matrix) = matrix else { return 1 };
    let mut jobs = 1_u64;
    let mut extra = 0_u64;
    for (name, values) in matrix {
        let count = values.as_sequence().map_or(1, Vec::len);
        let count = u64::try_from(count).unwrap_or(1);
        match name.as_str() {
            Some("include") => extra = count,
            Some("exclude") => {}
            _ => jobs = jobs.saturating_mul(count.max(1)),
        }
    }
    if matrix.keys().all(|name| name.as_str() == Some("include")) {
        jobs = extra.max(1);
    }
    let is_one_group = group(job).is_some_and(|group| !group.contains("matrix."));
    let side_by_side = if is_one_group {
        Some(1)
    } else {
        minutes(strategy.and_then(|it| it.get("max-parallel")), scene)
    };
    side_by_side.map_or(1, |most| jobs.div_ceil(most.max(1)))
}

fn group(holder: &Yaml) -> Option<&str> {
    let held = holder.get("concurrency")?;
    held.as_str().or_else(|| held.get("group")?.as_str())
}

impl Reader<'_> {
    fn span(
        &self,
        workflow: &Workflow<'_>,
        run: &Run<'_>,
        inputs: &Inputs,
        above: &[&str],
    ) -> Span {
        let runs = workflow.runs(run, inputs);
        let calls = Calls {
            files: self.files,
            seen: BTreeMap::new(),
        };
        let down = [above, &[workflow.file]].concat();
        let mut all = Span::default();
        let mut own: BTreeMap<&str, u64> = BTreeMap::new();
        let mut in_line: BTreeMap<&str, u64> = BTreeMap::new();
        for (name, job) in &workflow.jobs {
            if runs.get(name) == Some(&Can::NO) {
                continue;
            }
            let scene = Scene::of(run, inputs, job);
            let turns = turns(job, &scene);
            let called = calls
                .called(job, &scene)
                .filter(|(inner, ..)| down.len() <= DEEPEST_CALL && !down.contains(&inner.file));
            let one = if let Some((inner, _, inputs)) = called {
                self.span(&inner, run, &inputs, &down)
            } else if job.get("uses").is_some() {
                Span::default()
            } else {
                let limit = minutes(job.get("timeout-minutes"), &scene);
                let minutes = limit.unwrap_or(NO_LIMIT);
                Span {
                    minutes,
                    slowest: Some(Step {
                        file: workflow.file.to_owned(),
                        job: name.clone(),
                        minutes: minutes.saturating_mul(turns),
                        is_limited: limit.is_some(),
                    }),
                    scripts: scripts::of_job(job),
                }
            };
            let minutes = one.minutes.saturating_mul(turns);
            own.insert(name, minutes);
            if let Some(group) = group(job).filter(|group| !group.contains("${{")) {
                *in_line.entry(group).or_default() += minutes;
            }
            let is_slower = |step: &Step| {
                let most = all.slowest.as_ref();
                most.is_none_or(|most| step.minutes > most.minutes)
            };
            if one.slowest.as_ref().is_some_and(is_slower) {
                all.slowest = one.slowest;
            }
            all.scripts.extend(one.scripts);
        }
        let longest = longest(workflow, &own);
        all.minutes = in_line.into_values().chain([longest]).max().unwrap_or(0);
        all
    }

    /// The longest way of a run that a person starts, with each choice that is open.
    fn by_hand(&self, path: &str, text: &Yaml) -> Span {
        let stated = dispatch(text).and_then(|it| it.get("inputs")?.as_mapping());
        let names = stated
            .into_iter()
            .flatten()
            .filter_map(|(name, _)| name.as_str());
        let inputs: Inputs = names
            .map(|name| (name.to_lowercase(), vec![Value::Hidden]))
            .collect();
        let mut branches = github::branches(&github::reached(self.files, path));
        branches.insert("main".to_owned());
        let spans = branches.iter().map(|branch| {
            let run = Run {
                event: "workflow_dispatch",
                start: &Start::OnPurpose,
                branch,
                head: None,
                actions: Vec::new(),
                default: branch,
            };
            self.span(&Workflow::of(path, text), &run, &inputs, &[])
        });
        spans.max_by_key(|span| span.minutes).unwrap_or_default()
    }

    /// The runs started by hand that a script of a job looks for, with the time of all that must be green.
    fn asked(&self, jobs: &[String]) -> Option<(String, u64, Span)> {
        let mut most: Option<(String, u64, Span)> = None;
        for script in jobs {
            let whole = scripts::whole(script, self.read);
            if !scripts::looks_for_runs(&whole) {
                continue;
            }
            for (path, text) in self.files {
                let name = path.rsplit('/').next().unwrap_or(path);
                if dispatch(text).is_none() || starts_by_itself(text) || !whole.contains(name) {
                    continue;
                }
                let one = self.by_hand(path, text);
                let runs = scripts::runs_named(text, &whole);
                let is_one_group = group(text).is_some_and(|group| !group.contains("${{"));
                let times = if is_one_group { runs } else { 1 };
                let minutes = one.minutes.saturating_mul(times);
                if most
                    .as_ref()
                    .is_none_or(|(.., most)| minutes > most.minutes)
                {
                    most = Some((path.clone(), runs, Span { minutes, ..one }));
                }
            }
        }
        most
    }
}

fn dispatch(text: &Yaml) -> Option<&Yaml> {
    let on = github::triggers(text)?;
    if github::words(Some(on))
        .iter()
        .any(|it| it == "workflow_dispatch")
    {
        return Some(on);
    }
    on.get("workflow_dispatch")
}

fn starts_by_itself(text: &Yaml) -> bool {
    let names = ["push", "pull_request", "pull_request_target", "merge_group"];
    let mut events = github::events(text).into_iter();
    events.any(|(name, _)| names.contains(&name.as_str()))
}

fn longest(workflow: &Workflow<'_>, own: &BTreeMap<&str, u64>) -> u64 {
    let mut ends: BTreeMap<&str, u64> = BTreeMap::new();
    // One pass for each job is enough for the longest chain, also when the host would refuse a circle.
    for _ in &workflow.jobs {
        for (name, job) in &workflow.jobs {
            let needed = github::words(job.get("needs"));
            let before = needed.iter().filter_map(|need| ends.get(need.as_str()));
            let end = before.max().unwrap_or(&0) + own.get(name.as_str()).unwrap_or(&0);
            if needed.iter().all(|need| need != name) {
                ends.insert(name, end);
            }
        }
    }
    ends.into_values().max().unwrap_or(0)
}

/// The kind of run that a change needs before it is live. A clock or a person is in nobody's way.
fn needed(start: &Start) -> Option<&'static str> {
    match start {
        Start::Request(_) | Start::Queue(_) => Some(REQUEST),
        Start::Push(_) | Start::Merged(_) => Some("a push"),
        Start::Unclear(start) => needed(start),
        _ => None,
    }
}

/// Each kind of run that a change needs before it is live.
pub(super) fn runs(
    project: &Project<'_>,
    files: &Files,
    mut each: impl FnMut(&str, &Yaml, &Run<'_>),
) {
    for (path, text) in files {
        let mut names: BTreeSet<String> = github::branches(&github::reached(files, path));
        names.extend(project.base_branch.map(str::to_owned));
        for (event, filter) in github::events(text) {
            for (start, _, actions) in github::starts(project, &event, filter, &names) {
                if needed(&start).is_none() {
                    continue;
                }
                for default in project.defaults(&names) {
                    let run = Run {
                        event: &event,
                        start: &start,
                        branch: start.branch().unwrap_or(&default),
                        head: None,
                        actions: actions.clone(),
                        default: &default,
                    };
                    each(path, text, &run);
                }
            }
        }
    }
}

/// The longest way through each workflow that a request or a push starts.
pub fn ways(project: &Project<'_>, read: &Read<'_>) -> Vec<Way> {
    let texts = project.texts.iter();
    let files: Files = texts
        .filter(|(path, _)| path.starts_with(WORKFLOWS))
        .filter_map(|(path, text)| Some((path.clone(), yaml(text).ok()?)))
        .collect();
    let reader = Reader {
        files: &files,
        read,
    };
    let mut found: BTreeMap<(String, &'static str), Way> = BTreeMap::new();
    runs(project, &files, |path, text, run| {
        let Some(kind) = needed(run.start) else {
            return;
        };
        let mut span = reader.span(&Workflow::of(path, text), run, &Inputs::new(), &[]);
        let asked = reader.asked(&span.scripts);
        if let Some((_, _, by_hand)) = &asked {
            span.minutes += by_hand.minutes;
            span.slowest = by_hand.slowest.clone().or(span.slowest);
        }
        let Some(slowest) = span.slowest else {
            return;
        };
        let way = Way {
            file: path.to_owned(),
            start: kind,
            minutes: span.minutes,
            slowest,
            asked: asked.map(|(file, runs, _)| (file, runs)),
        };
        let held = found
            .entry((path.to_owned(), kind))
            .or_insert_with(|| way.clone());
        if way.minutes > held.minutes {
            *held = way;
        }
    });
    found.into_values().collect()
}

pub(crate) fn time(minutes: u64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

impl Way {
    /// The whole sentence behind the name of the slowest job.
    pub(crate) fn told(&self, limit: u64) -> String {
        let step = &self.slowest;
        let limited = if step.is_limited {
            ""
        } else {
            ", because it has no `timeout-minutes`"
        };
        let asked = self
            .asked
            .as_ref()
            .map_or_else(String::new, |(file, runs)| {
                let runs = if *runs == 1 {
                    "a run".to_owned()
                } else {
                    format!("{runs} runs")
                };
                format!(", with {runs} of {file} that somebody starts by hand")
            });
        format!(
            "{} can take {} before it is through{asked}, and {} is the limit. This job is the slowest with {}{limited}",
            self.start,
            time(self.minutes),
            time(limit),
            time(step.minutes),
        )
    }
}
