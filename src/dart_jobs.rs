//! Which Dart packages a change reaches, and the Dart jobs of `check` and `verify`.

use crate::analyzer::Excluded;
use crate::git::{self, Added, Change};
use crate::graph;
use crate::named_files::Readers;
use crate::store::Store;
use crate::work::{CheckError, has_dot_folder, has_modules_folder, is_own_source};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, OnceLock};
use yaml_serde::Value;

mod copies;
mod platform;
mod reach;
pub(crate) mod resolved;
mod starts;
mod tests_run;
mod uses;
use platform::Place;
pub(crate) use resolved::is_member;
pub(crate) use tests_run::{Ran, merged, run};

const PUBSPEC: &str = "pubspec.yaml";
const MANIFEST: &str = "package.json";
/// It gives a package a local copy of another one.
const OVERRIDES: &str = "pubspec_overrides.yaml";
/// A change of one of these counts for each package below it.
const SETTINGS: [&str; 7] = [
    PUBSPEC,
    "pubspec.lock",
    OVERRIDES,
    "analysis_options.yaml",
    "dart_test.yaml",
    "build.yaml",
    "tools.lock.json",
];
/// A package below a folder of this name is data of a test, often broken on purpose.
pub(crate) const DATA: [&str; 3] = ["test", "tests", "fixtures"];
/// A file with tests imports one of these.
const STARTERS: [&str; 3] = [
    "package:test/test.dart",
    "package:flutter_test/flutter_test.dart",
    "package:test_api/test_api.dart",
];
const MAINS: [&str; 3] = ["void main(", "main(", "Future<void> main("];
const CALLS: [&str; 4] = ["test(", "testWidgets(", "group(", "testGoldens("];
pub(crate) const SECTIONS: [&str; 3] = ["dependencies", "dev_dependencies", "dependency_overrides"];
/// The libraries that the Dart virtual machine does not have.
const BROWSER_LIBRARIES: [&str; 11] = [
    "dart:html",
    "dart:indexed_db",
    "dart:js",
    "dart:js_interop",
    "dart:js_interop_unsafe",
    "dart:js_util",
    "dart:svg",
    "dart:ui_web",
    "dart:web_audio",
    "dart:web_gl",
    "package:web/web.dart",
];

#[derive(Clone, Default)]
pub(crate) struct Scope {
    /// Every Dart package of the project.
    pub(crate) packages: BTreeSet<String>,
    picked: BTreeSet<String>,
    /// The folders that the analyzer starts in.
    pub(crate) roots: Vec<String>,
    /// The changed files that the formatter judges.
    pub(crate) format: Vec<String>,
    /// The test files of each picked package.
    pub(crate) tests: BTreeMap<String, BTreeSet<String>>,
    /// The packages with a test that the change cannot reach, which does not run.
    pub(crate) narrowed: BTreeSet<String>,
    /// The picked packages that lost all their tests.
    vanished: Vec<String>,
    /// Changed files with tests that Dart starts under no name.
    unnamed: BTreeSet<String>,
    /// Tests that need a device or a browser.
    elsewhere: BTreeSet<String>,
    /// Tests that only another system runs.
    foreign: BTreeSet<String>,
    /// Changed sources that import a library of the browser.
    browser: BTreeSet<String>,
    /// Changed files that the settings of the analyzer leave out.
    left_out: BTreeSet<String>,
    data: BTreeSet<String>,
    /// The folders with a manifest that no job can read.
    broken: BTreeSet<String>,
    /// Tests in a folder that counts as data.
    data_tests: BTreeSet<String>,
    generated: BTreeSet<String>,
    /// The packages outside the repository as they were when this command first asked.
    outside: Arc<OnceLock<String>>,
    /// The changed files that name the packages.
    manifests: BTreeSet<String>,
    /// Packages that are not picked and have tests that name a changed file by its path.
    reading: BTreeSet<String>,
    names: Arc<uses::Names>,
    /// The changed files of an exact copy, each with the file that the tests of another package judge.
    originals: BTreeMap<String, String>,
    pub(crate) lints: crate::dart_lints::Judged,
}

/// The project files that the scope is read from.
pub(crate) struct Files<'a> {
    pub(crate) root: &'a Path,
    pub(crate) listed: &'a BTreeSet<String>,
    pub(crate) base: &'a [String],
    pub(crate) changes: &'a [Change],
    pub(crate) commit: &'a str,
}

fn folder(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn name(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

pub(crate) fn is_below(dir: &str, path: &str) -> bool {
    dir.is_empty()
        || path
            .strip_prefix(dir)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Dart starts each test in it and reads no manifest there, so one in it makes neither a package nor data.
fn is_test_folder(dir: &str) -> bool {
    ["test", "tests"].contains(&name(dir))
}

/// The package folders, and those that hold data of a test.
pub(crate) fn folders<'a>(
    files: impl Iterator<Item = &'a String>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    files
        .filter(|file| {
            name(file) == PUBSPEC && !has_modules_folder(file) && !has_dot_folder("", file)
        })
        .map(|file| folder(file).to_owned())
        .filter(|dir| !is_test_folder(dir))
        .partition(|dir| !dir.split('/').any(|part| DATA.contains(&part)))
}

/// A package in a folder of test data that another package names by its path is no data: its code runs in the tests there.
pub(crate) fn keep_used(root: &Path, packages: &mut BTreeSet<String>, data: &mut BTreeSet<String>) {
    let mut pending: Vec<String> = packages.iter().cloned().collect();
    while let Some(dir) = pending.pop() {
        if data.is_empty() {
            return;
        }
        let Ok(spec) = read_manifest(root, &dir) else {
            continue;
        };
        let sections = SECTIONS
            .iter()
            .filter_map(|name| spec.get(name)?.as_mapping());
        let paths = sections
            .flatten()
            .filter_map(|(_, need)| need.get("path")?.as_str());
        for path in paths {
            if let Some(target) = graph::local(Path::new(&dir), path)
                && data.remove(&target)
            {
                packages.insert(target.clone());
                pending.push(target);
            }
        }
    }
}

fn owner<'a>(packages: &'a BTreeSet<String>, file: &str) -> Option<&'a String> {
    graph::owner(packages.iter(), file)
        .filter(|dir| !has_dot_folder(dir, file) && !has_modules_folder(file))
}

fn is_in(dirs: &BTreeSet<String>, file: &str) -> bool {
    dirs.iter().any(|dir| is_below(dir, file))
}

fn is_dart(file: &str) -> bool {
    file.ends_with(".dart")
}

fn test_owner<'a>(packages: &'a BTreeSet<String>, file: &str) -> Option<&'a String> {
    let dir = owner(packages, file)?;
    let inside = file.strip_prefix(dir.as_str())?.trim_start_matches('/');
    crate::dart_test::is_test_file(inside).then_some(dir)
}

pub(crate) fn read_manifest(root: &Path, dir: &str) -> Result<Value, CheckError> {
    read_manifest_of(&|file| git::read_project_file(root, file), dir)
}

fn read_manifest_of(
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
    dir: &str,
) -> Result<Value, CheckError> {
    let file = graph::join(dir, PUBSPEC);
    let unread = |why: &str| {
        CheckError(format!(
            "{file} cannot be read: {why}. Next step: fix the file."
        ))
    };
    let bytes = read(&file).ok_or_else(|| unread("it is not a regular file"))?;
    yaml_serde::from_slice(&bytes).map_err(|error| unread(&error.to_string()))
}

/// The names that a manifest gives to its package and to those it needs.
pub(crate) fn manifest(
    root: &Path,
    dir: &str,
) -> Result<(Option<String>, BTreeSet<String>), CheckError> {
    manifest_of(&|file| git::read_project_file(root, file), dir)
}

/// The same, where the caller reads the files.
pub(crate) fn manifest_of(
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
    dir: &str,
) -> Result<(Option<String>, BTreeSet<String>), CheckError> {
    let spec = read_manifest_of(read, dir)?;
    let local = read(&graph::join(dir, OVERRIDES))
        .and_then(|bytes| yaml_serde::from_slice::<Value>(&bytes).ok());
    let specs = || [Some(&spec), local.as_ref()].into_iter().flatten();
    let needs = SECTIONS
        .iter()
        .flat_map(|section| specs().filter_map(move |spec| spec.get(section)?.as_mapping()))
        .flat_map(|section| section.keys())
        .filter_map(|key| key.as_str().map(str::to_owned))
        .collect();
    let own = spec.get("name").and_then(Value::as_str).map(str::to_owned);
    Ok((own, needs))
}

/// True for an import that always counts. One with `if (…)` has another file for the virtual machine.
fn imports_browser(text: &str) -> bool {
    graph::dart_imports(text)
        .unwrap_or_default()
        .iter()
        .any(|uri| BROWSER_LIBRARIES.contains(&uri.as_str()))
}

/// The folders with an unreadable manifest in which nothing changed. A change there is refused later.
fn broken(files: &Files<'_>, packages: &BTreeSet<String>) -> BTreeSet<String> {
    let is_touched = |dir: &str| {
        let mut changes = files.changes.iter();
        changes.any(|change| is_below(dir, &change.path))
    };
    let mut found = BTreeSet::new();
    if !files.changes.is_empty() {
        let quiet = packages.iter().filter(|dir| !is_touched(dir));
        found.extend(
            quiet
                .filter(|dir| read_manifest(files.root, dir).is_err())
                .cloned(),
        );
    }
    found
}

pub(crate) fn outermost(packages: &BTreeSet<String>) -> impl Iterator<Item = &String> {
    packages.iter().filter(|dir| {
        !packages
            .iter()
            .any(|other| other != *dir && is_below(other, dir))
    })
}

pub(crate) fn packages(root: &Path) -> Result<BTreeSet<String>, CheckError> {
    let (mut packages, mut data) = folders(git::tree_paths(root, ".")?.iter());
    keep_used(root, &mut packages, &mut data);
    Ok(packages)
}

/// The analyzer reads the packages below its start too, but not those that the settings leave out there.
fn starts(
    files: &Files<'_>,
    packages: &BTreeSet<String>,
    picked: &BTreeSet<String>,
    excluded: &Excluded<'_>,
) -> Vec<String> {
    let has_dart = |dir: &str| {
        let mut dart = files.listed.iter().filter(|file| is_dart(file));
        dart.any(|file| is_below(dir, file))
    };
    let mut found: Vec<String> = outermost(packages)
        .filter(|dir| picked.iter().any(|one| is_below(dir, one)) && has_dart(dir))
        .cloned()
        .collect();
    for dir in picked {
        let start = found.iter().filter(|start| is_below(start, dir));
        let start = start.max_by_key(|start| start.len());
        let is_hidden =
            start.is_some_and(|start| start != dir && excluded.hides_package(start, dir));
        if is_hidden && has_dart(dir) {
            found.push(dir.clone());
        }
    }
    found
}

/// Each folder that the analyzer can start in.
pub(crate) fn roots(root: &Path) -> Result<Vec<String>, CheckError> {
    Ok(outermost(&packages(root)?).cloned().collect())
}

pub(crate) fn is_owned(packages: &BTreeSet<String>, file: &str) -> bool {
    owner(packages, file).is_some()
}

/// The changed files below `test/` that hold a `main` with tests, have another name than `_test.dart` and are imported by no other file of a package. A package that names its test files itself has none.
fn unnamed(files: &Files<'_>, packages: &BTreeSet<String>, scope: &Scope) -> BTreeSet<String> {
    let place = |file: &str| {
        let dir = owner(packages, file)?;
        let rest = file.strip_prefix(dir.as_str())?.trim_start_matches('/');
        (is_dart(file) && rest.starts_with("test/")).then_some(dir)
    };
    let names_its_tests = |dir: &String| {
        let settings = git::read_project_file(files.root, &graph::join(dir, "dart_test.yaml"));
        let settings = settings.and_then(|bytes| yaml_serde::from_slice::<Value>(&bytes).ok());
        settings.is_some_and(|settings| settings.get("filename").is_some())
    };
    let read = |file: &str| {
        let bytes = git::read_project_file(files.root, file)?;
        String::from_utf8(bytes).ok()
    };
    // A file that gathers test files groups tests that each run by their own file.
    let has_tests = |file: &str| {
        let source = read(file).unwrap_or_default();
        let uris = graph::dart_uris(&source).unwrap_or_default();
        let gathers = uris.iter().any(|uri| uri.ends_with("_test.dart"));
        !crate::tool_output::is_generated(file, &source)
            && uris.iter().any(|uri| STARTERS.contains(&uri.as_str()))
            && source
                .lines()
                .any(|line| MAINS.iter().any(|form| line.starts_with(form)))
            && source
                .lines()
                .map(str::trim_start)
                .filter(|line| !gathers || !line.starts_with("group("))
                .any(|line| CALLS.iter().any(|form| line.starts_with(form)))
    };
    let changed = files.changes.iter().filter(|change| !change.deleted);
    let mut found: BTreeSet<String> = changed
        .map(|change| &change.path)
        .filter(|file| !file.ends_with("_test.dart"))
        .filter(|file| place(file).is_some_and(|dir| !names_its_tests(dir)))
        .filter(|file| !scope.is_data(file) && has_tests(file))
        .cloned()
        .collect();
    if found.is_empty() {
        return found;
    }
    let owned = |file: &&String| is_dart(file) && owner(packages, file).is_some();
    for file in files.listed.iter().filter(owned) {
        let source = read(file).unwrap_or_default();
        let folder = Path::new(file).parent().unwrap_or(Path::new(""));
        for uri in graph::dart_uris(&source).unwrap_or_default() {
            if let Some(target) = graph::local(folder, &uri).filter(|target| target != file) {
                found.remove(&target);
            }
        }
    }
    found
}

impl Scope {
    pub(crate) fn of(files: &Files<'_>) -> Result<Scope, CheckError> {
        let (mut packages, mut data) = folders(files.listed.iter());
        keep_used(files.root, &mut packages, &mut data);
        let (mut before, mut data_before) = folders(files.base.iter());
        for dir in &packages {
            if data_before.remove(dir) {
                before.insert(dir.clone());
            }
        }
        let broken = broken(files, &packages);
        for dir in &broken {
            packages.remove(dir);
            before.remove(dir);
            data.insert(dir.clone());
        }
        refuse_orphans(files, &packages, &before)?;
        if packages.is_empty() {
            return Ok(Scope::default());
        }
        let manifests = if files.changes.is_empty() {
            uses::Manifests::default()
        } else {
            uses::Manifests::read(files.root, &packages)?
        };
        let originals = copies::originals(files, &packages, &data, &manifests.names);
        let mut changes = files.changes.to_vec();
        for path in originals.values() {
            if !changes.iter().any(|change| change.path == *path) {
                changes.push(Change {
                    path: path.clone(),
                    deleted: false,
                });
            }
        }
        let files = &Files {
            changes: &changes,
            ..*files
        };
        let mut scope = Scope {
            picked: picked(files, &packages, &before, &data, &manifests),
            lints: crate::dart_lints::judged(files.root, files.commit, &packages, files.changes)?,
            packages,
            data,
            broken,
            manifests: resolved::manifests(files.changes),
            names: Arc::clone(&manifests.names),
            originals,
            ..Scope::default()
        };
        let text = |file: &str| {
            git::read_project_file(files.root, file).and_then(|bytes| String::from_utf8(bytes).ok())
        };
        let naming = naming(files, &scope);
        let packages = &scope.packages;
        let excluded = Excluded::new(files.root);
        scope.roots = starts(files, packages, &scope.picked, &excluded);
        for change in files.changes.iter().filter(|change| !change.deleted) {
            let file = &change.path;
            if !is_dart(file)
                || owner(packages, file).is_none()
                || !git::is_project_file(files.root, file)
            {
                continue;
            }
            let text = text(file).unwrap_or_default();
            if crate::tool_output::is_generated(file, &text) {
                scope.generated.insert(file.clone());
                continue;
            }
            let start = scope.roots.iter().filter(|dir| is_below(dir, file));
            let start = start.max_by_key(|dir| dir.len());
            if start.is_some_and(|start| excluded.hides_file(start, file)) {
                scope.left_out.insert(file.clone());
            }
            scope.format.push(file.clone());
            if crate::dart_cover::counted(&scope.picked, file) && imports_browser(&text) {
                scope.browser.insert(file.clone());
            }
        }
        let mut others: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for file in files.listed {
            let Some(dir) = owner(packages, file) else {
                continue;
            };
            let is_picked = scope.picked.contains(dir);
            if !is_picked && naming.is_empty() {
                continue;
            }
            let on_device = is_dart(file)
                && file.ends_with("_test.dart")
                && is_below(&graph::join(dir, "integration_test"), file);
            if on_device {
                if is_picked || naming.contains(file) {
                    scope.elsewhere.insert(file.clone());
                }
            } else if test_owner(packages, file).is_some() && git::is_project_file(files.root, file)
            {
                if scope.is_data(file) {
                    if is_picked || naming.contains(file) {
                        scope.data_tests.insert(file.clone());
                    }
                    continue;
                }
                let place = text(file).map_or(Place::Here, |text| platform::of(&text));
                let tests = match place {
                    Place::Here if is_picked => scope.tests.entry(dir.clone()).or_default(),
                    Place::Here => others.entry(dir.clone()).or_default(),
                    _ if !is_picked && !naming.contains(file) => continue,
                    Place::Browser => &mut scope.elsewhere,
                    Place::OtherSystem => &mut scope.foreign,
                };
                tests.insert(file.clone());
            }
        }
        scope.unnamed = unnamed(files, packages, &scope);
        let idle = scope.elsewhere.union(&scope.foreign).cloned().collect();
        let reached = reach::reached(files, packages, &manifests.names, &scope.tests, &idle);
        if let Some(reached) = reached {
            for (dir, tests) in &mut scope.tests {
                let before = tests.len();
                tests.retain(|test| reached.contains(test));
                if tests.len() != before {
                    scope.narrowed.insert(dir.clone());
                }
            }
            scope.tests.retain(|_, tests| !tests.is_empty());
        }
        let using = reach::using(files, packages, &manifests.names, &others, &naming);
        for (dir, mut tests) in others {
            let before = tests.len();
            tests.retain(|test| using.as_ref().is_none_or(|using| using.contains(test)));
            if tests.is_empty() {
                continue;
            }
            if tests.len() != before {
                scope.narrowed.insert(dir.clone());
            }
            scope.reading.insert(dir.clone());
            scope.tests.insert(dir, tests);
        }
        let has_test = |dir: &String| {
            let now = files.listed.iter();
            now.filter(|file| !scope.is_data(file))
                .filter_map(|file| test_owner(packages, file))
                .any(|one| one == dir)
        };
        let had_test: BTreeSet<&String> = files
            .base
            .iter()
            .filter(|file| !is_in(&data_before, file))
            .filter_map(|file| test_owner(&before, file))
            .collect();
        scope.vanished = scope
            .picked
            .iter()
            .filter(|dir| had_test.contains(dir) && !has_test(dir))
            .cloned()
            .collect();
        Ok(scope)
    }

    /// The packages that a job starts in.
    fn started(&self) -> impl Iterator<Item = &String> {
        self.picked.union(&self.reading)
    }

    fn is_data(&self, file: &str) -> bool {
        is_in(&self.data, file)
    }

    /// Whether a Dart job reads this file.
    pub(crate) fn owns(&self, file: &str) -> bool {
        is_dart(file) && owner(&self.packages, file).is_some()
    }

    /// Names the packages outside the repository in the key of a record. A change of them during the run ends the record.
    pub(crate) fn outside(&self, root: &Path, store: Option<&Store>) -> &str {
        self.outside.get_or_init(|| {
            let packages: Vec<_> = self.started().map(|dir| root.join(dir)).collect();
            format!("{:?}", crate::analyzer::outside_state(&packages, store))
        })
    }

    pub(crate) fn needs_sdk_for_check(&self) -> bool {
        !self.roots.is_empty() || !self.format.is_empty()
    }

    pub(crate) fn has_tests(&self) -> bool {
        !self.tests.is_empty() || !self.vanished.is_empty() || !self.unnamed.is_empty()
    }

    fn is_counted(&self, file: &str) -> bool {
        crate::dart_cover::counted(&self.picked, file)
            && self.owns(file)
            && !self.generated.contains(file)
            && !self.browser.contains(file)
            && !self.is_data(file)
    }

    pub(crate) fn has_source(&self, added: &Added) -> bool {
        added.lines.iter().any(|line| self.is_counted(&line.path))
            || added.unknown.iter().any(|path| self.is_counted(path))
    }

    /// The same as `has_source`, for a caller that has not read the added lines.
    pub(crate) fn source(
        &self,
        root: &Path,
        base: &str,
        changes: &[Change],
    ) -> Result<Added, CheckError> {
        if self.picked.is_empty() {
            return Ok(Added {
                lines: Vec::new(),
                unknown: Vec::new(),
            });
        }
        Ok(git::added_lines_matching(root, base, changes, |path| {
            self.is_counted(path)
        })?)
    }

    pub(crate) fn unjudged(&self, changes: &[Change]) -> Vec<String> {
        let tests = crate::unjudged::left(
            "a device or a browser runs these Dart files and no job starts it",
            &self.elsewhere,
            changes,
        );
        let foreign = crate::unjudged::left(
            "another operating system runs these Dart tests and no job starts them",
            &self.foreign,
            changes,
        );
        let data = crate::unjudged::left(
            "these Dart tests lie below test/ in a package of their own, which counts as data",
            &self.data_tests,
            changes,
        );
        let tests = tests.into_iter().chain(foreign).chain(data);
        let sources = crate::unjudged::browser_only(&self.browser);
        let left_out = crate::unjudged::left_out(&self.left_out);
        let broken = self.broken.iter().map(|dir| graph::join(dir, PUBSPEC));
        let broken = crate::unjudged::broken(&broken.collect::<Vec<_>>());
        let others = sources.into_iter().chain(left_out).chain(broken);
        tests.chain(others).collect()
    }
}

/// The files of a package that is one no longer would lose their analyzer and their tests with no word.
fn refuse_orphans(
    files: &Files<'_>,
    now: &BTreeSet<String>,
    before: &BTreeSet<String>,
) -> Result<(), CheckError> {
    for dir in before.difference(now) {
        let is_left = |file: &&String| {
            is_dart(file)
                && owner(before, file) == Some(dir)
                && (owner(now, file).is_none() || test_owner(before, file).is_some())
        };
        let on_disk = |file: &&String| files.root.join(file).symlink_metadata().is_ok();
        let left = files.listed.iter().find(is_left);
        let left = left.or_else(|| files.base.iter().filter(is_left).find(on_disk));
        let Some(left) = left else {
            continue;
        };
        if dir.is_empty() {
            return Err(CheckError(format!(
                "the project holds Dart files, but the root is no Dart app any more: a Dart app has a root {PUBSPEC}. Without it no job analyzes {left}. Next step: restore {PUBSPEC}, or delete the Dart files that remain."
            )));
        }
        return Err(CheckError(format!(
            "the folder {dir} is no longer a Dart package, but {left} remains, so its checks and tests would vanish. Next step: restore {dir}/{PUBSPEC}, or delete the Dart files that remain."
        )));
    }
    Ok(())
}

/// The Dart files of the packages that are not picked and name a changed file by its path.
fn naming(files: &Files<'_>, scope: &Scope) -> BTreeSet<String> {
    let changed: Vec<&str> = files.changes.iter().map(|one| one.path.as_str()).collect();
    let mut owned: BTreeMap<&String, Vec<&String>> = BTreeMap::new();
    for file in files.listed.iter().filter(|file| is_dart(file)) {
        let dir = owner(&scope.packages, file);
        if let Some(dir) = dir.filter(|dir| !scope.picked.contains(*dir)) {
            owned.entry(dir).or_default().push(file);
        }
    }
    let of = |(folder, own): (&String, Vec<&String>)| {
        let readers = Readers {
            root: files.root,
            folder,
            files: own,
        };
        readers.of(&changed)
    };
    owned.into_iter().flat_map(of).collect()
}

fn picked(
    files: &Files<'_>,
    packages: &BTreeSet<String>,
    before: &BTreeSet<String>,
    data: &BTreeSet<String>,
    manifests: &uses::Manifests,
) -> BTreeSet<String> {
    let scripts: BTreeSet<String> = files
        .listed
        .iter()
        .filter(|file| name(file) == MANIFEST && !has_modules_folder(file))
        .map(|file| folder(file).to_owned())
        .collect();
    let mut found = BTreeSet::new();
    for change in files.changes {
        let file = &change.path;
        if SETTINGS.contains(&name(file)) {
            let below = |dir: &&String| is_below(folder(file), dir);
            found.extend(packages.iter().filter(below).cloned());
        }
        let Some(dir) = owner(packages, file) else {
            continue;
        };
        let is_script = graph::owner(scripts.iter(), file).is_some_and(|other| {
            other.len() > dir.len() && !is_dart(file)
                || other == dir && is_own_source(files.root, file)
        });
        if !is_script {
            found.insert(dir.clone());
        }
    }
    if files.changes.is_empty() {
        return found;
    }
    if before.difference(packages).next().is_some() {
        return packages.clone();
    }
    manifests.add_users(files, data, &mut found);
    found
}
