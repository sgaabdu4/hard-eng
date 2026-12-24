//! If a request from the work branch into a release branch deploys again to a place that the push of the same commit reached.

use super::expr::{Can, Value};
use super::together::{Mixed, is_shared};
use super::{Branch, Project, REPEATED, Start, WORK, is_production};
use std::collections::{BTreeMap, BTreeSet};

/// A project in which work goes to a branch such as `develop` and a release is a request from it.
#[derive(Clone, Copy)]
pub(super) struct Flow<'a> {
    project: &'a Project<'a>,
    pub(super) work: &'a str,
}

/// One deploy of a job in a run of that flow.
pub(super) struct Goes {
    pub(super) file: String,
    pub(super) job: String,
    pub(super) place: String,
    pub(super) start: Start,
    pub(super) default: String,
    pub(super) can: Can,
    /// Two deploys with the same text bring the same to the place.
    pub(super) work: String,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Asked {
    file: String,
    job: String,
    place: String,
    branch: String,
    work: String,
}

impl<'a> Flow<'a> {
    pub(super) fn of(project: &'a Project<'a>) -> Option<Flow<'a>> {
        let work = project.base_branch.filter(|name| WORK.contains(name))?;
        Some(Flow { project, work })
    }

    pub(super) fn names(&self, named: &BTreeSet<String>) -> BTreeSet<String> {
        let own = [self.work, "main"].map(str::to_owned);
        named.iter().cloned().chain(own).collect()
    }

    pub(super) fn has(&self, start: &Start) -> bool {
        match start {
            Start::Push(branch) => branch == self.work,
            Start::Request(branch) => self.project.branch(branch) == Branch::Release,
            _ => false,
        }
    }

    pub(super) fn found(&self, all: Vec<Goes>) -> Vec<(String, Mixed)> {
        type Worlds = BTreeMap<String, Can>;
        let mut pushes: BTreeMap<(String, String), Worlds> = BTreeMap::new();
        let mut requests: BTreeMap<Asked, Worlds> = BTreeMap::new();
        for one in all {
            let worlds = match one.start {
                Start::Request(branch) => requests
                    .entry(Asked {
                        file: one.file,
                        job: one.job,
                        place: one.place,
                        branch,
                        work: one.work,
                    })
                    .or_default(),
                _ => pushes.entry((one.place, one.work)).or_default(),
            };
            let can = worlds.entry(one.default).or_insert(Can::NO);
            *can = can.or(one.can);
        }
        let worlds = self.project.defaults(&BTreeSet::new());
        let found = requests.into_iter().filter_map(|(ask, asked)| {
            let both = |pushed: &Worlds| -> Option<bool> {
                let both = |world: &String| Some(asked.get(world)?.and(*pushed.get(world)?));
                let cans = worlds.iter().map(both).collect::<Option<Vec<Can>>>()?;
                let is_open = cans.iter().all(|can| can.yes || can.hidden);
                is_open.then(|| cans.iter().all(|can| *can == Can::YES))
            };
            let there = pushes.iter().filter(|((place, _), _)| *place == ask.place);
            let sure =
                there.filter_map(|((_, work), pushed)| Some(both(pushed)? && *work == ask.work));
            let is_sure = sure.reduce(|one, other| one || other)?;
            let by = format!(
                "a request from `{}` into `{}` deploys to `{}` again",
                self.work, ask.branch, ask.place
            );
            let mixed = Mixed {
                rule: REPEATED,
                job: ask.job,
                by,
                is_sure,
            };
            Some((ask.file, mixed))
        });
        found.collect()
    }
}

/// The places before production in the name of an environment, and if it is surely one of them.
pub(super) fn shared(names: &[Value]) -> Vec<(String, Can)> {
    let sure = if names.len() == 1 {
        Can::YES
    } else {
        Can::FREE
    };
    let texts = names.iter().filter_map(|name| match name {
        Value::Text(text) => Some(text),
        _ => None,
    });
    texts
        .filter(|text| is_shared(text) && is_production(&[Value::Text((*text).clone())]) == Can::NO)
        .map(|text| (text.clone(), sure))
        .collect()
}
