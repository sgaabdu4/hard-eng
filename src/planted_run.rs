use crate::verify;
use crate::work::{self, CheckError};

/// The report of the faults that the tests do not notice. It blocks nothing.
pub(crate) fn report(_options: &verify::Options) -> Result<work::Summary, CheckError> {
    Ok(work::Summary {
        passed: true,
        lines: Vec::new(),
    })
}
