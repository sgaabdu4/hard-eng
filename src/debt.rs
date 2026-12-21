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

pub fn allowed(first: u64, counted: u64) -> Result<u64, Fault> {
    first
        .checked_mul(STEPS.saturating_sub(counted))
        .map(|tenths| tenths.div_ceil(STEPS))
        .ok_or(Fault::TooLarge)
}
