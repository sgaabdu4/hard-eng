//! The first counts of a request that moves the program to another version.
use super::first;
use super::set::Set;
use super::set_aside;
use crate::debt::{self, Cohort};
use crate::jobs;
use std::collections::{BTreeMap, BTreeSet};

/// Faults of the format, of the type settings and of the Dart analyzer are repaired in the request itself.
pub(crate) const REPAIRED: [&str; 3] = [jobs::FORMAT, jobs::TYPES, jobs::ANALYZE];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fate {
    /// The base file allows this many findings.
    Kept,
    /// More than the file allows, so it gets a first count of now.
    Counted,
    /// More than the file allows on the base commit, and no longer in the present files.
    Cleared,
    /// A first count for it is never written here.
    Repair,
    Never,
}

/// One rule on the base commit, judged by the running program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Judged {
    pub(crate) rule: String,
    pub(crate) held: Option<Cohort>,
    pub(crate) now: u64,
    pub(crate) allowed: u64,
    /// The findings in the present files, when a finished run of them is stored.
    pub(crate) present: Option<u64>,
    pub(crate) fate: Fate,
}

impl Judged {
    fn restarted(&self) -> Cohort {
        Cohort {
            rule: self.rule.clone(),
            first: self.now,
            counted: 0,
        }
    }

    pub(crate) fn wanted(&self) -> Option<Cohort> {
        match self.fate {
            Fate::Counted => Some(self.restarted()),
            _ => self.held.clone(),
        }
    }

    /// A repair can come before or after the count was written.
    fn may_be(&self) -> [Option<Cohort>; 2] {
        // Earlier programs wrote findings of the Dart analyzer, and a branch can still hold such an entry.
        let is_written = self.rule.starts_with(jobs::ANALYZE);
        let is_never = first::never(&self.rule).is_some() || is_repaired(&self.rule) && !is_written;
        let other = match self.fate {
            Fate::Cleared if !is_never => Some(self.restarted()),
            _ => self.wanted(),
        };
        [self.wanted(), other]
    }

    /// The findings of this rule that no first count can hold.
    pub(crate) fn beyond(&self) -> u64 {
        let old = self.now.max(self.allowed);
        self.present
            .map_or(0, |present| present.saturating_sub(old))
    }
}

fn is_repaired(rule: &str) -> bool {
    let job = rule.split(' ').next();
    REPAIRED.iter().any(|name| job == Some(name))
}

/// Each rule that the base file or the base commit holds. The counts come from the base commit, so
/// a finding of the request itself is in none of them.
pub(crate) fn judge(
    base: &[Cohort],
    of_base: &Set,
    of_present: Option<&Set>,
) -> Result<Vec<Judged>, String> {
    let held: BTreeMap<&str, &Cohort> = base.iter().map(|one| (one.rule.as_str(), one)).collect();
    let counts = of_base.counts();
    let present = of_present.map(Set::counts);
    let in_present = present.iter().flat_map(BTreeMap::keys);
    let rules: BTreeSet<&str> = held
        .keys()
        .copied()
        .chain(counts.keys().chain(in_present).map(String::as_str))
        .collect();
    let count = |counts: &BTreeMap<String, u64>, rule: &str| counts.get(rule).copied().unwrap_or(0);
    let one = |rule: &str| {
        let held = held.get(rule).copied().cloned();
        let now = count(&counts, rule);
        let present = present.as_ref().map(|counts| count(counts, rule));
        let allowed = match &held {
            Some(one) => debt::allowed(one.first, one.counted).map_err(|_| {
                format!(
                    "the first count of {} is too large to take a tenth of it",
                    crate::plain::one_line(rule)
                )
            })?,
            None => 0,
        };
        let fate = if now <= allowed {
            Fate::Kept
        } else if present.is_some_and(|present| present <= allowed) {
            Fate::Cleared
        } else if first::never(rule).is_some() {
            Fate::Never
        } else if is_repaired(rule) {
            Fate::Repair
        } else {
            Fate::Counted
        };
        Ok(Judged {
            rule: rule.to_owned(),
            held,
            now,
            allowed,
            present,
            fate,
        })
    };
    rules.into_iter().map(one).collect()
}

pub(crate) fn wanted(judged: &[Judged]) -> Vec<Cohort> {
    judged.iter().filter_map(Judged::wanted).collect()
}

fn of_base_file(judged: &[Judged]) -> Vec<Cohort> {
    judged.iter().filter_map(|one| one.held.clone()).collect()
}

/// The entries to write: these, and those set aside whose rule has none of them. So a branch that is released keeps
/// each entry that it has.
pub(crate) fn with_aside(mut cohorts: Vec<Cohort>, aside: &[Cohort]) -> Vec<Cohort> {
    let has_none = |now: &&Cohort| !cohorts.iter().any(|one| one.rule == now.rule);
    let more: Vec<Cohort> = aside.iter().filter(has_none).cloned().collect();
    cohorts.extend(more);
    cohorts.sort_by(|one, two| one.rule.cmp(&two.rule));
    cohorts
}

/// What `pin --write` writes over the present file.
pub(crate) fn to_write(judged: &[Judged], present: &[Cohort]) -> Vec<Cohort> {
    let (_, aside) = set_aside(&of_base_file(judged), present);
    with_aside(wanted(judged), &aside)
}

/// The first counts that the present file stands for, when it holds what this version gives. A
/// release brings counted requests from before and after the move, so each rule has its own number.
pub(crate) fn fitting(judged: &[Judged], present: &[Cohort]) -> Option<Vec<Cohort>> {
    let (present, aside) = set_aside(&of_base_file(judged), present);
    let mut found = Vec::new();
    // An entry that is set aside allows less than each one that this version could give its rule.
    let is_asked = |one: &&Judged| !aside.iter().any(|now| now.rule == one.rule);
    for one in judged.iter().filter(is_asked) {
        let of_now = present.iter().find(|now| now.rule == one.rule);
        let holds = |may: &Cohort| {
            let now = of_now.filter(|now| now.counted >= may.counted)?;
            // The entry of the base file, with or without requests counted on it, is no new count.
            let is_of_base = one
                .held
                .as_ref()
                .is_some_and(|held| now.first == held.first && now.counted >= held.counted);
            // A release can count a rule again after its first requests cleared some.
            let is_restarted = one.fate == Fate::Counted && now.first < may.first && !is_of_base;
            // A request before the release can have brought its first count down, which allows less.
            let is_lowered = one.held.as_ref() == Some(may) && now.first < may.first;
            (now.first == may.first || is_restarted || is_lowered).then(|| Cohort {
                first: now.first,
                ..may.clone()
            })
        };
        let held = one.may_be().into_iter().find_map(|may| match may {
            Some(may) => holds(&may).map(Some),
            None => of_now.is_none().then_some(None),
        })?;
        found.extend(held);
    }
    (found.len() == present.len()).then_some(found)
}
