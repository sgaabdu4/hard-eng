//! Swift code that a change leaves in the project with nothing that judges it.

use super::{Kind, PROJECT, Place, Side, is_generated, is_starter, is_swift, places};
use crate::git;
use crate::graph::join;
use crate::report::Location;
use crate::work::{CheckError, Loaded};
use std::collections::BTreeSet;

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
    let read = |path: &str| git::file_at(&loaded.root, &loaded.base, path).ok()?;
    let listed = loaded.base_files.iter().cloned().collect();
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
            let taken = old.sources.iter().filter(|path| gone.contains(path));
            let named = taken.filter(|path| text.contains(name_of(path)));
            found.extend(named.map(|path| Location {
                file: project.clone(),
                line: None,
                rule: Some("swift-file-gone".into()),
                message: Some(format!(
                    "it still names {path}, which this change deletes. Next step: take the file out of the project in Xcode"
                )),
            }));
        }
        let is_left = |path: &&String| {
            let is_moved = changed.contains(path)
                && old.sources.iter().any(|one| name_of(one) == name_of(path));
            is_swift(path)
                && !judged.contains(path)
                && (old.sources.contains(*path) || is_moved)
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
