//! If a change makes the way of a change to live longer than the limit of the project.

use crate::deploy_change::pipelines;
use crate::deploy_start::way::{self, Way};
use crate::deploy_start::{Found, Project, TOO_LONG, line_of};
use crate::git::{self, Change};
use crate::install::pin::is_changed;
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

fn ways(paths: &[String], read: &way::Read<'_>) -> (Vec<Way>, BTreeMap<String, String>) {
    let texts: BTreeMap<String, String> = paths
        .iter()
        .filter_map(|path| Some((path.clone(), read(path)?)))
        .collect();
    let base = read(project::FILE).and_then(|text| project::named_base(&text));
    let project = Project {
        texts: &texts,
        base_branch: base.as_deref(),
    };
    (way::ways(&project, read), texts)
}

/// If the program wrote this workflow and nobody changed it. Another file with its name is the project's own.
fn is_ours(file: &str, texts: &BTreeMap<String, String>) -> bool {
    file == jobs::WORKFLOW && texts.get(file).is_some_and(|text| !is_changed(text))
}

pub(crate) fn weigh(root: &Path, base: &str, changes: &[Change]) -> Result<Weighed, CheckError> {
    let seen = RefCell::new(BTreeMap::<String, Option<String>>::new());
    let now = |path: &str| {
        let known = seen.borrow().get(path).cloned();
        known.unwrap_or_else(|| {
            let text = git::project_text(root, path);
            seen.borrow_mut().insert(path.to_owned(), text.clone());
            text
        })
    };
    let mut paths = pipelines(root);
    let (all, texts) = ways(&paths, &now);
    let wished = now(project::FILE).and_then(|text| project::way_minutes(&text));
    let limit = |way: &Way| match wished {
        wished if is_ours(&way.file, &texts) => wished.unwrap_or(0).max(way::OWN_WAY),
        Some(minutes) => minutes,
        None => way::LIMIT,
    };
    let long: Vec<Way> = all
        .into_iter()
        .filter(|way| way.minutes > limit(way))
        .collect();
    if long.is_empty() {
        return Ok(Weighed::default());
    }
    let changed: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    if !changed.iter().any(|path| seen.borrow().contains_key(*path)) {
        return Ok(Weighed {
            new: Vec::new(),
            old: long.len(),
        });
    }
    let gone = changed.iter().map(|path| (*path).to_owned());
    paths.extend(gone.filter(|path| path.starts_with(".github/workflows/")));
    let fault = RefCell::new(None);
    let older = RefCell::new(BTreeMap::<String, Option<String>>::new());
    let before = |path: &str| {
        if !changed.contains(path) {
            return now(path);
        }
        let known = older.borrow().get(path).cloned();
        known.unwrap_or_else(|| {
            let text = match git::file_at(root, base, path) {
                Ok(text) => text.and_then(|text| String::from_utf8(text).ok()),
                Err(why) => {
                    fault.borrow_mut().get_or_insert(why);
                    None
                }
            };
            older.borrow_mut().insert(path.to_owned(), text.clone());
            text
        })
    };
    let (was, old_texts) = ways(&paths, &before);
    if let Some(why) = fault.into_inner() {
        return Err(why.into());
    }
    let mut weighed = Weighed::default();
    for way in long {
        // A change waits for the slowest of them, whatever file holds it.
        let is_old = was.iter().any(|old| {
            let is_ours = [(way.file.as_str(), &texts), (&old.file, &old_texts)]
                .map(|(file, texts)| is_ours(file, texts));
            (old.file == way.file || is_ours == [false, false])
                && old.start == way.start
                && old.minutes >= way.minutes
        });
        if is_old {
            weighed.old += 1;
            continue;
        }
        let (file, text) = texts
            .get_key_value(&way.slowest.file)
            .map_or((way.file.as_str(), ""), |(file, text)| (file, text));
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
