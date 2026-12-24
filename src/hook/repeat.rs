//! The turn end counts the causes of a failure and asks for the shared assumption of two fixes.

use super::{Failure, Progress, digest};
use crate::approval::now;
use crate::learn::Report;
use crate::learn_store::{self, Book};
use crate::{blocked_write, forms, git};
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::time::Duration;

/// A count that another session holds back longer is skipped, so that a turn end never waits.
const WAIT: Duration = Duration::from_millis(50);

/// The reason of a block: the lines of the check, and the question on a cause that came again.
pub(super) fn reason(progress: &Progress, failure: &Failure) -> String {
    let reason = failure.lines.join("\n");
    match counted(progress, failure) {
        Some(Ok((line, true))) => format!("{line}\n{reason}"),
        Some(Ok((line, false)) | Err(line)) => format!("{reason}\n{line}"),
        None => reason,
    }
}

/// The question and whether it stands first, or what to say of a record that cannot be read.
fn counted(progress: &Progress, failure: &Failure) -> Option<Result<(String, bool), String>> {
    // Only a list of findings tells that a fix failed: `findings <base> <tree> <digest>`.
    let mut words = failure.state.split(' ');
    let (kind, _, tree) = (words.next()?, words.next()?, words.next()?);
    if kind != "findings" || !forms::is_object_id(tree) {
        return None;
    }
    let seen = progress.seen.lock().unwrap_or_else(PoisonError::into_inner);
    let root = seen.0.clone()?;
    drop(seen);
    let project = blocked_write::prefix(&root).ok()?;
    let report = Report {
        lines: &failure.lines,
        project: &project,
        root: &git::shown(&root),
    };
    let found = report.causes(|line| digest(&[line.to_owned()], true));
    if found.is_empty() {
        return None;
    }
    let book = Book::of(&root).ok()??;
    let _lock = book.lock(WAIT)?;
    let mut record = match book.read() {
        Ok(record) => record,
        Err(why) => return Some(Err(why)),
    };
    let (changed, ask) = record.sight(found, &project, tree, now());
    if changed {
        book.save(record).ok()?;
    }
    ask.map(|ask| Ok((ask.line(), ask.times > 2)))
}

/// The commit that the turn end compares with, for a fault that is already on the base branch.
pub(crate) fn base(root: &Path) -> Result<String, String> {
    match super::base_commit(root) {
        Ok(base) => Ok(base.merge_base),
        Err(super::NoBase::NoOrigin) => Err(super::NO_ORIGIN.to_owned()),
        Err(super::NoBase::Because(why)) => Err(why),
    }
}

/// The project folder that a turn end started in `folder` would check.
pub(crate) fn project_folder(folder: &Path) -> Option<PathBuf> {
    super::nearest(&[super::real(folder).ok()?]).ok()
}

/// A pass ends the open counts of the project on this branch.
pub(super) fn passed(root: &Path) {
    let clear = || -> Option<()> {
        learn_store::a_pass_changes(root).then_some(())?;
        let book = Book::of(root).ok()??;
        let _lock = book.lock(WAIT)?;
        let mut record = book.read().ok()?;
        let project = blocked_write::prefix(root).ok()?;
        record.pass(&project).then_some(())?;
        book.save(record).ok()
    };
    clear();
}
