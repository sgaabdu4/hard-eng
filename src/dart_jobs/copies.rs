//! A package with no test whose code is an exact copy of another package of the project.

use super::uses::Names;
use super::{Files, is_below, is_dart, is_in, owner, test_owner};
use crate::dart_added::Narrowed;
use crate::git;
use crate::graph;
use std::collections::{BTreeMap, BTreeSet};

type Paths = BTreeSet<String>;

fn has_tests(files: &Files<'_>, packages: &Paths, data: &Paths, dir: &String) -> bool {
    let own = files.listed.iter().filter(|file| !is_in(data, file));
    own.filter_map(|file| test_owner(packages, file))
        .any(|one| one == dir)
}

/// The files below `lib/` of the package, by their place there.
fn code<'a>(files: &Files<'a>, dir: &str) -> BTreeSet<&'a str> {
    let lib = graph::join(dir, "lib");
    let own = files.listed.iter().filter(|file| is_below(&lib, file));
    own.filter_map(|file| file.strip_prefix(&lib)).collect()
}

fn is_same(files: &Files<'_>, copy: &str, other: &str) -> bool {
    let read = |dir: &str, rest: &str| {
        let file = format!("{}{rest}", graph::join(dir, "lib"));
        git::read_project_file(files.root, &file)
    };
    let own = code(files, copy);
    own == code(files, other)
        && own.iter().all(|rest| {
            let bytes = read(copy, rest);
            bytes.is_some() && bytes == read(other, rest)
        })
}

/// Each changed file of such a copy, with the same file of the package whose tests judge it.
pub(super) fn originals(
    files: &Files<'_>,
    packages: &Paths,
    data: &Paths,
    names: &Names,
) -> BTreeMap<String, String> {
    let mut known: BTreeMap<&String, Option<&String>> = BTreeMap::new();
    let mut found = BTreeMap::new();
    for change in files.changes.iter().filter(|change| !change.deleted) {
        let file = &change.path;
        let Some(dir) = owner(packages, file).filter(|_| is_dart(file)) else {
            continue;
        };
        let lib = graph::join(dir, "lib");
        let Some(rest) = file.strip_prefix(&lib).filter(|_| is_below(&lib, file)) else {
            continue;
        };
        let original = known.entry(dir).or_insert_with(|| {
            if has_tests(files, packages, data, dir) {
                return None;
            }
            let others = names.beside(dir).filter_map(|other| packages.get(other));
            let mut tested = others.filter(|other| has_tests(files, packages, data, other));
            tested.find(|other| is_same(files, dir, other))
        });
        if let Some(original) = original {
            found.insert(
                file.clone(),
                format!("{}{rest}", graph::join(original, "lib")),
            );
        }
    }
    found
}

/// The lines of a copy are owed by the original, where they stand at the same number.
pub(super) fn moved(mut owed: Narrowed, originals: &BTreeMap<String, String>) -> Narrowed {
    if originals.is_empty() {
        return owed;
    }
    let mut lines: BTreeMap<(String, u32), (git::AddedLine, bool)> = BTreeMap::new();
    for mut line in std::mem::take(&mut owed.added.lines) {
        let quiet = owed.quiet.get(&line.path);
        let is_quiet = quiet.is_some_and(|quiet| quiet.contains(&line.line));
        if let Some(original) = originals.get(&line.path) {
            line.path.clone_from(original);
        }
        let place = (line.path.clone(), line.line);
        let known = lines.entry(place).or_insert((line, true));
        known.1 &= is_quiet;
    }
    let mut moved = Narrowed {
        added: git::Added::default(),
        quiet: BTreeMap::new(),
    };
    for ((path, number), (line, is_quiet)) in lines {
        if is_quiet {
            moved.quiet.entry(path).or_default().insert(number);
        }
        moved.added.lines.push(line);
    }
    let unknown = owed.added.unknown.into_iter();
    let unknown = unknown.map(|path| originals.get(&path).cloned().unwrap_or(path));
    let unknown: Paths = unknown.collect();
    moved.added.unknown = unknown.into_iter().collect();
    moved
}
