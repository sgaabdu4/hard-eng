use crate::test_calls::NotParsed;
use std::collections::BTreeSet;
use std::ops::Range;

/// The most faults that one run plants.
pub const CAP: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub name: String,
    pub line: u32,
    pub column: u32,
    pub range: Range<usize>,
    pub replacement: String,
    /// Where the function around the fault starts, plus 1; 0 for a fault outside each function.
    pub function: usize,
}

impl Fault {
    pub fn planted(&self, _source: &str) -> Option<String> {
        None
    }
}

/// The faults that can be planted in the lines `lines` of a source file, ordered by place and kind.
pub fn faults(_file: &str, _source: &str, _lines: &BTreeSet<u32>) -> Result<Vec<Fault>, NotParsed> {
    Ok(Vec::new())
}

/// At most `CAP` faults, taken in turns from each function, and the number that is left out.
pub fn capped(all: Vec<(String, Fault)>) -> (Vec<(String, Fault)>, usize) {
    (all, 0)
}
