//! Reads what the counter wrote, and names the questions that a request asks twice and the rows that it asks one by one.

use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// So many rows, one call for each, are a loop.
const LOOP: usize = 3;
/// A longer text is no ID of a row.
const LONGEST_ID: usize = 64;

const LONGEST_NAME: usize = 32;

#[derive(Deserialize)]
#[serde(untagged)]
enum Row {
    Asked {
        n: u64,
        e: u64,
        t: String,
        s: usize,
        a: Vec<String>,
        #[serde(default)]
        w: String,
        #[serde(default)]
        f: Vec<String>,
        #[serde(default)]
        g: Vec<String>,
    },
    Got {
        k: u64,
        v: Vec<String>,
    },
}

struct Call {
    site: usize,
    args: Vec<String>,
    /// The file of the test, for a call with places.
    test: String,
    /// The places on the stack, and those of the first call with the same question.
    frames: Vec<String>,
    first_frames: Vec<String>,
    begins: usize,
    /// When the answer came. `None`: it failed, or it never came.
    ends: Option<usize>,
    rows: Vec<String>,
}

/// What a call asks, from the site of it.
pub(super) struct Kind<'a> {
    pub(super) method: &'a str,
    pub(super) is_read: bool,
    /// The function around it, with its file.
    pub(super) function: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Waste {
    /// The method, and the functions that ask first and again.
    Twice {
        method: String,
        first: String,
        again: String,
    },
    /// The method and its function, and those of the list that gave the rows.
    OneByOne {
        method: String,
        function: String,
        list: String,
        lister: String,
    },
}

/// One place where the tests show the waste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Shown {
    pub(super) first: usize,
    pub(super) again: usize,
    pub(super) calls: usize,
    /// The first argument, which names the table in many stores.
    pub(super) asked: String,
    /// Each test file that shows it.
    pub(super) tests: BTreeSet<String>,
    pub(super) frames: Vec<String>,
    pub(super) first_frames: Vec<String>,
}

type Units = Vec<Vec<Call>>;

/// The calls of each request of one process.
fn units(log: &str) -> Result<Units, String> {
    let mut calls: Vec<(u64, bool, Call)> = Vec::new();
    let mut places: BTreeMap<u64, usize> = BTreeMap::new();
    for (at, line) in log.lines().enumerate() {
        match serde_json::from_str(line).map_err(|error| format!("line {}: {error}", at + 1))? {
            Row::Asked {
                n,
                e,
                t,
                s,
                a,
                w,
                f,
                g,
            } => {
                places.insert(n, calls.len());
                // Such a step starts several requests at one moment.
                let is_mixed = t.ends_with('!');
                let call = Call {
                    site: s,
                    args: a,
                    test: w,
                    frames: f,
                    first_frames: g,
                    begins: at,
                    ends: None,
                    rows: Vec::new(),
                };
                calls.push((e, is_mixed, call));
            }
            Row::Got { k, v } => {
                if let Some((_, _, call)) = places.get(&k).and_then(|at| calls.get_mut(*at)) {
                    call.ends = Some(at);
                    call.rows = v;
                }
            }
        }
    }
    let mut units: BTreeMap<u64, Vec<Call>> = BTreeMap::new();
    for (unit, is_mixed, call) in calls {
        if !is_mixed {
            units.entry(unit).or_default().push(call);
        }
    }
    Ok(units.into_values().collect())
}

/// Asked for nothing, a store answers without a request.
fn asks_nothing(call: &Call) -> bool {
    call.args.iter().any(|arg| {
        matches!(
            arg.rsplit('=').next(),
            Some("[]" | "{}" | "\"{}\"" | "\"[]\"")
        )
    })
}

/// `("orders", ...)`. Empty when the call has one argument, or a long first one.
fn about(call: &Call) -> String {
    let first = call.args.first().map(|arg| arg.trim_start_matches('='));
    match first.filter(|arg| arg.starts_with('"') && arg.len() <= LONGEST_NAME) {
        Some(first) if call.args.len() > 1 => format!("({first}, ...)"),
        _ => String::new(),
    }
}

/// The texts in quotes that can be an ID.
fn ids(args: &[String]) -> BTreeSet<&str> {
    let parts = args
        .iter()
        .flat_map(|arg| arg.split('"').skip(1).step_by(2));
    parts
        .map(|part| part.trim_end_matches('\\'))
        .filter(|part| !part.is_empty() && part.len() <= LONGEST_ID)
        .collect()
}

#[derive(Default)]
pub(super) struct Found {
    waste: BTreeMap<Waste, Shown>,
    /// In how many requests the question came twice, and in how many both places asked.
    times: BTreeMap<Waste, (usize, usize)>,
    /// The places between which another request writes, so the second one must ask.
    needed: BTreeSet<Waste>,
    pub(super) calls: usize,
}

impl Found {
    pub(super) fn read<'a>(
        logs: &[String],
        kind: impl Fn(usize) -> Option<Kind<'a>>,
    ) -> Result<Found, String> {
        let mut found = Found::default();
        let mut units_of_all = Vec::new();
        for log in logs {
            units_of_all.extend(units(log)?);
        }
        for unit in &units_of_all {
            found.calls += unit.len();
            found.repeats(unit, &kind);
            found.loops(unit, &kind);
        }
        for unit in &units_of_all {
            found.count(unit, &kind);
        }
        Ok(found)
    }

    /// Data of a test can make two places ask the same by chance, so they must do it in half of the requests at least.
    pub(super) fn waste(&self) -> impl Iterator<Item = (&Waste, &Shown)> {
        self.waste.iter().filter(|(waste, _)| {
            let times = self.times.get(waste);
            !self.needed.contains(*waste) && times.is_none_or(|(same, both)| same * 2 >= *both)
        })
    }

    pub(super) fn has(&self, waste: &Waste) -> bool {
        self.waste.contains_key(waste)
    }

    fn repeats<'a>(&mut self, unit: &[Call], kind: &impl Fn(usize) -> Option<Kind<'a>>) {
        let mut known: BTreeMap<(&str, &[String]), &Call> = BTreeMap::new();
        // The functions that asked since the last write, and those that asked before it.
        let mut now: BTreeMap<(&str, &[String]), BTreeSet<&'a str>> = BTreeMap::new();
        let mut old: BTreeMap<(&str, &[String]), BTreeSet<&'a str>> = BTreeMap::new();
        let mut hit = BTreeSet::new();
        for call in unit {
            let Some(one) = kind(call.site) else {
                continue;
            };
            if !one.is_read {
                known.clear();
                for (question, functions) in std::mem::take(&mut now) {
                    old.entry(question).or_default().extend(functions);
                }
                continue;
            }
            if asks_nothing(call) {
                continue;
            }
            let question = (one.method, call.args.as_slice());
            let waste = |first: &str| Waste::Twice {
                method: one.method.to_owned(),
                first: first.to_owned(),
                again: one.function.to_owned(),
            };
            now.entry(question).or_default().insert(one.function);
            let before = old.get(&question).into_iter().flatten();
            self.needed.extend(before.map(|first| waste(first)));
            let Some(first) = known.get(&question) else {
                if call.ends.is_some() {
                    known.insert(question, call);
                }
                continue;
            };
            // Two requests at one moment can ask the same, and an answer that failed is asked again.
            if first.ends.is_none_or(|ends| ends > call.begins) || call.ends.is_none() {
                continue;
            }
            let Some(before) = kind(first.site) else {
                continue;
            };
            let waste = waste(before.function);
            hit.insert(waste.clone());
            let shown = Shown {
                first: first.site,
                again: call.site,
                calls: 2,
                asked: about(call),
                tests: BTreeSet::new(),
                frames: call.frames.clone(),
                first_frames: call.first_frames.clone(),
            };
            let shown = self.waste.entry(waste).or_insert(shown);
            shown.tests.insert(call.test.clone());
        }
        for waste in hit {
            self.times.entry(waste).or_default().0 += 1;
        }
    }

    fn count<'a>(&mut self, unit: &[Call], kind: &impl Fn(usize) -> Option<Kind<'a>>) {
        let mut asked: BTreeMap<(&str, &str), usize> = BTreeMap::new();
        let ended = unit.iter().filter(|call| call.ends.is_some());
        let kinds: Vec<Kind<'a>> = ended.filter_map(|call| kind(call.site)).collect();
        for one in &kinds {
            *asked.entry((one.method, one.function)).or_default() += 1;
        }
        let times = |method: &str, function: &str| {
            asked.get(&(method, function)).copied().unwrap_or_default()
        };
        for (waste, (_, both)) in &mut self.times {
            let Waste::Twice {
                method,
                first,
                again,
            } = waste
            else {
                continue;
            };
            let least = if first == again { 2 } else { 1 };
            if times(method, first) >= least && times(method, again) >= least {
                *both += 1;
            }
        }
    }

    /// Calls from one place that each name one row, all of them rows of one list that was read before.
    fn loops<'a>(&mut self, unit: &[Call], kind: &impl Fn(usize) -> Option<Kind<'a>>) {
        let mut places: BTreeMap<usize, Vec<&Call>> = BTreeMap::new();
        for call in unit {
            places.entry(call.site).or_default().push(call);
        }
        for (site, calls) in places {
            let questions: BTreeSet<&[String]> =
                calls.iter().map(|one| one.args.as_slice()).collect();
            if questions.len() < LOOP {
                continue;
            }
            let named: Vec<BTreeSet<&str>> = questions.iter().map(|args| ids(args)).collect();
            let mut uses: BTreeMap<&str, usize> = BTreeMap::new();
            for id in named.iter().flatten() {
                *uses.entry(id).or_default() += 1;
            }
            let begins = calls.first().map_or(0, |one| one.begins);
            let lists = unit.iter().filter(|list| {
                list.rows.len() >= LOOP && list.ends.is_some_and(|ends| ends < begins)
            });
            let count = |list: &Call| {
                let of_list = |ids: &&BTreeSet<&str>| {
                    let own = ids.iter().filter(|id| uses.get(**id) == Some(&1));
                    own.filter(|id| list.rows.iter().any(|row| row == **id))
                        .count()
                        == 1
                };
                named.iter().filter(of_list).count()
            };
            // Of two lists with the same rows, the first one is named.
            let lists = lists.map(|list| (count(list), list)).rev();
            let Some((rows, list)) = lists.max_by_key(|one| one.0) else {
                continue;
            };
            let (Some(one), Some(lister)) = (kind(site), kind(list.site)) else {
                continue;
            };
            if rows < LOOP {
                continue;
            }
            let waste = Waste::OneByOne {
                method: one.method.to_owned(),
                function: one.function.to_owned(),
                list: lister.method.to_owned(),
                lister: lister.function.to_owned(),
            };
            let told = calls.iter().find(|one| !one.test.is_empty());
            let shown = Shown {
                first: list.site,
                again: site,
                calls: rows,
                asked: calls.first().map(|one| about(one)).unwrap_or_default(),
                tests: BTreeSet::new(),
                frames: told.map(|one| one.frames.clone()).unwrap_or_default(),
                first_frames: Vec::new(),
            };
            let shown = self.waste.entry(waste).or_insert(shown);
            shown.tests.extend(told.map(|one| one.test.clone()));
        }
    }
}
