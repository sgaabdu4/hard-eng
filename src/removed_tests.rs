use crate::report::Outcome;
use crate::work::{self, CheckError};
use std::path::Path;

/// Judges the test cases that the base has and the head has not, as one set.
pub fn judge(_root: &Path, _base: &str, _bun: &work::Tool) -> Result<Outcome, CheckError> {
    Ok(Outcome::Invalid("not built".to_owned()))
}
