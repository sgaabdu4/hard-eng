//! If a change makes the way of a change to live longer than the limit of the project, or lets a workflow push where the host refuses it.

use crate::deploy_change::pipelines;
use crate::deploy_start::way::{self, Way};
use crate::deploy_start::{Found, PUSHES, Project, TOO_LONG, branch_push, line_of};
use crate::git::{self, Change};
use crate::jobs;
use crate::project;
use crate::work::CheckError;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
pub(crate) struct Weighed {
    pub(crate) new: Vec<Found>,
    pub(crate) old: usize,
}

type Texts = BTreeMap<String, String>;

/// What `judge` finds now, with the texts of the pipelines, and what it found before the change when it reads a changed file.
struct Both<T> {
    now: T,
    texts: Texts,
    before: Option<T>,
}

fn both<T>(
    root: &Path,
    base: &str,
    changes: &[Change],
    judge: impl Fn(&Project<'_>, &way::Read<'_>) -> T,
    is_empty: impl Fn(&T) -> bool,
) -> Result<Both<T>, CheckError> {
    let judged = |paths: &[String], read: &way::Read<'_>| {
        let texts: Texts = paths
            .iter()
            .filter_map(|path| Some((path.clone(), read(path)?)))
            .collect();
        let base = read(project::FILE).and_then(|text| project::named_base(&text));
        let project = Project {
            texts: &texts,
            base_branch: base.as_deref(),
        };
        (judge(&project, read), texts)
    };
    let seen = RefCell::new(BTreeSet::new());
    let read_now = |path: &str| {
        seen.borrow_mut().insert(path.to_owned());
        git::project_text(root, path)
    };
    let mut paths = pipelines(root);
    let (now, texts) = judged(&paths, &read_now);
    let changed: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    if is_empty(&now) || !changed.iter().any(|path| seen.borrow().contains(*path)) {
        return Ok(Both {
            now,
            texts,
            before: None,
        });
    }
    let gone = changed.iter().map(|path| (*path).to_owned());
    paths.extend(gone.filter(|path| path.starts_with(".github/workflows/")));
    let fault = RefCell::new(None);
    let read_before = |path: &str| {
        if !changed.contains(path) {
            return git::project_text(root, path);
        }
        match git::file_at(root, base, path) {
            Ok(text) => text.and_then(|text| String::from_utf8(text).ok()),
            Err(why) => {
                fault.borrow_mut().get_or_insert(why);
                None
            }
        }
    };
    let (before, _) = judged(&paths, &read_before);
    if let Some(why) = fault.into_inner() {
        return Err(why.into());
    }
    Ok(Both {
        now,
        texts,
        before: Some(before),
    })
}

/// The commands of the change that write a branch which only a pull request may change.
pub(crate) fn pushes(root: &Path, base: &str, changes: &[Change]) -> Result<Weighed, CheckError> {
    let both = both(root, base, changes, branch_push::pushes, BTreeSet::is_empty)?;
    let mut weighed = Weighed::default();
    for push in both.now {
        let is_old = both.before.as_ref().is_none_or(|before| {
            before.iter().any(|old| {
                let is_same = old.file == push.file || !both.texts.contains_key(&old.file);
                is_same && (&old.job, &old.branch) == (&push.job, &push.branch)
            })
        });
        if is_old {
            weighed.old += 1;
            continue;
        }
        let text = both.texts.get(&push.file).map_or("", String::as_str);
        weighed.new.push(Found {
            line: line_of(text, &push.job, &push.file),
            by: format!(
                "`{}` writes to `{}`, which only a pull request may change",
                push.by, push.branch
            ),
            file: push.file,
            job: push.job,
            rule: PUSHES,
        });
    }
    Ok(weighed)
}

pub(crate) fn weigh(root: &Path, base: &str, changes: &[Change]) -> Result<Weighed, CheckError> {
    let settings = git::project_text(root, project::FILE);
    let wished = settings.and_then(|text| project::way_minutes(&text));
    let limit = |way: &Way| match wished {
        // Nobody edits this file by hand.
        wished if way.file == jobs::WORKFLOW => wished.unwrap_or(0).max(way::OWN_WAY),
        Some(minutes) => minutes,
        None => way::LIMIT,
    };
    let is_long = |way: &Way| way.minutes > limit(way);
    let both = both(root, base, changes, way::ways, |all| {
        !all.iter().any(is_long)
    })?;
    let mut weighed = Weighed::default();
    for way in both.now.into_iter().filter(is_long) {
        let is_old = both.before.as_ref().is_none_or(|before| {
            before.iter().any(|old| {
                let is_same = old.file == way.file || !both.texts.contains_key(&old.file);
                is_same && old.start == way.start && old.minutes >= way.minutes
            })
        });
        if is_old {
            weighed.old += 1;
            continue;
        }
        let slowest = both.texts.get_key_value(&way.slowest.file);
        let (file, text) = slowest.map_or((way.file.as_str(), ""), |(file, text)| (file, text));
        weighed.new.push(Found {
            file: file.to_owned(),
            line: line_of(text, &way.slowest.job, file),
            by: way.told(limit(&way)),
            job: way.slowest.job.clone(),
            rule: TOO_LONG,
        });
    }
    Ok(weighed)
}
