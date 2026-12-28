//! A note about the checks of the project itself that a change brings. It stops nothing: a person merges each change of a workflow.

use crate::deploy_change::pipelines;
use crate::deploy_start::Project as Pipelines;
use crate::deploy_start::own::{self, Own, Parsed, Place};
use crate::git::{self, Change, GitError};
use crate::plain;
use crate::project;
use crate::work::CheckError;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const WORKFLOWS: &str = ".github/workflows/";
const LISTED: usize = 5;
const ASK: &str = "Take out what check does already, and write in the request why each other one is there and what it caught";

/// If a change of this file can bring a job or a step: a workflow, or a script that one starts.
fn can_reach(root: &Path, path: &str) -> bool {
    path.starts_with(WORKFLOWS)
        || path.rsplit('/').next() == Some("package.json")
        || git::project_text(root, path).is_some_and(|text| own::may_tell(path, &text))
}

fn jobs(
    files: &BTreeSet<String>,
    read: &dyn Fn(&str) -> Option<String>,
    parsed: &mut Parsed,
) -> BTreeMap<Place, Own> {
    let texts: BTreeMap<String, String> = files
        .iter()
        .filter(|path| path.starts_with(WORKFLOWS))
        .filter_map(|path| Some((path.clone(), read(path)?)))
        .collect();
    let settings = read(project::FILE);
    let base = settings.as_deref().and_then(project::named_base);
    let pipelines = Pipelines {
        texts: &texts,
        base_branch: base.as_deref(),
    };
    own::jobs(&pipelines, read, parsed)
}

/// One job with its time, when it is new, and each step that `check` does already.
fn shown((file, job): &Place, time: Option<&str>, repeats: &[&String]) -> String {
    let repeats = repeats.iter().map(|program| {
        if own::is_done_by_another(program) {
            format!("runs `{program}`, whose work check does with its own tool")
        } else {
            format!("runs `{program}`, which check does already")
        }
    });
    let about: Vec<String> = time.map(str::to_owned).into_iter().chain(repeats).collect();
    match about.is_empty() {
        true => format!("{file}#{job}"),
        false => format!("{file}#{job} ({})", about.join("; ")),
    }
}

/// A job that only moved or got another name is no new one, and one old place excuses one new place.
fn added(was: &BTreeMap<Place, Own>, now: &BTreeMap<Place, Own>) -> Vec<String> {
    let mut left: Vec<(&Place, &Own)> = was
        .iter()
        .filter(|(place, old)| now.get(*place).is_none_or(|own| own.body != old.body))
        .collect();
    let mut found = Vec::new();
    for (place, own) in now {
        let old = was.get(place).or_else(|| {
            let at = left.iter().position(|(from, old)| {
                !now.contains_key(*from) && from.1 == place.1 || old.body == own.body
            })?;
            Some(left.remove(at).1)
        });
        match old {
            None => {
                let repeats: Vec<&String> = own.repeats.iter().collect();
                found.push(shown(place, own.time.as_deref(), &repeats));
            }
            Some(old) => {
                let repeats: Vec<&String> = own.repeats.difference(&old.repeats).collect();
                if !repeats.is_empty() {
                    found.push(shown(place, None, &repeats));
                }
            }
        }
    }
    found
}

/// What this change brings. An old check is not told, because that line would come with each check for ever.
pub(crate) fn note(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Option<String>, CheckError> {
    if !changes.iter().any(|change| can_reach(root, &change.path)) {
        return Ok(None);
    }
    let mut parsed = Parsed::default();
    let mut files: BTreeSet<String> = pipelines(root).into_iter().collect();
    let now = jobs(&files, &|path| git::project_text(root, path), &mut parsed);
    if now.is_empty() {
        return Ok(None);
    }
    let changed: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    files.extend(changed.iter().map(|path| (*path).to_owned()));
    let fault: RefCell<Option<GitError>> = RefCell::new(None);
    let kept: RefCell<BTreeMap<String, Option<String>>> = RefCell::new(BTreeMap::new());
    let before = |path: &str| {
        if !changed.contains(path) {
            return git::project_text(root, path);
        }
        if let Some(text) = kept.borrow().get(path) {
            return text.clone();
        }
        let text = match git::file_at(root, base, path) {
            Ok(text) => text.and_then(|text| String::from_utf8(text).ok()),
            Err(why) => {
                fault.borrow_mut().get_or_insert(why);
                None
            }
        };
        kept.borrow_mut().insert(path.to_owned(), text.clone());
        text
    };
    let was = jobs(&files, &before, &mut parsed);
    if let Some(why) = fault.into_inner() {
        return Err(why.into());
    }
    let found = added(&was, &now);
    let all = plain::first_of(&found, LISTED);
    let note = format!("new checks of the project: {all}. {ASK}");
    Ok((!found.is_empty()).then(|| plain::one_line(&note)))
}
