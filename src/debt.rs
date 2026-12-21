use std::collections::BTreeMap;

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
    Estimate {
        base: Ok(inputs.base.clone()),
        kind: inputs.kind,
        rows: inputs
            .cohorts
            .iter()
            .map(|cohort| {
                let now = inputs.counts.get(&cohort.rule).copied().unwrap_or(0);
                (cohort.rule.clone(), numbers(cohort, now))
            })
            .collect(),
    }
}

fn numbers(cohort: &Cohort, now: u64) -> Row {
    let allowed = allowed(cohort.first, cohort.counted.saturating_add(1))?;
    Ok(Numbers {
        first: cohort.first,
        counted: cohort.counted,
        now,
        allowed,
        must_go: now.saturating_sub(allowed),
    })
}
