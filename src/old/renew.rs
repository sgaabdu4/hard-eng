//! The first counts of a request that moves the program to another version.
use super::counted_once_more;
use super::first;
use super::set::Set;
use crate::debt::{self, Cohort};
use crate::jobs;
use std::collections::{BTreeMap, BTreeSet};

/// Faults of the format and of the type settings are repaired in the request itself.
pub(crate) const REPAIRED: [&str; 2] = [jobs::FORMAT, jobs::TYPES];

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
        let is_never = first::never(&self.rule).is_some() || is_repaired(&self.rule);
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

/// The first counts that the present file stands for, when it holds what this version gives, also
/// with one request more. Else none.
pub(crate) fn fitting(judged: &[Judged], present: &[Cohort]) -> Option<Vec<Cohort>> {
    let fits = |is_raised: bool| -> Option<Vec<Cohort>> {
        let of = |rule: &str| present.iter().find(|one| one.rule == rule);
        let mut found = Vec::new();
        for one in judged {
            let held = one.may_be().into_iter().find(|may| {
                let may = may.as_slice();
                let raised = counted_once_more(may);
                of(&one.rule)
                    == if is_raised {
                        raised.first()
                    } else {
                        may.first()
                    }
            })?;
            found.extend(held);
        }
        (found.len() == present.len()).then_some(found)
    };
    fits(false).or_else(|| fits(true))
}
