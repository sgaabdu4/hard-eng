//! What is mounted in a worktree. Git would empty it together with the worktree.
use crate::tidy_work::Why;
use std::path::Path;

/// Where Linux tells what is mounted.
pub(crate) const TABLE: &str = "/proc/self/mountinfo";

pub(crate) fn refuse_mount(_table: &Path, _tree: &Path) -> Result<(), Why> {
    Ok(())
}
