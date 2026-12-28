//! How long the checks of a project can take before a change is live, read from the limits in its workflows.

use super::expr::{Can, Value};
use super::github::{self, Calls, DEEPEST_CALL, Files, Inputs, Run, Scene, Workflow};
use super::scripts::{self, Command};
use super::{Project, RELEASES, Start, WORK, WORKFLOWS, together, yaml};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value as Yaml;

/// GitHub stops a job without a limit of its own after this many minutes.
const NO_LIMIT: u64 = 360;
const PUSH: &str = "a push";
/// How many jobs of a row a refusal names.
const SHOWN: usize = 8;
/// The longest way through the workflow that the program writes itself, with the jobs for a Mac.
pub const OWN_WAY: u64 = 115;
/// Each check of a request, and then the way to live, must be through in this time when it uses all of its limits.
pub const LIMIT: u64 = 30;

pub(crate) type Read<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// What the files tell about the time limit of a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Limit {
    Written,
    Missing,
    Unread,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub file: String,
    pub job: String,
    pub minutes: u64,
    limit: Limit,
}

/// Jobs that run one after the other.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Row {
    minutes: u64,
    steps: Vec<Step>,
    /// Runs started by hand that one of the jobs asks for: the file and how many of them.
    asked: Option<(String, u64)>,
}

impl Row {
    fn of(step: Step) -> Row {
        Row {
            minutes: step.minutes,
            steps: vec![step],
            asked: None,
        }
    }

    fn then(mut self, next: Row) -> Row {
        self.minutes = self.minutes.saturating_add(next.minutes);
        self.steps.extend(next.steps);
        self.asked = self.asked.or(next.asked);
        self
    }

    fn times(mut self, turns: u64) -> Row {
        self.minutes = self.minutes.saturating_mul(turns);
        for step in &mut self.steps {
            step.minutes = step.minutes.saturating_mul(turns);
        }
        self
    }
}

fn longer(one: Row, two: Row) -> Row {
    if two.minutes > one.minutes { two } else { one }
}

/// The longest way through one workflow, or through the runs that a check waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    pub file: String,
    pub start: &'static str,
    pub minutes: u64,
    pub slowest: Step,
    row: Row,
}

/// The time of a workflow, and the part of it that stands before a deploy.
#[derive(Debug, Clone, Default)]
struct Span {
    whole: Row,
    live: Option<Row>,
}

type Asked = Option<(String, u64, Row)>;

struct Reader<'a> {
    files: &'a Files,
    read: &'a Read<'a>,
    /// What each command asks for. Without it nobody looks, so a run that asks for itself has an end.
    asked: Option<RefCell<BTreeMap<Command, Asked>>>,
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

/// The time of a job in which each step has its own limit.
fn of_steps(job: &Yaml, scene: &Scene<'_>) -> Option<u64> {
    let steps = job.get("steps")?.as_sequence()?;
    let each = steps
        .iter()
        .map(|step| minutes(step.get("timeout-minutes"), scene));
    let each: Option<Vec<u64>> = each.collect();
    each.map(|each| each.into_iter().fold(0, u64::saturating_add))
}

/// How often a job runs one after another because of its matrix.
fn turns(job: &Yaml, scene: &Scene<'_>) -> u64 {
    let strategy = job.get("strategy");
    let matrix = strategy.and_then(|it| it.get("matrix")?.as_mapping());
    let Some(matrix) = matrix else { return 1 };
    let mut jobs = 1_u64;
    let mut extra = 0_u64;
    let mut parts: Vec<BTreeMap<&str, &Yaml>> = vec![BTreeMap::new()];
    for (name, values) in matrix {
        let values = values.as_sequence().map_or(&[][..], Vec::as_slice);
        let count = u64::try_from(values.len()).unwrap_or(1).max(1);
        match name.as_str() {
            Some("include") => extra = count,
            Some("exclude") | None => {}
            Some(name) => {
                jobs = jobs.saturating_mul(count);
                // The host allows 256 parts.
                if jobs <= 256 && !values.is_empty() {
                    let with = |part: &BTreeMap<_, _>| {
                        let part = part.clone();
                        let next = move |value| {
                            let mut part = part.clone();
                            part.insert(name, value);
                            part
                        };
                        values.iter().map(next).collect::<Vec<_>>()
                    };
                    parts = parts.iter().flat_map(with).collect();
                }
            }
        }
    }
    let out = matrix.get("exclude").and_then(Yaml::as_sequence);
    for out in out.into_iter().flatten().filter_map(Yaml::as_mapping) {
        let before = parts.len();
        parts.retain(|part| {
            let is_same = |(name, value): (&Yaml, &Yaml)| {
                name.as_str().and_then(|name| part.get(name)) == Some(&value)
            };
            !out.iter().all(is_same)
        });
        jobs = jobs.saturating_sub(u64::try_from(before - parts.len()).unwrap_or(0));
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
        let mut own: BTreeMap<&str, Span> = BTreeMap::new();
        for (name, job) in &workflow.jobs {
            if runs.get(name) == Some(&Can::NO) {
                continue;
            }
            let scene = Scene::of(run, inputs, job);
            let turns = turns(job, &scene);
            let called = calls
                .called(job, &scene)
                .filter(|(inner, ..)| down.len() <= DEEPEST_CALL && !down.contains(&inner.file));
            let mut one = if let Some((inner, _, inputs)) = called {
                self.span(&inner, run, &inputs, &down)
            } else if job.get("uses").is_some() {
                Span::default()
            } else {
                let stated = job.get("timeout-minutes");
                let limit = minutes(stated, &scene)
                    .or_else(|| stated.is_none().then(|| of_steps(job, &scene)).flatten());
                let row = Row::of(Step {
                    file: workflow.file.to_owned(),
                    job: name.clone(),
                    minutes: limit.unwrap_or(NO_LIMIT),
                    limit: match (limit, stated) {
                        (Some(_), _) => Limit::Written,
                        (None, None) => Limit::Missing,
                        (None, Some(_)) => Limit::Unread,
                    },
                });
                Span {
                    whole: self.with_asked(job, &scene, row),
                    live: None,
                }
            };
            one.whole = one.whole.times(turns);
            one.live = one.live.map(|row| row.times(turns));
            if needed(run.start) == Some(PUSH)
                && one.live.is_none()
                && delivers(name, job, &scene, self.files)
            {
                one.live = Some(one.whole.clone());
            }
            own.insert(name, one);
        }
        joined(workflow, &own)
    }

    /// The time of a job with the runs by hand that must be green before it can be.
    fn with_asked(&self, job: &Yaml, scene: &Scene<'_>, row: Row) -> Row {
        let Some(held) = &self.asked else { return row };
        let mut most: Asked = None;
        for command in scripts::of_job(job, scene, self.read) {
            let known = held.borrow().get(&command).cloned();
            let one = known.unwrap_or_else(|| {
                let found = self.asked(&command);
                held.borrow_mut().insert(command, found.clone());
                found
            });
            let least = most.as_ref().map_or(0, |(.., row)| row.minutes);
            if one.as_ref().is_some_and(|(.., row)| row.minutes > least) {
                most = one;
            }
        }
        let Some((file, runs, by_hand)) = most else {
            return row;
        };
        let mut all = row.then(by_hand);
        all.asked = Some((file, runs));
        all
    }

    /// The longest way of a run that a person starts, with each choice that is open.
    fn by_hand(&self, path: &str, text: &Yaml) -> Row {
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
        let alone = Reader {
            asked: None,
            ..*self
        };
        let rows = branches.iter().map(|branch| {
            let run = Run {
                event: "workflow_dispatch",
                start: &Start::OnPurpose,
                branch,
                head: None,
                actions: Vec::new(),
                default: branch,
            };
            let span = alone.span(&Workflow::of(path, text), &run, &inputs, &[]);
            span.whole
        });
        rows.reduce(longer).unwrap_or_default()
    }

    /// The runs started by hand that a command needs for the same commit, with the time of all of them.
    fn asked(&self, command: &Command) -> Asked {
        let mut most: Asked = None;
        let texts = scripts::reached(command, self.read);
        let all: Vec<&str> = texts.iter().map(|script| script.text.as_str()).collect();
        let all = all.join("\n");
        for script in &texts {
            for (path, text) in self.files {
                if dispatch(text).is_none()
                    || starts_by_itself(text)
                    || !script.needs_runs(path, text)
                {
                    continue;
                }
                let one = self.by_hand(path, text);
                let runs = scripts::runs_named(text, &all);
                let is_one_group = group(text).is_some_and(|group| !group.contains("${{"));
                let times = if is_one_group { runs } else { 1 };
                let minutes = one.minutes.saturating_mul(times);
                let row = Row { minutes, ..one };
                if most
                    .as_ref()
                    .is_none_or(|(.., most)| minutes > most.minutes)
                {
                    most = Some((path.clone(), runs, row));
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

/// If a job brings the change to a place that all share.
fn delivers(name: &str, job: &Yaml, scene: &Scene<'_>, files: &Files) -> bool {
    let brings = together::brings(name, job, scene);
    if brings == Can::NO {
        return false;
    }
    if let Some(place) = github::environment(job) {
        let named = github::written(place, scene);
        return named
            .iter()
            .any(|name| !matches!(name, Value::Text(name) if !together::is_shared(name)));
    }
    brings.yes || github::starts_a_deploy(job, files)
}

/// The rows of a workflow from the time of each job that runs.
fn joined(workflow: &Workflow<'_>, own: &BTreeMap<&str, Span>) -> Span {
    let mut ends: BTreeMap<&str, Row> = BTreeMap::new();
    let mut all = Span::default();
    // The jobs that a deploy waits for, with the deploy.
    let mut before: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut to_live: BTreeSet<&str> = BTreeSet::new();
    loop {
        let open: Vec<_> = (workflow.jobs.iter())
            .filter_map(|(name, job)| {
                Some((
                    name.as_str(),
                    github::words(job.get("needs")),
                    own.get(name.as_str())?,
                ))
            })
            .filter(|(name, needed, _)| {
                let is_there = |need: &String| {
                    !own.contains_key(need.as_str()) || ends.contains_key(need.as_str())
                };
                !ends.contains_key(name) && needed.iter().all(is_there)
            })
            .collect();
        // What is left waits for itself, and the host refuses that.
        if open.is_empty() {
            break;
        }
        for (name, needed, span) in open {
            let needed: Vec<_> = needed
                .iter()
                .filter_map(|need| ends.get_key_value(need.as_str()))
                .collect();
            let mut waits: BTreeSet<&str> = needed.iter().map(|(need, _)| **need).collect();
            for (need, _) in &needed {
                waits.extend(before.get(*need).into_iter().flatten());
            }
            let row = needed
                .into_iter()
                .map(|(_, row)| row.clone())
                .reduce(longer)
                .unwrap_or_default();
            if let Some(live) = &span.live {
                let live = row.clone().then(live.clone());
                all.live = Some(
                    all.live
                        .take()
                        .map_or_else(|| live.clone(), |most| longer(most, live.clone())),
                );
                to_live.insert(name);
                to_live.extend(&waits);
            }
            let row = row.then(span.whole.clone());
            all.whole = longer(all.whole, row.clone());
            before.insert(name, waits);
            ends.insert(name, row);
        }
    }
    // Jobs of one group run one after the other, whatever they need.
    let mut groups: BTreeMap<&str, (Row, Option<Row>)> = BTreeMap::new();
    for (name, job) in &workflow.jobs {
        let Some(span) = own.get(name.as_str()) else {
            continue;
        };
        let Some(group) = group(job).filter(|group| !group.contains("${{")) else {
            continue;
        };
        let (whole, live) = groups.entry(group).or_default();
        *whole = std::mem::take(whole).then(span.whole.clone());
        if to_live.contains(name.as_str()) {
            *live = Some(live.take().unwrap_or_default().then(span.whole.clone()));
        }
    }
    for (whole, live) in groups.into_values() {
        all.whole = longer(all.whole, whole);
        if let (Some(most), Some(live)) = (&mut all.live, live) {
            *most = longer(std::mem::take(most), live);
        }
    }
    all
}

/// If a push to this branch is on the way to live. Another branch, such as one of a trial, is nobody's wait.
fn is_on_the_way(start: &Start, project: &Project<'_>) -> bool {
    start.branch().is_some_and(|branch| {
        RELEASES.contains(&branch) || WORK.contains(&branch) || project.base_branch == Some(branch)
    })
}

/// The kind of run that a change needs before it is live. A clock or a person is in nobody's way.
fn needed(start: &Start) -> Option<&'static str> {
    match start {
        Start::Request(_) | Start::Queue(_) => Some("a pull request"),
        Start::Push(_) | Start::Merged(_) => Some(PUSH),
        Start::Unclear(start) => needed(start),
        _ => None,
    }
}

/// The longest way through each workflow that a request starts, and through each one with a deploy that a push starts, up to that deploy.
pub fn ways(project: &Project<'_>, read: &Read<'_>) -> Vec<Way> {
    let texts = project.texts.iter();
    let files: Files = texts
        .filter(|(path, _)| path.starts_with(WORKFLOWS))
        .filter_map(|(path, text)| Some((path.clone(), yaml(text).ok()?)))
        .collect();
    let reader = Reader {
        files: &files,
        read,
        asked: Some(RefCell::default()),
    };
    let mut found: BTreeMap<(&str, &'static str), Way> = BTreeMap::new();
    for (path, text) in &files {
        let mut names: BTreeSet<String> = github::branches(&github::reached(&files, path));
        names.extend(project.base_branch.map(str::to_owned));
        let workflow = Workflow::of(path, text);
        for (event, filter) in github::events(text) {
            for (start, _, actions) in github::starts(project, &event, filter, &names) {
                let Some(kind) = needed(&start) else { continue };
                if kind == PUSH && !is_on_the_way(&start, project) {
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
                    let span = reader.span(&workflow, &run, &Inputs::new(), &[]);
                    let row = if kind == PUSH {
                        span.live
                    } else {
                        Some(span.whole)
                    };
                    let Some(row) = row else { continue };
                    let slowest = row.steps.iter().rev().max_by_key(|step| step.minutes);
                    let Some(slowest) = slowest.cloned() else {
                        continue;
                    };
                    let way = Way {
                        file: path.clone(),
                        start: kind,
                        minutes: row.minutes,
                        slowest,
                        row,
                    };
                    let held = found.entry((path, kind)).or_insert_with(|| way.clone());
                    if way.minutes > held.minutes {
                        *held = way;
                    }
                }
            }
        }
    }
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
        let limited = match step.limit {
            Limit::Written => "",
            Limit::Missing => ", because it has no `timeout-minutes`",
            Limit::Unread => {
                ", because its `timeout-minutes` cannot be read from the files. Write a plain number"
            }
        };
        let asked = (self.row.asked.as_ref()).map_or_else(String::new, |(file, runs)| {
            let runs = if *runs == 1 {
                "a run".to_owned()
            } else {
                format!("{runs} runs")
            };
            format!(", with {runs} of {file} that somebody starts by hand")
        });
        let end = if self.start == PUSH {
            "live"
        } else {
            "through"
        };
        let named = |step: &Step| format!("`{}` {}", step.job, time(step.minutes));
        let row: Vec<String> = self.row.steps.iter().map(named).collect();
        let row = if row.len() > 1 {
            let left = row.len().saturating_sub(SHOWN);
            let more = if left > 0 {
                format!(" and {left} more")
            } else {
                String::new()
            };
            let shown: Vec<_> = row.into_iter().take(SHOWN).collect();
            format!(
                " These run one after the other: {}{more}.",
                shown.join(", ")
            )
        } else {
            String::new()
        };
        format!(
            "{} can take {} before it is {end}{asked}, and {} is the limit.{row} This job is the slowest with {}{limited}",
            self.start,
            time(self.minutes),
            time(limit),
            time(step.minutes),
        )
    }
}
