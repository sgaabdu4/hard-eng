//! A big change lands with a plan: a criteria file that the change adds or edits.

use crate::evals_run;
use crate::git::{self, Edit, TreeHasher};
use crate::install::{self, pin::LOCK};
use crate::old;
use crate::old_tools;
use crate::origin;
use crate::plan_run;
use crate::review_run::written_by_install;
use crate::small_change::{self, small_beside_tests};
use crate::stored_proof;
use crate::version_only::{self, Answer};
use crate::work::{CheckError, Summary};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What an agent does about it.
pub(crate) const NEXT: &str =
    "run `hard-eng read plan`, and commit the criteria file that it describes with the change.";

pub(crate) fn told(why: &str, next: &str) -> String {
    format!(
        "the change is big, because {why}, and no criteria file of it says what it does and how that is proved. Next step: {next}"
    )
}

/// Adds the refusal to a run of the host for a request that is not merged, also when it already failed. The merge
/// button of the host asks only its own runs, so `decide` alone does not stop it.
pub(crate) fn with_refusal(
    mut summary: Summary,
    root: &Path,
    base: &str,
) -> Result<Summary, CheckError> {
    if origin::judges_request(&origin::current()?)
        && let Some(line) = refused_on_host(root, base)?
    {
        summary.passed = false;
        summary.lines.insert(0, line);
    }
    Ok(summary)
}

fn refused_on_host(root: &Path, base: &str) -> Result<Option<String>, CheckError> {
    let head = git::resolve(root, "HEAD")?;
    let Ok(start) = git::merge_base(root, base, &head) else {
        return Ok(None);
    };
    let edits = git::edits_between(root, &start, &head)?;
    let why = missing(root, (&start, &head), edits)?;
    Ok(why.map(|why| format!("plan-missing: {}", told(&why, NEXT))))
}

/// Tells on the machine of the writer what a run of the host would refuse, with the files that are not committed yet.
/// A plan can still come, so nothing stops. With a base that did not land, a plan can stand before it.
pub(crate) fn told_here(root: &Path, base: &str) -> Result<Vec<String>, CheckError> {
    let base = git::resolve(root, base).map(|id| (id, base));
    let Ok((id, asked)) = base else {
        return Ok(Vec::new());
    };
    let Some((start, head)) = before_commit(root, &id)? else {
        return Ok(Vec::new());
    };
    if start == head || !is_landed(root, &start, asked)? {
        return Ok(Vec::new());
    }
    let edits = git::edits_between(root, &start, &head)?;
    let why = missing(root, (&start, &head), edits)?;
    Ok(why
        .map(|why| {
            format!(
                "no plan yet: the change is big, because {why}. The check of the host refuses it without a criteria file. Next step: {NEXT}"
            )
        })
        .into_iter()
        .collect())
}

/// The commit that the base shares with the work, and a commit of the files as they are now.
pub(crate) fn before_commit(
    root: &Path,
    base: &str,
) -> Result<Option<(String, String)>, CheckError> {
    let head = git::resolve(root, "HEAD")?;
    let Ok(start) = git::merge_base(root, base, &head) else {
        return Ok(None);
    };
    let tree = TreeHasher::new(root).hash()?;
    let now = if git::tree_of(root, &head)? == tree {
        head
    } else {
        git::unnamed_commit(root, &tree, Some(&head))?
    };
    Ok(Some((start, now)))
}

fn is_landed(root: &Path, start: &str, asked: &str) -> Result<bool, CheckError> {
    let named = git::file_at(root, start, "hard-eng.json")?
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| crate::project::named_base(&text));
    let mut held: Vec<String> = git::origin_default(root)?
        .into_iter()
        .chain(named)
        .map(|branch| format!("refs/remotes/origin/{branch}"))
        .collect();
    held.extend(asked.starts_with("origin/").then(|| asked.to_owned()));
    let held: Vec<&str> = held.iter().map(String::as_str).collect();
    Ok(git::unreached(root, &[start], &held)?.is_empty())
}

/// What makes the change from `start` to `head` need a plan that it does not have, or none.
/// `edits` are those of the whole repository, because one plan can cover two projects of it.
pub(crate) fn missing(
    root: &Path,
    (start, head): (&str, &str),
    edits: Vec<Edit>,
) -> Result<Option<String>, CheckError> {
    let parts = small_change::parts(root, head, &edits)?;
    if small_beside_tests(&edits, &parts).is_ok() {
        return Ok(None);
    }
    let top = git::repository(root)?;
    let Some(edits) = beside_plans(&top, start, head, edits)? else {
        return Ok(None);
    };
    let place = format!("{}{LOCK}", git::prefix(root)?);
    let is_pinned = |commit| git::file_at(&top, commit, &place).map(|lock| lock.is_some());
    let is_first_version = is_pinned(head)? && !is_pinned(start)?;
    if is_first_version {
        return Ok(None);
    }
    let edits = not_landed(root, start, head, edits)?;
    let edits = not_written(root, &top, (start, head), edits)?;
    let Err(why) = small_beside_tests(&edits, &parts) else {
        return Ok(None);
    };
    let moves = version_only::between(root, edits, start, head)?;
    Ok((!matches!(moves, Answer::Yes(_))).then_some(why))
}

/// The edits beside those of landed criteria files and of the results of evals, or none for a change with a
/// criteria file of its own. White space alone makes no plan.
fn beside_plans(
    top: &Path,
    start: &str,
    head: &str,
    edits: Vec<Edit>,
) -> Result<Option<Vec<Edit>>, CheckError> {
    let names: Vec<String> = edits
        .iter()
        .filter(|edit| edit.path.ends_with(".json"))
        .filter_map(|edit| git::name_of(&edit.path))
        .collect();
    let read = |commit| -> Result<BTreeMap<String, Vec<u8>>, CheckError> {
        let texts = git::texts_at(top, commit, &names)?;
        let is_plan = |(name, body): &(String, Vec<u8>)| stored_proof::is_criteria(name, body);
        Ok(texts.into_iter().filter(is_plan).collect())
    };
    let (before, after) = (read(start)?, read(head)?);
    let is_new = |(name, body): (&String, &Vec<u8>)| {
        let same = |before: &Vec<u8>| stored_proof::says_the_same(before, body);
        !before.get(name).is_some_and(same)
    };
    if after.iter().any(is_new) {
        return Ok(None);
    }
    let is_left_out = |edit: &Edit| {
        let is_plan = git::name_of(&edit.path)
            .is_some_and(|name| before.contains_key(&name) || after.contains_key(&name));
        is_plan || evals_run::is_record(&edit.path)
    };
    Ok(Some(
        edits
            .into_iter()
            .filter(|edit| !is_left_out(edit))
            .collect(),
    ))
}

/// The edits beside those that landed on another branch, which had a request of their own.
/// A file that differs from what landed counts with the lines that differ from it.
fn not_landed(
    root: &Path,
    start: &str,
    head: &str,
    mut edits: Vec<Edit>,
) -> Result<Vec<Edit>, CheckError> {
    for landed in plan_run::landed_elsewhere(root, start, head)? {
        let changed: BTreeSet<String> = edits.into_iter().map(|edit| edit.path).collect();
        edits = git::edits_between(root, &landed, head)?;
        edits.retain(|edit| changed.contains(&edit.path));
    }
    Ok(edits)
}

/// The edits beside those that a new version of this program writes, an exact removal of old tools too.
fn not_written(
    root: &Path,
    top: &Path,
    commits: (&str, &str),
    mut edits: Vec<Edit>,
) -> Result<Vec<Edit>, CheckError> {
    let folder = git::prefix(root)?;
    let written = written_by_install(top, root, commits)?;
    let removal = old_tools::exact(root, commits, &edits)?;
    let removed = removal.map(|removal| removal.paths()).unwrap_or_default();
    edits.retain(|edit| {
        let name = edit.path.strip_prefix(&folder);
        let is_own = |name: &str| name == old::FILE || install::pin::FILES.contains(&name);
        let is_written = written.contains(&edit.path) || removed.contains(&edit.path);
        !is_written && !name.is_some_and(is_own)
    });
    Ok(edits)
}
