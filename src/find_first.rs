//! The order of the work on a commit: every fault is found, then all are repaired at once. So `check` comes
//! before a model reads, and the review and the look at the screens name each other before a repair.
//! `base` is the word that was typed, for the told commands. `from` is the commit where the diff starts.

use crate::blocked_write;
use crate::git::{self, TreeHasher, shell_word};
use crate::jobs;
use crate::look;
use crate::of_tree::OfTree;
use crate::owed::{self, Line, State};
use crate::settled_review;
use crate::small_change::{is_documents, parts};
use crate::work::CheckError;
use crate::{hook, start};
use std::path::Path;

/// What stands before a new brief: a repair of a finding of `check` makes a review and a look old.
pub(crate) fn unchecked(root: &Path, from: &str, head: &str) -> Result<Option<String>, CheckError> {
    let Some(project) = hook::project_of(root).map_err(CheckError)? else {
        return Ok(None);
    };
    let edits = git::edits_between(&project, from, head)?;
    if is_documents(&edits, &parts(&project, head, &edits)?) {
        return Ok(None);
    }
    let here = Path::new(".").canonicalize().map_err(crate::work::io)?;
    let named = (project != here).then_some(project.as_path());
    let tree = TreeHasher::new(&project).hash()?;
    let found = OfTree::read(&project, &tree, from, named)?;
    // The push hook or the host has judged a pushed commit, and a new worktree of it has no results.
    let is_pushed = git::is_on_a_remote(&project, head)?;
    let is_open = |line: &Line| match &line.state {
        State::Passed => false,
        State::Failed => true,
        State::Owed { .. } => !is_pushed && jobs::host_job(&line.job) == Some(jobs::CHECK_HOST),
    };
    let open: Vec<Line> = found.lines.into_iter().filter(is_open).collect();
    if open.is_empty() {
        return Ok(None);
    }
    let mut commands: Vec<String> = Vec::new();
    let (mut failed, mut missing) = (Vec::new(), Vec::new());
    for line in &open {
        let is_failed = line.state == State::Failed;
        if is_failed { &mut failed } else { &mut missing }.push(line.job.as_str());
        if let Some(command) = owed::command(&line.job, from, named, None) {
            let command = format!("`{command}`");
            if !commands.contains(&command) {
                commands.push(command);
            }
        }
    }
    let told: Vec<String> = [("failed", &failed), ("no stored pass", &missing)]
        .into_iter()
        .filter(|(_, jobs)| !jobs.is_empty())
        .map(|(word, jobs)| format!("{word}: {}", jobs.join(", ")))
        .collect();
    let repair = if failed.is_empty() {
        ""
    } else {
        "repair all findings of these jobs in one commit, "
    };
    Ok(Some(format!(
        "no reader is asked before the checks of this commit passed, because each repair makes the answer old. {}. Next step: {repair}run {}, and then the same command again.",
        told.join("; "),
        commands.join(" and ")
    )))
}

fn step(root: &Path, command: &str, base: &str) -> String {
    let folder = if root == Path::new(".") {
        String::new()
    } else {
        format!(" --root {}", shell_word(root))
    };
    let base = shell_word(Path::new(base));
    format!("`{} {command} --base {base}{folder}`", start::program(root))
}

/// What a review that found points says of the look, before its own next step.
pub(crate) fn look_beside(root: &Path, base: &str, from: &str, head: &str) -> String {
    beside(
        look::is_owed(root, from, head),
        "look at the screens",
        &step(root, "look", base),
    )
}

/// A stored answer stays good when the other one cannot be judged, so that is only told.
fn beside(is_owed: Result<bool, CheckError>, what: &str, step: &str) -> String {
    match is_owed {
        Ok(false) => String::new(),
        Ok(true) => format!(
            "repair nothing yet, because the {what} of this commit can find more: run {step} first, and take its points into the same repair. Then "
        ),
        Err(error) => format!("it is not known if the {what} is still owed ({error}). "),
    }
}

/// Why no next review starts: its points were repaired and no look was ever tried.
pub(crate) fn look_before(
    root: &Path,
    base: &str,
    from: &str,
    head: &str,
) -> Result<Option<String>, CheckError> {
    Ok(look::was_never_tried(root, from, head)?.then(|| {
        format!(
            "the last review round found must-fix points, and the screens of this change still need a look, so its points would need one more round. Next step: run {}, repair what it finds, and then the same command again.",
            step(root, "look", base)
        )
    }))
}

/// What a look that found points says of the review, before its own next step.
pub(crate) fn review_beside(root: &Path, base: &str, from: &str, head: &str) -> String {
    beside(
        settled_review::is_unread(root, base, from, head),
        "review",
        &step(root, "review", base),
    )
}

/// Why no next look starts: its points were repaired and no reviewer was ever asked.
pub(crate) fn review_before(
    root: &Path,
    base: &str,
    from: &str,
    (head, branch): (&str, &str),
) -> Result<Option<String>, CheckError> {
    let is_due = settled_review::is_unread(root, base, from, head)?
        && !blocked_write::is_asked(root, branch, from).map_err(CheckError)?;
    Ok(is_due.then(|| {
        format!(
            "the last look found points, and this change still needs a review, so its points would need one more look. Next step: run {}, repair what the reviewer finds, and then the same command again.",
            step(root, "review", base)
        )
    }))
}
