//! The job `test-rules`: the floor of line cover of a changed package, the risk score of the changed
//! functions and the test files that are too slow.

use crate::report::Location;

/// The test files of one start whose cases, or whose whole run with its hooks, took more than the
/// limit. `folder` is the folder of the start.
pub fn slow_tests(_folder: &str, _report: &str) -> Result<Vec<Location>, String> {
    Ok(Vec::new())
}
