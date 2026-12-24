//! If two runs of one workflow can deploy to the same place at once, or a newer one can stop a deploy in the middle.

use super::expr::{self, Can, Value, Values, World};
use super::github::{Calls, Inputs, Run, Scene, Workflow};
use super::{MIXED, PRODUCTION, Start};
use std::collections::{BTreeMap, BTreeSet};
use yaml_serde::Value as Yaml;

/// Words of a place that all changes share.
const SHARED: [&str; 11] = [
    "acceptance",
    "demo",
    "dev",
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
            Some("ref" | "ref_name") => has_own_ref,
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
    let read = |value: &Yaml| super::github::written(value, &scene);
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
    held: &mut Held,
) -> Vec<Place> {
    let runs = workflow.runs(run, inputs);
    let needed: BTreeSet<String> = workflow
        .jobs
        .values()
        .flat_map(|job| super::github::words(job.get("needs")))
        .collect();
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
        let names = super::github::environment(body)
            .map(|it| super::github::written(it, &scene))
            .unwrap_or_default();
        let can = if names.len() > 1 {
            can.and(Can::FREE)
        } else {
            can
        };
        for value in names {
            if let Value::Text(name) = value
                && is_shared(&name)
            {
                found.push(Place {
                    job: job.clone(),
                    name,
                    can,
                    locks: own.to_vec(),
                });
            }
        }
        if let Some((called, text, inputs)) = calls.called(body, &scene) {
            let key = (called.file.to_owned(), format!("{inputs:?}"));
            let all = if let Some(all) = held.get(&key) {
                all.clone()
            } else {
                // The host refuses a workflow that calls itself.
                held.insert(key.clone(), Vec::new());
                let all = places(&called, text, run, &inputs, calls, held);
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
}

/// What the runs of one workflow do, for each name that the default branch can have.
#[derive(Default)]
pub(super) struct Together(BTreeMap<String, BTreeMap<(String, String), Seen>>);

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
        inputs: &Inputs,
        calls: &Calls<'_>,
    ) {
        if matches!(run.start, Start::Unclear(_)) {
            return;
        }
        let world = self.0.entry(run.default.to_owned()).or_default();
        let all = places(workflow, text, run, inputs, calls, &mut Held::new());
        for place in all.into_iter().filter(|place| place.can.yes) {
            let seen = world.entry((place.job, place.name)).or_default();
            for (at, lock) in place.locks.iter().enumerate() {
                let level = seen.levels.entry(at).or_default();
                let Some(lock) = lock else {
                    level.is_missing = true;
                    continue;
                };
                seen.is_stopped |= lock.stops.yes;
                level.is_short |= lock.is_short;
                match lock.group.as_slice() {
                    [Value::Text(name)] => {
                        level.names.insert(name.clone());
                    }
                    _ => level.is_hidden = true,
                }
            }
        }
    }

    /// Only what holds with each name of the default branch.
    pub(super) fn found(&self) -> BTreeSet<Mixed> {
        let mut worlds = self.0.values().map(|world| {
            let found = world
                .iter()
                .flat_map(|((job, place), seen)| seen.found(job, place));
            found.collect::<BTreeSet<Mixed>>()
        });
        let first = worlds.next().unwrap_or_default();
        worlds.fold(first, |all, world| &all & &world)
    }
}

impl Seen {
    fn found(&self, job: &str, place: &str) -> Vec<Mixed> {
        let mut found = Vec::new();
        let mut add = |by: String, is_sure: bool| {
            found.push(Mixed {
                rule: MIXED,
                job: job.to_owned(),
                by,
                is_sure,
            });
        };
        if self.is_stopped {
            add(format!("a newer run stops a deploy to `{place}`"), true);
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
        add(format!("two runs deploy to `{place}` at once"), is_sure);
        found
    }
}
