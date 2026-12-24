use super::rule::Known;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// What the last refresh learned, with its time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copy {
    /// The second in Unix time at which the refresh began.
    pub read: u64,
    /// Why the known faults were not read.
    pub no_faults: Option<String>,
    /// By kind and name. An error is the reason why a name is not known.
    pub names: BTreeMap<String, Result<Known, String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stored {
    Copy(Copy),
    None,
    Damaged(String),
}

pub fn save(file: &Path, copy: &Copy) -> Result<(), String> {
    let _ = (file, copy);
    Err("a copy is not stored yet".into())
}

pub fn read(file: &Path) -> Stored {
    let _ = file;
    Stored::None
}
