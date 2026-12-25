//! Files of Python that import each other in a circle, and folders of a package that do.

use super::text_of;
use crate::graph::join;
use crate::report::Location;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

/// The files that each file imports.
pub(super) type Edges = BTreeMap<String, BTreeSet<String>>;
/// From one part to another.
type Import = (String, String);
/// The way around, and the two files behind the first step.
type Circle = (Vec<String>, Import);

/// The imports between the parts of each package, and those between files. For each, the files behind it.
type Behind = BTreeMap<Import, Import>;

fn levels(imports: &Edges) -> Vec<Behind> {
    let packages: BTreeSet<&str> = imports
        .keys()
        .filter_map(|file| file.strip_suffix("/__init__.py"))
        .collect();
    let mut files = Behind::new();
    let mut inside: BTreeMap<String, Behind> = BTreeMap::new();
    for (from, to) in imports
        .iter()
        .flat_map(|(from, all)| all.iter().map(move |to| (from, to)))
    {
        let both = from.split('/').zip(to.split('/'));
        let same: Vec<&str> = both
            .take_while(|(one, other)| one == other)
            .map(|(one, _)| one)
            .collect();
        let folder = same.join("/");
        let part = |file: &str| {
            let rest = Path::new(file).strip_prefix(&folder).ok()?;
            let first = rest.components().next()?.as_os_str().to_str()?;
            (first != "__init__.py").then(|| join(&folder, first))
        };
        // The first file of a package gathers what is below it.
        if from == to {
            continue;
        }
        let (Some(one), Some(other)) = (part(from), part(to)) else {
            continue;
        };
        let behind = (from.clone(), to.clone());
        files.insert(behind.clone(), behind.clone());
        if packages.contains(folder.as_str()) {
            let level = inside.entry(folder).or_default();
            level.entry((one, other)).or_insert(behind);
        }
    }
    inside.into_values().chain([files]).collect()
}

/// The shortest way from one part to another.
fn way(level: &Behind, from: &str, to: &str) -> Option<Vec<String>> {
    let mut came: BTreeMap<&str, &str> = BTreeMap::new();
    let mut next = VecDeque::from([from]);
    while let Some(at) = next.pop_front() {
        if at == to {
            let mut found = vec![to.to_owned()];
            let mut at = to;
            while at != from {
                at = came.get(at)?;
                found.push(at.to_owned());
            }
            found.reverse();
            return Some(found);
        }
        for (_, other) in level.keys().filter(|(one, _)| one == at) {
            if other != from && !came.contains_key(other.as_str()) {
                came.insert(other, at);
                next.push_back(other);
            }
        }
    }
    None
}

/// Takes the parts out that no circle can have: nothing imports them, or they import nothing.
fn only_circles(mut level: Behind) -> Behind {
    loop {
        let from: BTreeSet<String> = level.keys().map(|(from, _)| from.clone()).collect();
        let to: BTreeSet<String> = level.keys().map(|(_, to)| to.clone()).collect();
        let before = level.len();
        level.retain(|(one, other), _| to.contains(one) && from.contains(other));
        if level.len() == before {
            return level;
        }
    }
}

/// Each import that is a part of a circle, with the way back.
pub(super) fn circles(imports: &Edges) -> BTreeMap<Import, Circle> {
    let mut found = BTreeMap::new();
    for level in levels(imports).into_iter().map(only_circles) {
        for ((from, to), files) in &level {
            if let Some(back) = way(&level, to, from) {
                let around = [vec![from.clone()], back].concat();
                found
                    .entry((from.clone(), to.clone()))
                    .or_insert((around, files.clone()));
            }
        }
    }
    found
}

/// The line of the import in the file.
fn import_line(root: &Path, from: &str, to: &str) -> Option<u32> {
    let module = to.strip_suffix("/__init__.py").unwrap_or(to);
    let name = Path::new(module).file_stem()?.to_str()?;
    let text = text_of(root, from)?;
    let is_part = |one: char| one.is_alphanumeric() || one == '_';
    let names = |line: &str| line.split(|one| !is_part(one)).any(|word| word == name);
    let lines: Vec<(&str, u32)> = text.lines().map(str::trim_start).zip(1..).collect();
    let is_import = |line: &str| line.starts_with("from ") || line.starts_with("import ");
    let found = lines
        .iter()
        .find(|(line, _)| is_import(line) && names(line));
    found.map(|(_, number)| *number)
}

pub(super) fn new_circles(
    root: &Path,
    now: &Edges,
    base: &Edges,
) -> (Vec<Location>, Vec<Location>) {
    let (is_now, was) = (circles(now), circles(base));
    let is_old_import = |(from, to): &Import| base.get(from).is_some_and(|all| all.contains(to));
    let place = |(around, (from, to)): &Circle| Location {
        file: from.clone(),
        line: import_line(root, from, to),
        rule: Some("import-circle".to_owned()),
        message: Some(format!(
            "these import each other in a circle: {}. Move what both need into a file of its own",
            around.join(" → ")
        )),
    };
    let mut told: BTreeSet<&String> = BTreeSet::new();
    let (mut new, mut old) = (Vec::new(), Vec::new());
    // The import that the change brings closes the circle, so it is told first.
    for is_first in [true, false] {
        for (edge, circle) in &is_now {
            if is_old_import(&circle.1) == is_first || circle.0.iter().any(|one| told.contains(one))
            {
                continue;
            }
            told.extend(&circle.0);
            if was.contains_key(edge) {
                old.push(place(circle));
            } else {
                new.push(place(circle));
            }
        }
    }
    (new, old)
}
