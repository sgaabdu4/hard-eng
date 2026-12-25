//! Swift code that a change leaves in the project with nothing that judges it.

use super::{
    Kind, PROJECT, Place, Side, below, is_generated, is_starter, is_swift, places,
    reach::named_paths,
};
use crate::git;
use crate::graph::join;
use crate::report::Location;
use crate::work::{CheckError, Loaded};
use std::collections::{BTreeMap, BTreeSet};

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Compares the folders of the base with those of now. Only a change that takes a file away can lose one.
pub(super) fn lost(
    loaded: &Loaded,
    side: &Side<'_>,
    now: &[Place],
    changed: &[String],
) -> Result<Vec<Location>, CheckError> {
    let gone: BTreeSet<&String> = changed
        .iter()
        .filter(|path| !side.listed.contains(*path))
        .collect();
    let ends = [".swift", "project.pbxproj", "pubspec.yaml"];
    if !gone
        .iter()
        .any(|path| ends.iter().any(|end| path.ends_with(end)))
    {
        return Ok(Vec::new());
    }
    let listed: BTreeSet<String> = loaded.base_files.iter().cloned().collect();
    // One start of Git for all of them.
    let ends = [".swift", "project.pbxproj"];
    let read = listed.iter().map(String::as_str);
    let read: Vec<&str> = read
        .filter(|path| ends.iter().any(|end| path.ends_with(end)))
        .collect();
    let bytes = git::bytes_at(&loaded.root, &loaded.base, &read)?;
    let held: BTreeMap<&str, Vec<u8>> = read.into_iter().zip(bytes).collect();
    let read = |path: &str| held.get(path).cloned();
    let base = Side {
        listed: &listed,
        read: &read,
    };
    let judged: BTreeSet<&String> = now
        .iter()
        .flat_map(|place| place.sources.iter().chain(&place.tests))
        .collect();
    let mut found = Vec::new();
    for old in places(&base, &BTreeSet::new()) {
        let is_there = |one: &Place| {
            one.folder == old.folder
                && std::mem::discriminant(&one.kind) == std::mem::discriminant(&old.kind)
        };
        if now.iter().any(is_there) {
            continue;
        }
        let project = join(&old.folder, PROJECT);
        if matches!(old.kind, Kind::Runner { .. }) && side.listed.contains(&project) {
            let text = side.text(&project);
            let names: BTreeSet<&str> = named_paths(&text).map(name_of).collect();
            let is_elsewhere = |name: &str| side.listed.iter().any(|path| name_of(path) == name);
            let taken = old.sources.iter().filter(|path| gone.contains(path));
            let named = taken.filter(|path| {
                let name = name_of(path);
                names.contains(name) && !is_elsewhere(name)
            });
            found.extend(named.map(|path| Location {
                file: project.clone(),
                line: None,
                rule: Some("swift-file-gone".into()),
                message: Some(format!(
                    "it still names {path}, which this change deletes. Next step: take the file out of the project in Xcode"
                )),
            }));
        }
        let is_empty = !side
            .listed
            .iter()
            .any(|path| below(&old.folder, path).is_some());
        // Where the whole folder went, its code can stand in another one under other names.
        let is_left = |path: &&String| {
            let is_new = !listed.contains(*path);
            is_swift(path)
                && !judged.contains(path)
                && (old.sources.contains(*path)
                    || is_new && (is_empty || below(&old.folder, path).is_some()))
                && !is_generated(side, path)
                && !is_starter(path, &side.text(path), &BTreeSet::new())
        };
        let what = match old.kind {
            Kind::Runner { .. } => "Xcode project",
            Kind::Package { .. } => "manifest or the folder `Tests`",
        };
        found.extend(side.listed.iter().filter(is_left).map(|path| Location {
            file: path.clone(),
            line: None,
            rule: Some("swift-code-with-no-judge".into()),
            message: Some(format!(
                "this change takes away the {what} of {}, so nothing builds or tests this file any more. Next step: keep what builds and tests it, or delete the file too",
                old.name()
            )),
        }));
    }
    Ok(found)
}
