use crate::version_only::number::Version;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const DAY: u64 = 86_400;
/// In seconds. A release is offered when it is at least this old.
pub const AGE: u64 = crate::packages::RELEASE_AGE_FLOOR;
/// In seconds. A release that is this old and not taken is overdue, and later by as much as the
/// project asks for more than `AGE`.
pub const LATE: u64 = 7 * DAY;

/// What a registry said about one name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Known {
    /// The version that the registry offers when nobody names one.
    pub latest: Option<String>,
    /// Each release that is no pre-release and not withdrawn, with its second in Unix time. None
    /// for a date that is missing or cannot be read.
    pub releases: BTreeMap<String, Option<u64>>,
    /// The versions that the list of known faults was asked for.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub judged: BTreeSet<String>,
    /// The known faults of each version.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub faults: BTreeMap<String, BTreeSet<String>>,
    /// The versions with a fault that can be malware.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub malware: BTreeSet<String>,
    /// The commit that a tag names, for the tags in use and the offered ones.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub commits: BTreeMap<String, String>,
}

/// A release that is still too young, and the day from which it is offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Next {
    pub to: String,
    pub day: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Newest,
    Soon(Next),
    Due {
        to: String,
        since: u64,
        is_late: bool,
        next: Option<Next>,
    },
    /// No waiting: the version in use has faults, and another release has fewer of them.
    Fault {
        to: String,
        faults: BTreeSet<String>,
    },
    /// The version in use has faults, and no newer release is without them.
    NoRepair(BTreeSet<String>),
    NotKnown(String),
}

impl Verdict {
    /// The release that is offered now or soon.
    pub(super) fn release(&self) -> Option<&str> {
        match self {
            Verdict::Soon(Next { to, .. })
            | Verdict::Due { to, .. }
            | Verdict::Fault { to, .. } => Some(to),
            Verdict::Newest | Verdict::NoRepair(_) | Verdict::NotKnown(_) => None,
        }
    }
}

fn first_day(released: u64, age: u64) -> u64 {
    released.saturating_add(age).div_ceil(DAY)
}

/// A release that can take the place of the version in use, with its known faults.
struct Offer<'a> {
    order: Version,
    text: &'a str,
    released: Option<u64>,
    faults: BTreeSet<&'a str>,
    /// In seconds, the age that it needs.
    age: u64,
}

impl Offer<'_> {
    fn is_past(&self, age: u64, today: u64) -> bool {
        self.released
            .is_some_and(|released| first_day(released, age) <= today)
    }

    fn is_old(&self, today: u64) -> bool {
        self.is_past(self.age, today)
    }

    fn next(&self) -> Option<Next> {
        Some(Next {
            to: self.text.to_owned(),
            day: first_day(self.released?, self.age),
        })
    }
}

/// `v1.2.3` of a Git tag and `1.2.3` are one version. A build number behind `+` has no order.
pub(crate) fn order(text: &str) -> Option<Version> {
    let text = text.strip_prefix('v').unwrap_or(text);
    Version::read(text.split_once('+').map_or(text, |(version, _)| version))
}

fn faults_of<'a>(known: &'a Known, version: &str) -> BTreeSet<&'a str> {
    let found = known.faults.get(version).into_iter().flatten();
    found.map(String::as_str).collect()
}

/// The version in use against the releases, on the UTC day of the second `read`. The start of
/// that day counts, so each release that is due is old enough at every hour of it.
pub fn judge(version: &str, known: &Known, barred: &BTreeSet<&str>, read: u64) -> Verdict {
    judge_by(&|_| AGE, version, known, barred, read)
}

/// As `judge`, with the age in seconds that each release needs.
pub(super) fn judge_by(
    age: &dyn Fn(&str) -> u64,
    version: &str,
    known: &Known,
    barred: &BTreeSet<&str>,
    read: u64,
) -> Verdict {
    let today = read / DAY;
    let Some(now) = order(version) else {
        return Verdict::NotKnown(format!("the version {version} cannot be ordered"));
    };
    let Some(latest) = known.latest.as_deref().and_then(order) else {
        return Verdict::NotKnown(
            "the registry names no latest version that can be ordered".into(),
        );
    };
    let own = faults_of(known, version);
    let mut offers: Vec<Offer> = known
        .releases
        .iter()
        .filter(|(text, _)| !barred.contains(text.as_str()))
        .filter_map(|(text, released)| {
            let order = order(text).filter(|one| one.is_release() && *one > now && *one <= latest);
            Some(Offer {
                order: order?,
                text,
                released: released.filter(|released| *released <= read),
                faults: faults_of(known, text),
                age: age(text),
            })
        })
        .filter(|offer| offer.faults.is_subset(&own))
        .collect();
    offers.sort_by(|one, other| one.order.cmp(&other.order));
    let highest = |fits: &dyn Fn(&Offer) -> bool| offers.iter().rfind(|offer| fits(offer));
    let is_dated = |offer: &Offer| offer.released.is_some();
    let is_repair =
        |offer: &Offer| offer.faults.len() < own.len() && known.judged.contains(offer.text);
    let can_wait = known.malware.contains(version);
    if !own.is_empty()
        && let Some(offer) = highest(&|offer| is_repair(offer) && offer.is_old(today))
            .or_else(|| {
                highest(&|offer| is_repair(offer) && offer.is_past(AGE, today) && !can_wait)
            })
            .or_else(|| highest(&|offer| is_repair(offer) && is_dated(offer) && !can_wait))
            .or_else(|| highest(&|offer| is_repair(offer) && !can_wait))
    {
        return Verdict::Fault {
            to: offer.text.to_owned(),
            faults: own.into_iter().map(str::to_owned).collect(),
        };
    }
    let newest = highest(&is_dated);
    if let Some(offer) = highest(&|offer| offer.is_old(today)) {
        let first = offers
            .iter()
            .filter_map(|offer| Some(first_day(offer.released?, offer.age)))
            .min();
        let first = first.unwrap_or_default();
        return Verdict::Due {
            to: offer.text.to_owned(),
            since: first,
            is_late: first.saturating_add((LATE - AGE) / DAY) <= today,
            next: newest
                .filter(|newest| newest.order > offer.order)
                .and_then(Offer::next),
        };
    }
    if let Some(next) = newest.and_then(Offer::next) {
        return Verdict::Soon(next);
    }
    if let Some(offer) = offers.last() {
        return Verdict::NotKnown(format!(
            "the release {} has no date that can be used",
            offer.text
        ));
    }
    if own.is_empty() {
        return Verdict::Newest;
    }
    Verdict::NoRepair(own.into_iter().map(str::to_owned).collect())
}
