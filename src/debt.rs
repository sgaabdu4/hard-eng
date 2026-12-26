use std::collections::{BTreeMap, BTreeSet};

const STEPS: u64 = 10;
/// Rules that judge only the lines of a change: a page can hold hundreds of old findings of these.
const OWE_NOTHING: [&str; 1] = ["own-rules ui-screen-styling"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ordinary,
    Small,
    VersionOnly,
    Hotfix,
}

impl Kind {
    pub fn owes(self) -> bool {
        match self {
            Kind::Ordinary => true,
            Kind::Small | Kind::VersionOnly | Kind::Hotfix => false,
        }
    }

    pub fn counted_after(self, counted: u64) -> u64 {
        if self.owes() {
            counted.saturating_add(1)
        } else {
            counted
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    NoCohort { now: u64 },
    AboveFirst { first: u64, now: u64 },
    TooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cohort {
    pub rule: String,
    pub first: u64,
    pub counted: u64,
}

impl Cohort {
    pub fn owes(&self) -> bool {
        !OWE_NOTHING.contains(&self.rule.as_str())
    }

    pub fn allowed_after(&self, counted: u64) -> Result<u64, Fault> {
        if self.owes() {
            allowed(self.first, counted)
        } else {
            Ok(self.first)
        }
    }
}

/// `counts` holds only findings that may be old, counted on the merge result where the caller has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inputs {
    pub cohorts: Vec<Cohort>,
    pub counts: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Numbers {
    pub first: u64,
    pub counted: u64,
    pub now: u64,
    pub allowed: u64,
    pub must_go: u64,
}

pub type Row = Result<Numbers, Fault>;

/// For a kind that owes nothing, each row says what the next pull request that owes must clear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Estimate {
    pub rows: BTreeMap<String, Row>,
}

pub fn allowed(first: u64, counted: u64) -> Result<u64, Fault> {
    first
        .checked_mul(STEPS.saturating_sub(counted))
        .map(|tenths| tenths.div_ceil(STEPS))
        .ok_or(Fault::TooLarge)
}

pub fn estimate(inputs: &Inputs) -> Estimate {
    let cohorts: BTreeMap<&str, &Cohort> = inputs
        .cohorts
        .iter()
        .map(|cohort| (cohort.rule.as_str(), cohort))
        .collect();
    let rules: BTreeSet<&str> = cohorts
        .keys()
        .copied()
        .chain(inputs.counts.keys().map(String::as_str))
        .collect();
    Estimate {
        rows: rules
            .into_iter()
            .filter_map(|rule| {
                let now = inputs.counts.get(rule).copied().unwrap_or(0);
                Some((rule.to_owned(), row(cohorts.get(rule).copied(), now)?))
            })
            .collect(),
    }
}

fn row(cohort: Option<&Cohort>, now: u64) -> Option<Row> {
    match cohort {
        None if now == 0 => None,
        None => Some(Err(Fault::NoCohort { now })),
        Some(cohort) => Some(numbers(cohort, now)),
    }
}

fn numbers(cohort: &Cohort, now: u64) -> Row {
    let first = cohort.first;
    if now > first {
        return Err(Fault::AboveFirst { first, now });
    }
    let allowed = cohort.allowed_after(cohort.counted.saturating_add(1))?;
    Ok(Numbers {
        first,
        counted: cohort.counted,
        now,
        allowed,
        must_go: now.saturating_sub(allowed),
    })
}
