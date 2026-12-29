//! The files that belong to `install` in a project with a lock file. A changed one can switch
//! each check off, so a change of them is compared with what `install` writes.

use crate::git::{self, Change};
use crate::install::pin::{self, FILES, LOCK, PROGRAM};
use crate::install::{self, gitlab};
use crate::jobs::WORKFLOW;
use crate::work::{CheckError, Summary};
use std::path::Path;

/// What install writes from other files of the project, and the file that has to take it in.
const HOSTED: [&str; 4] = [WORKFLOW, gitlab::PIPELINE, gitlab::SCRIPT, gitlab::TOP];

pub(crate) const RULE: &str = "pinned-program-files";

pub(crate) fn is_one(path: &str) -> bool {
    FILES.contains(&path)
}

/// Whether the change holds one of these files, or one that the workflow is written from.
pub(crate) fn reads(root: &Path, changes: &[Change]) -> bool {
    changes.iter().any(|change| is_one(&change.path)) || is_behind(root, changes)
}

fn is_behind(root: &Path, changes: &[Change]) -> bool {
    changes.iter().any(|change| pin::is_input(&change.path)) && pin::has_workflow(root)
}

/// What a first push is refused for: nothing stands before it, so a workflow without its checks, or an agent without
/// the hooks, would be the base of each later request.
pub(crate) fn of_first_push(root: &Path) -> Result<Vec<String>, CheckError> {
    if !root.join(LOCK).is_file() {
        return Ok(Vec::new());
    }
    let mut found = pin::strange(root);
    if found.iter().all(|(name, _)| name != PROGRAM)
        && let Some(why) = pin::without_execute_bit(root)?
    {
        found.push((PROGRAM.to_owned(), why));
    }
    let agents = install::changed_by_install(root).into_iter();
    found.extend(agents.map(|name| {
        let why = "the rules or hooks of Hard Eng for agents are not in it as install writes them";
        (name.to_owned(), why.to_owned())
    }));
    Ok(found
        .into_iter()
        .map(|(file, why)| {
            format!(
                "{file}: {RULE}: {why}. Next step: run hard-eng install and commit what it writes"
            )
        })
        .collect())
}

pub(crate) fn with_first_push(
    mut summary: Summary,
    root: &Path,
    base: &str,
) -> Result<Summary, CheckError> {
    if base == git::EMPTY_TREE {
        let found = of_first_push(root)?;
        if !found.is_empty() {
            summary.passed = false;
            // The jobs alone passed, so no line may read as the pass of the whole.
            for line in &mut summary.lines {
                if let Some(rest) = line.strip_prefix("hard-eng check: pass") {
                    *line = format!("hard-eng check: ran{rest}");
                }
            }
            summary.lines.splice(0..0, found);
        }
    }
    Ok(summary)
}

/// The changed files that are not as `install` of this program writes them, each with the reason.
/// A new lock file asks for all of them.
pub(crate) fn strange(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Vec<(String, String)>, CheckError> {
    let is_changed = |name: &str| changes.iter().any(|change| change.path == name);
    // A run over a whole commit judges the project, and not the version that it names.
    let is_behind = is_behind(root, changes);
    if base == git::EMPTY_TREE || !is_behind && !FILES.into_iter().any(is_changed) {
        return Ok(Vec::new());
    }
    let mut found = pin::strange(root);
    if is_behind
        && let Some((name, why)) = pin::unwritable(root)
        && found.iter().all(|(told, _)| told != name)
    {
        found.push((name.to_owned(), why));
    }
    let is_written = |name: &str| HOSTED.contains(&name);
    found.retain(|(name, _)| is_changed(LOCK) || is_changed(name) || is_behind && is_written(name));
    // With them the project stops to look like one on GitLab, and nothing else misses its jobs.
    let is_gone = |change: &Change| change.deleted && change.path == gitlab::PIPELINE;
    if changes.iter().any(is_gone)
        && root.join(LOCK).is_file()
        && !pin::has_workflow(root)
        && found.iter().all(|(name, _)| name != gitlab::PIPELINE)
    {
        found.push((
            gitlab::PIPELINE.to_owned(),
            "it is not there, and no other file starts the jobs of Hard Eng".to_owned(),
        ));
    }
    let is_told = found.iter().any(|(name, _)| name == PROGRAM);
    if !is_told
        && is_changed(PROGRAM)
        && let Some(why) = pin::without_execute_bit(root)?
    {
        found.push((PROGRAM.to_owned(), why));
    }
    Ok(found)
}
