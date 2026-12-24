use crate::version_only::number::Version;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const DAY: u64 = 86_400;
/// In seconds. A release is offered when it is at least this old.
pub const AGE: u64 = crate::packages::RELEASE_AGE_FLOOR;
/// In seconds. A release that is this old and not taken is overdue.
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
    /// The known faults of each version.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub faults: BTreeMap<String, BTreeSet<String>>,
    /// The versions with a fault that can be malware.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub malware: BTreeSet<String>,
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

/// The version in use against the releases, on the UTC day of the second `read`.
pub fn judge(version: &str, known: &Known, barred: &BTreeSet<&str>, read: u64) -> Verdict {
    let _ = (version, known, barred, read, Version::read, AGE, LATE);
    Verdict::Newest
}
