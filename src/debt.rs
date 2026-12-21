use std::collections::{BTreeMap, BTreeSet};

const STEPS: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ordinary,
    ClassB,
    ClassA,
    Small,
    VersionOnly,
    Hotfix,
}

impl Kind {
    pub fn owes(self) -> bool {
        match self {
            Kind::Ordinary | Kind::ClassB | Kind::ClassA => true,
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
    EmptyBase,
    EmptyRule,
    NoCohort { now: u64 },
    TwoCohorts,
    FirstZero,
    NoCount,
    AboveFirst { first: u64, now: u64 },
    TooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cohort {
    pub rule: String,
    pub first: u64,
    pub counted: u64,
}

/// `counts` holds only findings that may be old, counted on the merge result where the caller has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inputs {
    pub base: String,
    pub kind: Kind,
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

/// Where `kind` owes nothing, each row says what the next pull request that owes must clear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Estimate {
    pub base: Result<String, Fault>,
    pub kind: Kind,
    pub rows: BTreeMap<String, Row>,
}

pub fn allowed(first: u64, counted: u64) -> Result<u64, Fault> {
    first
        .checked_mul(STEPS.saturating_sub(counted))
        .map(|tenths| tenths.div_ceil(STEPS))
        .ok_or(Fault::TooLarge)
}

pub fn estimate(inputs: &Inputs) -> Estimate {
    let mut cohorts: BTreeMap<&str, Vec<&Cohort>> = BTreeMap::new();
    for cohort in &inputs.cohorts {
        cohorts.entry(&cohort.rule).or_default().push(cohort);
    }
    let rules: BTreeSet<&str> = cohorts
        .keys()
        .copied()
        .chain(inputs.counts.keys().map(String::as_str))
        .collect();
    Estimate {
        base: if inputs.base.is_empty() {
            Err(Fault::EmptyBase)
        } else {
            Ok(inputs.base.clone())
        },
        kind: inputs.kind,
        rows: rules
            .into_iter()
            .filter_map(|rule| {
                let held = cohorts.get(rule).map_or(&[][..], Vec::as_slice);
                let now = inputs.counts.get(rule).copied();
                Some((rule.to_owned(), row(rule, held, now)?))
            })
            .collect(),
    }
}

fn row(rule: &str, cohorts: &[&Cohort], now: Option<u64>) -> Option<Row> {
    if rule.is_empty() {
        return Some(Err(Fault::EmptyRule));
    }
    match (cohorts, now) {
        ([], None | Some(0)) => None,
        ([], Some(now)) => Some(Err(Fault::NoCohort { now })),
        ([cohort], now) => Some(numbers(cohort, now)),
        (_, _) => Some(Err(Fault::TwoCohorts)),
    }
}

fn numbers(cohort: &Cohort, now: Option<u64>) -> Row {
    let first = cohort.first;
    if first == 0 {
        return Err(Fault::FirstZero);
    }
    let now = now.ok_or(Fault::NoCount)?;
    if now > first {
        return Err(Fault::AboveFirst { first, now });
    }
    let allowed = allowed(first, cohort.counted.saturating_add(1))?;
    Ok(Numbers {
        first,
        counted: cohort.counted,
        now,
        allowed,
        must_go: now.saturating_sub(allowed),
    })
}
