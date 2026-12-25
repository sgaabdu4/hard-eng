//! The iPhone and Mac code of a project. It builds only on a Mac, so the workflow gives it a job there,
//! and `verify` on the hosted machine takes the answer of that job.

mod answer;
mod code;
mod report;
mod run;

use crate::git::{self, Change};
use crate::graph::join;
use crate::install::pin;
use crate::rules::is_generated as is_marked;
use crate::work::{Loaded, has_dot_folder, has_modules_folder};
pub(crate) use answer::job;
use code::is_starter;
pub(crate) use run::{USAGE, command};
use std::collections::BTreeSet;
use std::path::Path;
use yaml_serde::Value;

const PROJECT: &str = "Runner.xcodeproj/project.pbxproj";
const PLATFORMS: [&str; 2] = ["ios", "macos"];
/// Folders of a platform whose code Flutter or CocoaPods writes.
const NOT_OWN: [&str; 2] = ["Flutter", "Pods"];
const PACKAGE: &str = "Package.swift";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The Xcode project of a Flutter app, for `ios` or `macos`.
    Runner {
        platform: &'static str,
        has_pods: bool,
    },
    /// A Swift package with tests.
    Package { is_locked: bool },
}

/// One folder with Swift code of the project itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) folder: String,
    pub(crate) kind: Kind,
    /// The Swift files of the project that are no tests, from the project folder.
    pub(crate) sources: BTreeSet<String>,
    pub(crate) tests: BTreeSet<String>,
}

fn below<'a>(folder: &str, path: &'a str) -> Option<&'a str> {
    if folder.is_empty() {
        return Some(path);
    }
    path.strip_prefix(folder)?.strip_prefix('/')
}

fn is_swift(path: &str) -> bool {
    path.ends_with(".swift") && !has_modules_folder(path) && !has_dot_folder("", path)
}

/// Each folder of these files whose Swift code only a Mac can judge.
pub(crate) fn places(
    root: &Path,
    listed: &BTreeSet<String>,
    starters: &BTreeSet<String>,
) -> Vec<Place> {
    let swift: Vec<&String> = listed.iter().filter(|path| is_swift(path)).collect();
    if swift.is_empty() {
        return Vec::new();
    }
    let runners = listed
        .iter()
        .filter_map(|path| runner(root, listed, &swift, starters, path));
    let packages = listed
        .iter()
        .filter_map(|path| package(listed, &swift, path));
    runners.chain(packages).collect()
}

fn runner(
    root: &Path,
    listed: &BTreeSet<String>,
    swift: &[&String],
    starters: &BTreeSet<String>,
    project: &str,
) -> Option<Place> {
    let folder = project.strip_suffix(PROJECT)?.strip_suffix('/')?;
    let (app, name) = folder.rsplit_once('/').unwrap_or(("", folder));
    let platform = PLATFORMS.into_iter().find(|one| *one == name)?;
    if has_modules_folder(folder)
        || has_dot_folder("", project)
        || !listed.contains(&join(app, "pubspec.yaml"))
    {
        return None;
    }
    let (mut sources, mut tests) = (BTreeSet::new(), BTreeSet::new());
    for path in swift {
        let Some(rest) = below(folder, path) else {
            continue;
        };
        let part = rest.split('/').next().unwrap_or(rest);
        if NOT_OWN.contains(&part) || is_generated(root, path) {
            continue;
        }
        if part.trim_end_matches(".swift").ends_with("Tests") {
            tests.insert((*path).clone());
        } else if !is_starter(root, path, starters) {
            sources.insert((*path).clone());
        }
    }
    let has_pods = listed.contains(&join(folder, "Podfile"));
    (!sources.is_empty()).then(|| Place {
        folder: folder.to_owned(),
        kind: Kind::Runner { platform, has_pods },
        sources,
        tests,
    })
}

fn package(listed: &BTreeSet<String>, swift: &[&String], manifest: &str) -> Option<Place> {
    let folder = manifest.strip_suffix(PACKAGE)?;
    if has_modules_folder(folder) || has_dot_folder("", manifest) {
        return None;
    }
    let folder = match folder {
        "" => "",
        folder => folder.strip_suffix('/')?,
    };
    let within = |part: &str| -> BTreeSet<String> {
        let part = join(folder, part);
        let own = swift.iter().filter(|path| below(&part, path).is_some());
        own.map(|path| (*path).clone()).collect()
    };
    let tests = within("Tests");
    let is_locked = listed.contains(&join(folder, "Package.resolved"));
    (!tests.is_empty()).then(|| Place {
        folder: folder.to_owned(),
        kind: Kind::Package { is_locked },
        sources: within("Sources"),
        tests,
    })
}

fn is_generated(root: &Path, path: &str) -> bool {
    let bytes = git::read_project_file(root, path).unwrap_or_default();
    let text = String::from_utf8(bytes).unwrap_or_default();
    path.ends_with("/GeneratedPluginRegistrant.swift") || is_marked(path, &text)
}

impl Place {
    /// Whether a change of this file can change what the Mac says.
    fn is_reached(&self, root: &Path, path: &str) -> bool {
        if path.ends_with(".md") || has_modules_folder(path) {
            return false;
        }
        let Kind::Runner { platform, .. } = self.kind else {
            return below(&self.folder, path).is_some_and(|rest| {
                let top = rest.split('/').next().unwrap_or(rest);
                ["Sources", "Tests"].contains(&top)
                    || top.starts_with("Package.")
                    || top == ".swift-format"
            });
        };
        if below(&self.folder, path).is_some() {
            return true;
        }
        let app = self.app();
        // A workspace above the app decides its packages too.
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        if ["pubspec.yaml", "pubspec.lock"].contains(&name)
            && (folder == app || below(folder, app).is_some())
        {
            return true;
        }
        let is_in = |folder: &String| below(folder, path).is_some();
        shared(root, &self.folder).iter().any(is_in)
            || plugins(root, app).iter().any(|plugin| {
                [platform, "darwin"]
                    .map(|name| join(plugin, name))
                    .iter()
                    .any(is_in)
            })
    }

    /// The folder of the Flutter app.
    fn app(&self) -> &str {
        self.folder.rsplit_once('/').map_or("", |(app, _)| app)
    }

    /// How a message names the folder.
    fn name(&self) -> &str {
        if self.folder.is_empty() {
            "."
        } else {
            &self.folder
        }
    }
}

/// The folder that `path` names from `start`, when it stays inside the project.
fn resolved(start: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = start.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

/// The packages of this project that the app takes by a path. Their native code builds into the app.
fn plugins(root: &Path, app: &str) -> Vec<String> {
    let Ok(spec) = crate::dart_jobs::read_manifest(root, app) else {
        return Vec::new();
    };
    let sections = crate::dart_jobs::SECTIONS
        .iter()
        .filter_map(|name| spec.get(name));
    let needs = sections
        .filter_map(Value::as_mapping)
        .flat_map(|all| all.values());
    needs
        .filter_map(|need| resolved(app, need.get("path")?.as_str()?))
        .collect()
}

/// The folders beside this one whose files the Xcode project takes, such as `macos/Runner/Native` in the one of `ios`.
fn shared(root: &Path, folder: &str) -> BTreeSet<String> {
    let bytes = git::read_project_file(root, &join(folder, PROJECT)).unwrap_or_default();
    let text = String::from_utf8(bytes).unwrap_or_default();
    let words = text.split(['"', '\'', ' ', ';', '=']);
    words
        .filter(|word| word.starts_with("../") && word.ends_with(".swift"))
        .filter_map(|word| resolved(folder, word.rsplit_once('/')?.0))
        .filter(|found| !found.is_empty())
        .collect()
}

/// The folders that this change asks a Mac for.
pub(crate) fn reached(
    root: &Path,
    listed: &BTreeSet<String>,
    changes: &[Change],
    starters: &BTreeSet<String>,
) -> Vec<Place> {
    let mut found = places(root, listed, starters);
    found.retain(|place| {
        changes
            .iter()
            .any(|change| place.is_reached(root, &change.path))
    });
    found
}

/// Whether the workflow of this project has a job on a Mac.
pub(crate) fn has_code(root: &Path, listed: &BTreeSet<String>) -> bool {
    !places(root, listed, &BTreeSet::new()).is_empty()
}

/// Whether this change needs the answer of a Mac. Only the workflow that install writes has a job there.
pub(crate) fn is_due(loaded: &Loaded) -> bool {
    let is_reached = || {
        let found = reached(
            &loaded.root,
            &loaded.listed,
            &loaded.changes,
            &BTreeSet::new(),
        );
        !found.is_empty()
    };
    loaded.listed.iter().any(|path| is_swift(path)) && pin::is_written(&loaded.root) && is_reached()
}

/// The Swift files that the job on a Mac judges.
pub(crate) fn judged(loaded: &Loaded) -> BTreeSet<String> {
    if !is_due(loaded) {
        return BTreeSet::new();
    }
    let found = places(&loaded.root, &loaded.listed, &BTreeSet::new());
    found
        .into_iter()
        .flat_map(|place| place.sources.into_iter().chain(place.tests))
        .collect()
}
