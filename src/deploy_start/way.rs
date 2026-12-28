//! How long the checks of a project can take before a change is live, read from the limits in its workflows.

use super::expr::{Can, Value};
use super::github::{self, Calls, DEEPEST_CALL, Files, Inputs, Run, Scene, Workflow};
use super::scripts::{self, Command};
use super::{Project, RELEASES, Start, WORK, WORKFLOWS, together, yaml};
use std::cell::RefCell;
use std::cmp::Reverse;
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
    Zero,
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

    fn slowest(&self) -> Option<&Step> {
        self.steps.iter().rev().max_by_key(|step| step.minutes)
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

/// The longest row for each job that is the slowest of one, so that each of them can be named at once.
#[derive(Debug, Clone, Default)]
struct Rows(BTreeMap<Option<(String, String)>, Row>);

impl Rows {
    fn of(row: Row) -> Rows {
        let mut all = Rows::default();
        all.add(row);
        all
    }

    fn add(&mut self, row: Row) {
        let key = row
            .slowest()
            .map(|step| (step.file.clone(), step.job.clone()));
        let held = self.0.entry(key).or_default();
        *held = longer(std::mem::take(held), row);
    }

    fn extend(&mut self, rows: Rows) {
        rows.0.into_values().for_each(|row| self.add(row));
    }

    fn longest(&self) -> Row {
        let all = self.0.values().cloned();
        all.reduce(longer).unwrap_or_default()
    }

    /// Each way to here with each way from here. What takes no time of its own keeps the way before it.
    fn then(self, next: Rows) -> Rows {
        if next.0.is_empty() {
            return self;
        }
        if self.0.is_empty() {
            return next;
        }
        let mut all = Rows::default();
        for row in self.0.values() {
            for next in next.0.values() {
                all.add(row.clone().then(next.clone()));
            }
        }
        all
    }

    fn times(mut self, turns: u64) -> Rows {
        for row in self.0.values_mut() {
            *row = std::mem::take(row).times(turns);
        }
        self
    }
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
    whole: Rows,
    live: Option<Rows>,
}

/// What a command asks for: runs that a person starts, each with its file, how many of them and their time.
type Asked = Vec<(String, u64, Row)>;

struct Reader<'a> {
    files: &'a Files,
    read: &'a Read<'a>,
    /// What each command asks for. Without it nobody looks, so a run that asks for itself has an end.
    asked: Option<RefCell<BTreeMap<Command, Asked>>>,
}

fn minutes(value: Option<&Yaml>, scene: &Scene<'_>) -> Option<Vec<u64>> {
    let read = |value: &Value| {
        let number = match value {
            Value::Number(number) => Some(*number),
            Value::Text(text) => text.trim().parse().ok(),
            _ => None,
        }?;
        format!("{:.0}", number.ceil()).parse::<u64>().ok()
    };
    let known: Option<Vec<u64>> = github::written(value?, scene).iter().map(read).collect();
    known.filter(|known| !known.is_empty())
}

fn most(known: &[u64]) -> Option<u64> {
    known.iter().copied().max()
}

/// The time of a job in which each step has its own limit.
fn of_steps(job: &Yaml, scene: &Scene<'_>) -> Option<u64> {
    let steps = job.get("steps")?.as_sequence()?;
    let each = steps.iter().map(|step| {
        // A step with 0 has no limit.
        let known = minutes(step.get("timeout-minutes"), scene);
        most(&known.filter(|known| !known.contains(&0))?)
    });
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
    let is_own = |group: &str| {
        let mut asked = group.split("${{").skip(1);
        asked.any(|part| {
            let part = part.split("}}").next().unwrap_or(part);
            let forms = ["matrix.", "matrix[", "matrix)", "strategy."];
            forms.iter().any(|form| part.contains(form))
        })
    };
    let is_one_group = group(job).is_some_and(|group| !is_own(group));
    let side_by_side = if is_one_group {
        Some(1)
    } else {
        minutes(strategy.and_then(|it| it.get("max-parallel")), scene)
            .and_then(|known| most(&known))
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
        let starters = Starters {
            reader: self,
            workflow,
            runs: &runs,
            top: down.first().copied().unwrap_or(workflow.file),
            held: RefCell::default(),
        };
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
                let known = minutes(stated, &scene);
                let (limit, told) = match &known {
                    Some(known) if known.contains(&0) => (None, Limit::Zero),
                    Some(known) => (most(known), Limit::Written),
                    None if stated.is_some() => (None, Limit::Unread),
                    None => match of_steps(job, &scene) {
                        Some(sum) => (Some(sum), Limit::Written),
                        None => (None, Limit::Missing),
                    },
                };
                let row = Row::of(Step {
                    file: workflow.file.to_owned(),
                    job: name.clone(),
                    minutes: limit.unwrap_or(NO_LIMIT),
                    limit: told,
                });
                Span {
                    whole: Rows::of(self.with_asked(&starters, (name, job, &scene), row)),
                    live: None,
                }
            };
            one.whole = one.whole.times(turns);
            one.live = one.live.map(|rows| rows.times(turns));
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

    /// The time of a job with the runs by hand that must be green before it can be. A run that a job of the same workflow starts needs nobody, and its wait ends with the limit of the job that waits.
    fn with_asked(
        &self,
        starters: &Starters<'_>,
        (name, job, scene): (&str, &Yaml, &Scene<'_>),
        row: Row,
    ) -> Row {
        let Some(held) = &self.asked else { return row };
        let mut all: Asked = Vec::new();
        for command in scripts::of_job(job, scene, self.read) {
            let known = held.borrow().get(&command).cloned();
            all.extend(known.unwrap_or_else(|| {
                let found = self.asked(&command);
                held.borrow_mut().insert(command, found.clone());
                found
            }));
        }
        all.sort_by_key(|(.., row)| Reverse(row.minutes));
        let most = all
            .into_iter()
            .find(|(file, ..)| !starters.has_started(file, name, scene));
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
            span.whole.longest()
        });
        rows.reduce(longer).unwrap_or_default()
    }

    /// The runs started by hand that a command needs for the same commit, with the time of all of them.
    fn asked(&self, command: &Command) -> Asked {
        let mut found = Asked::new();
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
                found.push((path.clone(), runs, row));
            }
        }
        found
    }
}

/// The jobs of one run that start a run of another workflow themselves.
struct Starters<'a> {
    reader: &'a Reader<'a>,
    workflow: &'a Workflow<'a>,
    runs: &'a BTreeMap<String, Can>,
    /// The workflow that the host starts, which calls this one or is it.
    top: &'a str,
    /// For each file the jobs of this workflow that start it, and if one of a workflow does that calls this one or is called.
    held: RefCell<BTreeMap<String, (BTreeSet<String>, bool)>>,
}

impl Starters<'_> {
    /// If somebody else than this job, or one that waits for it, starts a run of the file.
    fn has_started(&self, file: &str, name: &str, scene: &Scene<'_>) -> bool {
        let known = self.held.borrow().get(file).cloned();
        let (jobs, is_elsewhere) = known.unwrap_or_else(|| {
            let found = self.of(file, scene);
            self.held
                .borrow_mut()
                .insert(file.to_owned(), found.clone());
            found
        });
        is_elsewhere || jobs.iter().any(|job| job == name || !self.waits(job, name))
    }

    fn of(&self, file: &str, scene: &Scene<'_>) -> (BTreeSet<String>, bool) {
        let files = self.reader.files;
        let Some(text) = files.get(file) else {
            return (BTreeSet::new(), false);
        };
        let starts = |job: &Yaml| {
            let commands = scripts::of_job(job, scene, self.reader.read);
            let mut scripts = commands
                .iter()
                .flat_map(|command| scripts::reached(command, self.reader.read));
            scripts.any(|script| script.starts_runs(file, text))
        };
        let own = self.workflow.jobs.iter();
        let own = own.filter(|(name, _)| self.runs.get(name.as_str()) != Some(&Can::NO));
        let own: BTreeSet<String> = own
            .filter(|(_, job)| starts(job))
            .map(|(name, _)| name.clone())
            .collect();
        let others = github::reached(files, self.top);
        let mut others = others
            .into_iter()
            .chain(files.get(self.top))
            .filter(|other| Some(*other) != files.get(self.workflow.file))
            .filter_map(|other| other.get("jobs")?.as_mapping());
        let is_elsewhere = others.any(|jobs| jobs.values().any(starts));
        (own, is_elsewhere)
    }

    /// If a job starts only when the other one has ended.
    fn waits(&self, job: &str, other: &str) -> bool {
        let mut seen = BTreeSet::from([job.to_owned()]);
        let mut open = vec![job.to_owned()];
        while let Some(job) = open.pop() {
            let text = self.workflow.jobs.iter().find(|(name, _)| **name == job);
            for need in text
                .map(|(_, job)| github::words(job.get("needs")))
                .into_iter()
                .flatten()
            {
                if need == other {
                    return true;
                }
                if seen.insert(need.clone()) {
                    open.push(need);
                }
            }
        }
        false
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
    let mut ends: BTreeMap<&str, Rows> = BTreeMap::new();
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
            let mut way = Rows::default();
            for (_, rows) in needed {
                way.extend(rows.clone());
            }
            if let Some(live) = &span.live {
                let held = all.live.get_or_insert_default();
                held.extend(way.clone().then(live.clone()));
                to_live.insert(name);
                to_live.extend(&waits);
            }
            let way = way.then(span.whole.clone());
            before.insert(name, waits);
            all.whole.extend(way.clone());
            ends.insert(name, way);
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
        *whole = std::mem::take(whole).then(span.whole.longest());
        if to_live.contains(name.as_str()) {
            *live = Some(live.take().unwrap_or_default().then(span.whole.longest()));
        }
    }
    for (whole, live) in groups.into_values() {
        all.whole.add(whole);
        if let (Some(rows), Some(live)) = (&mut all.live, live) {
            rows.add(live);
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

/// The ways through each workflow that a request starts, and through each one with a deploy that a push starts, up to that deploy: the longest one for each job that is the slowest on its way.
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
    let mut found: BTreeMap<(&str, &'static str, String, String), Way> = BTreeMap::new();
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
                    let rows = if kind == PUSH {
                        span.live.unwrap_or_default()
                    } else {
                        span.whole
                    };
                    for row in rows.0.into_values() {
                        let Some(slowest) = row.slowest().cloned() else {
                            continue;
                        };
                        let key = (
                            path.as_str(),
                            kind,
                            slowest.file.clone(),
                            slowest.job.clone(),
                        );
                        if (found.get(&key)).is_some_and(|held| held.minutes >= row.minutes) {
                            continue;
                        }
                        let way = Way {
                            file: path.clone(),
                            start: kind,
                            minutes: row.minutes,
                            slowest,
                            row,
                        };
                        found.insert(key, way);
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
            Limit::Zero => ", because a `timeout-minutes` of 0 is no limit",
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

#[cfg(test)]
mod tests {
    use super::OWN_WAY;

    #[test]
    fn our_own_workflow_gets_the_sum_of_the_limits_in_its_text() -> Result<(), yaml_serde::Error> {
        let text = include_str!("../../text/ci.yml").to_owned();
        let mac = include_str!("../../text/apple.yml").replace("@MAC_PACKAGES@", "");
        let text = text + &mac;
        let text: yaml_serde::Value = yaml_serde::from_str(&text)?;
        let sum = |names: &[&str]| -> Option<u64> {
            let jobs = text.get("jobs")?;
            let limits = names
                .iter()
                .map(|name| jobs.get(*name)?.get("timeout-minutes")?.as_u64());
            limits.sum()
        };
        let on_mac = sum(&["stage", "apple-plan", "apple", "verify"]);
        assert_eq!(on_mac, Some(OWN_WAY));
        assert!(sum(&["stage", "check", "verify"]) <= on_mac);
        Ok(())
    }
}
