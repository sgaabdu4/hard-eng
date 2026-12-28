//! If two runs of one workflow can deploy to the same place at once, or a newer one can stop a deploy in the middle.

use super::expr::{self, Can, Value, Values, World};
use super::github::{self, Calls, Inputs, Run, Scene, Workflow};
use super::{MIXED, PRODUCTION, Start, signs};
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value as Yaml;

/// Words of a place that all changes share.
const SHARED: [&str; 12] = [
    "acceptance",
    "demo",
    "dev",
    "develop",
    "development",
    "integration",
    "qa",
    "sandbox",
    "stage",
    "staging",
    "test",
    "uat",
];
/// Words of a place that each change has for itself.
const OWN: [&str; 11] = [
    "branch",
    "ephemeral",
    "feature",
    "mr",
    "plan",
    "pr",
    "preview",
    "previews",
    "pull",
    "review",
    "reviews",
];
/// Stands in the name of a group for a value that is another one in each run.
const EACH_RUN: &str = "\u{1}";

pub(super) fn is_shared(place: &str) -> bool {
    let words = place.split(|c: char| !c.is_alphabetic());
    let words: Vec<String> = words.map(str::to_lowercase).collect();
    let has = |all: &[&str]| words.iter().any(|word| all.contains(&word.as_str()));
    (has(&SHARED) || has(&PRODUCTION)) && !has(&OWN)
}

/// If a job of a run brings something to its environment, which can also only hold the secrets of a test.
pub(super) fn brings(name: &str, job: &Yaml, scene: &Scene<'_>) -> Can {
    let has = |holder: &Yaml, key: &str, is_sign: fn(&str) -> bool| {
        let text = holder.get(key).and_then(Yaml::as_str);
        text.is_some_and(is_sign)
    };
    let steps = job.get("steps").and_then(Yaml::as_sequence);
    let signed = steps.into_iter().flatten().filter(|step| {
        has(step, "name", signs::is_name)
            || has(step, "run", signs::is_script)
            || has(step, "uses", signs::is_action)
    });
    let own = signed.map(|step| github::step(step, scene)).reduce(Can::or);
    let is_named = signs::is_name(name) || has(job, "name", signs::is_name);
    let holds_secrets = job
        .get("environment")
        .and_then(|it| it.get("deployment")?.as_bool())
        == Some(false);
    match own {
        Some(can) => can,
        None if holds_secrets => Can::NO,
        None if is_named => Can::YES,
        None => Can::HIDDEN,
    }
}

/// What a job does, without when and after what. Two jobs with the same text do the same.
fn work(file: &Yaml, job: &Yaml, inputs: &Inputs) -> String {
    let own = job.as_mapping().into_iter().flatten().filter(|(key, _)| {
        !["if", "needs", "name", "concurrency"].contains(&key.as_str().unwrap_or_default())
    });
    let own: Vec<_> = own.collect();
    let around = ["env", "defaults"].map(|key| file.get(key));
    format!("{own:?} {around:?} {inputs:?}")
}

/// The run as the name of a group sees it.
struct Named<'a>(&'a Scene<'a>);

impl World for Named<'_> {
    fn name(&self, name: &str) -> Values {
        let run = self.0.run;
        let has_own_ref = run.event != "pull_request_target"
            && matches!(
                run.start,
                Start::Request(_) | Start::Closed(_) | Start::Merged(_) | Start::Queue(_)
            );
        let is_each_run = match name.strip_prefix("github.") {
            Some("run_id" | "run_number" | "run_attempt" | "sha" | "event.after") => true,
            Some("event.number" | "event.pull_request.number") => run.is_request(),
            Some("head_ref" | "event.pull_request.head.ref" | "event.pull_request.head.sha") => {
                run.is_request()
            }
            // Of the pushes only that of a tag is a start on purpose.
            Some("ref" | "ref_name") => {
                has_own_ref || (run.event == "push" && *run.start == Start::OnPurpose)
            }
            Some("workflow" | "workflow_ref" | "repository" | "repository_owner") => {
                return expr::text("same");
            }
            _ => false,
        };
        if is_each_run {
            expr::text(EACH_RUN)
        } else {
            self.0.name(name)
        }
    }

    fn call(&self, name: &str) -> Option<Can> {
        self.0.call(name)
    }
}

#[derive(Clone, PartialEq)]
struct Lock {
    group: Values,
    stops: Can,
    /// A later job of the run is outside of the group.
    is_short: bool,
}

fn lock(holder: &Yaml, scene: &Scene<'_>, is_short: bool) -> Option<Lock> {
    let scene = Named(scene);
    let read = |value: &Yaml| github::written(value, &scene);
    let (group, stops) = match holder.get("concurrency")? {
        Yaml::Null => return None,
        Yaml::Mapping(fields) => (
            read(fields.get("group")?),
            fields
                .get("cancel-in-progress")
                .map_or(Can::NO, |it| Can::of(&read(it))),
        ),
        group => (read(group), Can::NO),
    };
    Some(Lock {
        group,
        stops,
        is_short,
    })
}

#[derive(Clone, PartialEq)]
pub(super) struct Place {
    pub(super) job: String,
    pub(super) name: String,
    pub(super) can: Can,
    pub(super) work: String,
    /// One for each level that can have a group: the workflow, the job and what it calls.
    locks: Vec<Option<Lock>>,
}

/// What each called workflow gave in this run.
pub(super) type Held = BTreeMap<(String, String), Vec<Place>>;

pub(super) fn places(
    workflow: &Workflow<'_>,
    text: &Yaml,
    run: &Run<'_>,
    inputs: &Inputs,
    calls: &Calls<'_>,
    (held, above): (&mut Held, &[&str]),
) -> Vec<Place> {
    let runs = workflow.runs(run, inputs);
    let needed: BTreeSet<String> = workflow
        .jobs
        .values()
        .flat_map(|job| github::words(job.get("needs")))
        .collect();
    let down = [above, &[workflow.file]].concat();
    let mut found = Vec::new();
    for (job, body) in &workflow.jobs {
        let can = runs.get(job).copied().unwrap_or(Can::HIDDEN);
        if can == Can::NO {
            continue;
        }
        let scene = Scene::of(run, inputs, body);
        let own = [
            lock(text, &scene, false),
            lock(body, &scene, needed.contains(job)),
        ];
        let own_can = can.and(brings(job, body, &scene));
        let names = github::environment(body)
            .map(|it| github::written(it, &scene))
            .unwrap_or_default();
        let own_can = if names.len() > 1 {
            own_can.and(Can::FREE)
        } else {
            own_can
        };
        for value in names {
            if let Value::Text(name) = value
                && is_shared(&name)
                && own_can != Can::NO
            {
                found.push(Place {
                    job: job.clone(),
                    name,
                    can: own_can,
                    work: work(text, body, inputs),
                    locks: own.to_vec(),
                });
            }
        }
        // The host refuses a workflow that calls itself, also through another one.
        if down.len() <= github::DEEPEST_CALL
            && let Some((called, text, inputs)) = calls.called(body, &scene)
            && !down.contains(&called.file)
        {
            let key = (called.file.to_owned(), format!("{inputs:?}"));
            let all = if let Some(all) = held.get(&key) {
                all.clone()
            } else {
                let all = places(&called, text, run, &inputs, calls, (held, &down));
                held.insert(key, all.clone());
                all
            };
            for inner in all {
                let is_short = needed.contains(job);
                let inner_locks = inner.locks.into_iter().map(|lock| {
                    lock.map(|lock| Lock {
                        is_short: lock.is_short || is_short,
                        ..lock
                    })
                });
                let place = Place {
                    job: job.clone(),
                    name: inner.name,
                    can: can.and(inner.can),
                    work: inner.work,
                    locks: own.iter().cloned().chain(inner_locks).collect(),
                };
                if !found.contains(&place) {
                    found.push(place);
                }
            }
        }
    }
    found
}

/// The groups of one level in all runs that deploy to a place.
#[derive(Default)]
struct Level {
    names: BTreeSet<String>,
    is_missing: bool,
    is_hidden: bool,
    is_short: bool,
}

#[derive(Default)]
struct Seen {
    levels: BTreeMap<usize, Level>,
    is_stopped: bool,
    can_be_stopped: bool,
}

#[derive(Default)]
struct Runs {
    /// The runs that surely can deploy there.
    sure: Seen,
    /// Those and the runs of which the files do not tell it.
    all: Seen,
}

/// What the runs of one workflow do, for each name that the default branch can have.
#[derive(Default)]
pub(super) struct Together(BTreeMap<String, BTreeMap<(String, String), Runs>>);

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Mixed {
    pub(super) rule: &'static str,
    pub(super) job: String,
    pub(super) by: String,
    pub(super) is_sure: bool,
}

impl Together {
    pub(super) fn add(
        &mut self,
        workflow: &Workflow<'_>,
        text: &Yaml,
        run: &Run<'_>,
        let_in: Can,
        calls: &Calls<'_>,
    ) {
        let let_in = if matches!(run.start, Start::Unclear(_)) {
            Can::HIDDEN
        } else {
            let_in
        };
        let world = self.0.entry(run.default.to_owned()).or_default();
        let held = &mut Held::new();
        for place in places(workflow, text, run, &Inputs::new(), calls, (held, &[])) {
            let can = let_in.and(place.can);
            if !can.yes && !can.hidden {
                continue;
            }
            let runs = world.entry((place.job, place.name)).or_default();
            runs.all.add(&place.locks);
            if can.yes {
                runs.sure.add(&place.locks);
            }
        }
    }

    /// Sure is only what holds with each name of the default branch with which the job deploys there.
    pub(super) fn found(&self) -> BTreeSet<Mixed> {
        type Told = BTreeMap<String, Vec<bool>>;
        let mut all: BTreeMap<&(String, String), (usize, Told)> = BTreeMap::new();
        for (key, runs) in self.0.values().flatten() {
            let (worlds, told) = all.entry(key).or_default();
            *worlds += 1;
            for (by, is_sure) in runs.found(&key.1) {
                told.entry(by).or_default().push(is_sure);
            }
        }
        let mut found = BTreeSet::new();
        for ((job, _), (worlds, told)) in all {
            for (by, sure) in told {
                found.insert(Mixed {
                    rule: MIXED,
                    job: job.clone(),
                    by,
                    is_sure: sure.len() == worlds && sure.iter().all(|is_sure| *is_sure),
                });
            }
        }
        found
    }
}

impl Runs {
    fn found(&self, place: &str) -> BTreeMap<String, bool> {
        let mut found = self.all.found(place);
        // One line is enough for what is not known.
        if self.sure.levels.is_empty() {
            found = found.into_iter().take(1).collect();
        }
        found.values_mut().for_each(|is_sure| *is_sure = false);
        if !self.sure.levels.is_empty() {
            for (by, is_sure) in self.sure.found(place) {
                *found.entry(by).or_default() |= is_sure;
            }
        }
        found
    }
}

impl Seen {
    fn add(&mut self, locks: &[Option<Lock>]) {
        for (at, lock) in locks.iter().enumerate() {
            let level = self.levels.entry(at).or_default();
            let Some(lock) = lock else {
                level.is_missing = true;
                continue;
            };
            self.is_stopped |= lock.stops.yes;
            self.can_be_stopped |= lock.stops.hidden;
            level.is_short |= lock.is_short;
            match lock.group.as_slice() {
                [Value::Text(name)] => {
                    level.names.insert(name.clone());
                }
                _ => level.is_hidden = true,
            }
        }
    }

    /// What is wrong, and if that is sure.
    fn found(&self, place: &str) -> BTreeMap<String, bool> {
        let mut found = BTreeMap::new();
        if self.is_stopped || self.can_be_stopped {
            let by = format!("a newer run stops a deploy to `{place}`");
            found.insert(by, self.is_stopped);
        }
        let holds = |level: &&Level| {
            !level.is_missing
                && !level.is_hidden
                && level.names.len() == 1
                && !level.names.iter().any(|name| name.contains(EACH_RUN))
        };
        let whole: Vec<&Level> = self.levels.values().filter(holds).collect();
        if whole.iter().any(|level| !level.is_short) {
            return found;
        }
        let is_sure = whole.is_empty() && !self.levels.values().any(|level| level.is_hidden);
        found.insert(format!("two runs deploy to `{place}` at once"), is_sure);
        found
    }
}
