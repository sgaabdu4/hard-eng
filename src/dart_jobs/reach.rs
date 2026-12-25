//! The tests that a change can reach by the imports of the Dart files.

use super::uses::Names;
use super::{Files, is_dart, owner};
use crate::git;
use crate::graph;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Flutter runs the nearest one around each test, with no import.
const CONFIG: &str = "flutter_test_config.dart";
/// A test that uses one of these can read a source file with no import.
const READERS: [&str; 3] = ["dart:io", "dart:isolate", "dart:mirrors"];
/// Packages that start no program and read no file of the project. A test that names another one can do both.
const QUIET: [&str; 38] = [
    "async",
    "bloc",
    "bloc_test",
    "checks",
    "clock",
    "collection",
    "crypto",
    "dio",
    "equatable",
    "fake_async",
    "flutter",
    "flutter_bloc",
    "flutter_hooks",
    "flutter_localizations",
    "flutter_riverpod",
    "flutter_test",
    "fpdart",
    "freezed_annotation",
    "get_it",
    "go_router",
    "hooks_riverpod",
    "http",
    "intl",
    "json_annotation",
    "matcher",
    "meta",
    "mockito",
    "mocktail",
    "path",
    "plugin_platform_interface",
    "provider",
    "riverpod",
    "riverpod_annotation",
    "rxdart",
    "shared_preferences",
    "test",
    "test_api",
    "uuid",
];
/// A file of `lib/` that names one of these helps tests.
const TESTERS: [&str; 3] = ["package:flutter_test/", "package:matcher/", "package:test"];

/// They make a part of the built app that each test loads.
const HOOKS: [&str; 2] = ["hook/build.dart", "hook/link.dart"];

/// The imports of all files that the tests load.
#[derive(Default)]
struct Loaded {
    ids: BTreeMap<String, usize>,
    /// Who names each file.
    users: Vec<Vec<usize>>,
    /// The files that make each test run that loads them.
    causes: BTreeSet<usize>,
}

impl Loaded {
    fn id(&mut self, file: &str, pending: &mut Vec<String>) -> usize {
        if let Some(id) = self.ids.get(file) {
            return *id;
        }
        let id = self.users.len();
        self.users.push(Vec::new());
        self.ids.insert(file.to_owned(), id);
        pending.push(file.to_owned());
        id
    }

    /// All files from which a cause is reached.
    fn moved(&self) -> BTreeSet<usize> {
        let mut found = self.causes.clone();
        let mut pending: Vec<usize> = found.iter().copied().collect();
        while let Some(id) = pending.pop() {
            for user in self.users.get(id).into_iter().flatten() {
                if found.insert(*user) {
                    pending.push(*user);
                }
            }
        }
        found
    }
}

struct Reader<'a> {
    root: &'a Path,
    packages: &'a BTreeSet<String>,
    folders: BTreeMap<String, String>,
    names: &'a Names,
    /// Whether a test that can read any file counts as one with unknown links.
    is_wary: bool,
}

impl Reader<'_> {
    fn is_in_lib(&self, file: &str) -> bool {
        owner(self.packages, file)
            .and_then(|dir| file.strip_prefix(dir.as_str()))
            .is_some_and(|rest| rest.trim_start_matches('/').starts_with("lib/"))
    }

    /// The project files that a file names, or none when one of them is not known.
    fn links(&self, file: &str) -> Option<Vec<String>> {
        let bytes = git::read_project_file(self.root, file)?;
        let source = String::from_utf8(bytes).ok()?;
        let uris = graph::dart_head(&source).or_else(|| graph::dart_uris(&source))?;
        let is_tester = |uri: &String| TESTERS.iter().any(|name| uri.starts_with(name));
        let is_of_a_test = self.is_wary && (!self.is_in_lib(file) || uris.iter().any(is_tester));
        let mut found = Vec::new();
        for uri in uris {
            if READERS.contains(&uri.as_str()) && is_of_a_test {
                return None;
            }
            if let Some(rest) = uri.strip_prefix("package:") {
                let (name, rest) = rest.split_once('/')?;
                if let Some(dir) = self.folders.get(name) {
                    let base = graph::join(dir, "lib");
                    found.push(graph::local(Path::new(&base), rest)?);
                } else if is_of_a_test && !QUIET.contains(&name) || self.names.leads_back(name) {
                    return None;
                }
            } else if uri.contains([':', '%']) {
                if !uri.starts_with("dart:") {
                    return None;
                }
            } else {
                found.push(graph::local(Path::new(file).parent()?, &uri)?);
            }
        }
        Some(found)
    }
}

/// The changed files, or none when one of them can change a test with no import.
fn changed<'a>(files: &Files<'a>, packages: &BTreeSet<String>) -> Option<Vec<&'a str>> {
    let is_hook = |file: &String| {
        owner(packages, file).is_some_and(|dir| {
            HOOKS
                .iter()
                .any(|hook| graph::join(dir, hook) == file.as_str())
        })
    };
    if files.listed.iter().any(is_hook) {
        return None;
    }
    let specs = files
        .listed
        .iter()
        .filter(|file| super::name(file) == super::PUBSPEC);
    let dirs: BTreeSet<&str> = specs.map(|file| super::folder(file)).collect();
    let mut found = Vec::new();
    for change in files.changes {
        let file = change.path.as_str();
        if super::SETTINGS.contains(&super::name(file)) {
            return None;
        }
        if owner(packages, file).is_none() {
            if is_dart(file) || dirs.iter().any(|dir| super::is_below(dir, file)) {
                return None;
            }
            continue;
        }
        if change.deleted || !is_dart(file) || !git::is_project_file(files.root, file) {
            return None;
        }
        found.push(file);
    }
    Some(found)
}

fn configs(dir: &str, test: &str, root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut at = super::folder(test);
    loop {
        let file = graph::join(at, CONFIG);
        if git::is_project_file(root, &file) {
            found.push(file);
        }
        if at == dir || at.is_empty() {
            return found;
        }
        at = super::folder(at);
    }
}

/// Every file that these tests load, with those of unknown links as causes.
fn loaded(reader: &Reader<'_>, tests: &BTreeMap<String, BTreeSet<String>>) -> Option<Loaded> {
    let mut loaded = Loaded::default();
    let mut pending = Vec::new();
    for (dir, tests) in tests {
        for test in tests {
            let id = loaded.id(test, &mut pending);
            for config in configs(dir, test, reader.root) {
                let config = loaded.id(&config, &mut pending);
                loaded.users.get_mut(config)?.push(id);
            }
        }
    }
    while let Some(file) = pending.pop() {
        let id = loaded.id(&file, &mut pending);
        let Some(links) = reader.links(&file) else {
            loaded.causes.insert(id);
            continue;
        };
        for link in links {
            let link = loaded.id(&link, &mut pending);
            loaded.users.get_mut(link)?.push(id);
        }
    }
    Some(loaded)
}

fn moved_tests(loaded: &Loaded, tests: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<String> {
    let moved = loaded.moved();
    let is_moved = |test: &&String| loaded.ids.get(*test).is_some_and(|id| moved.contains(id));
    tests.values().flatten().filter(is_moved).cloned().collect()
}

/// The tests that load one of these files, or none when that is not known.
pub(super) fn using(
    files: &Files<'_>,
    packages: &BTreeSet<String>,
    names: &Names,
    tests: &BTreeMap<String, BTreeSet<String>>,
    named: &BTreeSet<String>,
) -> Option<BTreeSet<String>> {
    if named.is_empty() {
        return Some(BTreeSet::new());
    }
    let reader = Reader {
        root: files.root,
        packages,
        folders: names.single(packages)?,
        names,
        is_wary: false,
    };
    let mut loaded = loaded(&reader, tests)?;
    loaded
        .causes
        .extend(named.iter().filter_map(|file| loaded.ids.get(file)));
    Some(moved_tests(&loaded, tests))
}

/// The test files that the change reaches, or none when all have to run.
pub(super) fn reached(
    files: &Files<'_>,
    packages: &BTreeSet<String>,
    names: &Names,
    tests: &BTreeMap<String, BTreeSet<String>>,
    elsewhere: &BTreeSet<String>,
) -> Option<BTreeSet<String>> {
    let changed = changed(files, packages)?;
    let reader = Reader {
        root: files.root,
        packages,
        folders: names.single(packages)?,
        names,
        is_wary: true,
    };
    let mut loaded = loaded(&reader, tests)?;
    for file in changed {
        match loaded.ids.get(file) {
            Some(id) => {
                loaded.causes.insert(*id);
            }
            None if reader.is_in_lib(file) || elsewhere.contains(file) => {}
            None => return None,
        }
    }
    Some(moved_tests(&loaded, tests))
}
