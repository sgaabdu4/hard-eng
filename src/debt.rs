const STEPS: u64 = 10;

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
