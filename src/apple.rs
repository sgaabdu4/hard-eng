//! The iPhone and Mac code of a project. It builds only on a Mac, so the workflow gives it a job there,
//! and `verify` on the hosted machine takes the answer of that job.

mod answer;
mod code;
mod lost;
mod reach;
mod report;
mod run;

use crate::git;
use crate::graph::join;
use crate::install::pin;
use crate::report::Location;
use crate::rules::is_generated as is_marked;
use crate::work::{CheckError, Loaded, has_dot_folder, has_modules_folder};
pub(crate) use answer::job;
use code::is_starter;
pub(crate) use run::{USAGE, command};
use std::collections::BTreeSet;
use std::path::Path;

const PROJECT: &str = "Runner.xcodeproj/project.pbxproj";
const PLATFORMS: [&str; 2] = ["ios", "macos"];
/// Folders of a platform whose code Flutter or CocoaPods writes.
const NOT_OWN: [&str; 2] = ["Flutter", "Pods"];
const PACKAGE: &str = "Package.swift";
const SETTINGS: &str = "hard-eng.json";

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

/// The files of the project at one commit, or as they are now.
struct Side<'a> {
    listed: &'a BTreeSet<String>,
    read: &'a dyn Fn(&str) -> Option<Vec<u8>>,
}

impl Side<'_> {
    fn text(&self, path: &str) -> String {
        let bytes = (self.read)(path).unwrap_or_default();
        String::from_utf8(bytes).unwrap_or_default()
    }
}

/// Each folder of these files whose Swift code only a Mac can judge.
fn places(side: &Side<'_>, starters: &BTreeSet<String>) -> Vec<Place> {
    let listed = side.listed;
    let swift: Vec<&String> = listed.iter().filter(|path| is_swift(path)).collect();
    if swift.is_empty() {
        return Vec::new();
    }
    let runners = listed
        .iter()
        .filter_map(|path| runner(side, &swift, starters, path));
    let packages = listed.iter().filter_map(|path| package(side, &swift, path));
    runners.chain(packages).collect()
}

fn runner(
    side: &Side<'_>,
    swift: &[&String],
    starters: &BTreeSet<String>,
    project: &str,
) -> Option<Place> {
    let folder = project.strip_suffix(PROJECT)?.strip_suffix('/')?;
    let (app, name) = folder.rsplit_once('/').unwrap_or(("", folder));
    let platform = PLATFORMS.into_iter().find(|one| *one == name)?;
    if has_modules_folder(folder)
        || has_dot_folder("", project)
        || !side.listed.contains(&join(app, "pubspec.yaml"))
    {
        return None;
    }
    let (mut sources, mut tests) = (BTreeSet::new(), BTreeSet::new());
    for path in swift {
        let Some(rest) = below(folder, path) else {
            continue;
        };
        let part = rest.split('/').next().unwrap_or(rest);
        if NOT_OWN.contains(&part) || is_generated(side, path) {
            continue;
        }
        if part.trim_end_matches(".swift").ends_with("Tests") {
            tests.insert((*path).clone());
        } else if !is_starter(path, &side.text(path), starters) {
            sources.insert((*path).clone());
        }
    }
    let has_pods = side.listed.contains(&join(folder, "Podfile"));
    (!sources.is_empty()).then(|| Place {
        folder: folder.to_owned(),
        kind: Kind::Runner { platform, has_pods },
        sources,
        tests,
    })
}

fn package(side: &Side<'_>, swift: &[&String], manifest: &str) -> Option<Place> {
    let folder = manifest.strip_suffix(PACKAGE)?;
    if has_modules_folder(folder) || has_dot_folder("", manifest) {
        return None;
    }
    let folder = match folder {
        "" => "",
        folder => folder.strip_suffix('/')?,
    };
    let taken = reach::taken(side, folder);
    let mut place = Place {
        folder: folder.to_owned(),
        kind: Kind::Package {
            is_locked: side.listed.contains(&join(folder, "Package.resolved")),
        },
        sources: BTreeSet::new(),
        tests: BTreeSet::new(),
    };
    let is_package = |folder: &String| side.listed.contains(&join(folder, PACKAGE));
    for path in swift {
        let Some(rest) = below(folder, path).filter(|rest| *rest != PACKAGE) else {
            continue;
        };
        if below("Tests", rest).is_some() {
            place.tests.insert((*path).clone());
        } else if below("Sources", rest).is_some()
            || taken
                .iter()
                .any(|one| (one == folder || !is_package(one)) && below(one, path).is_some())
        {
            place.sources.insert((*path).clone());
        }
    }
    (!place.tests.is_empty()).then_some(place)
}

fn is_generated(side: &Side<'_>, path: &str) -> bool {
    path.ends_with("/GeneratedPluginRegistrant.swift") || is_marked(path, &side.text(path))
}

impl Place {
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

/// Whether the workflow of this project has a job on a Mac.
pub(crate) fn has_code(root: &Path, listed: &BTreeSet<String>) -> bool {
    let read = |path: &str| git::read_project_file(root, path);
    let side = Side {
        listed,
        read: &read,
    };
    !places(&side, &BTreeSet::new()).is_empty()
}

/// What a change asks of the Swift code.
#[derive(Debug, Default)]
pub(crate) struct Asked {
    /// The folders that need a Mac.
    reached: Vec<Place>,
    /// Swift code that the change leaves with nothing to judge it.
    lost: Vec<Location>,
}

fn asked(loaded: &Loaded, starters: &BTreeSet<String>) -> Result<Asked, CheckError> {
    let changed = changed(loaded)?;
    let read = |path: &str| git::read_project_file(&loaded.root, path);
    let side = Side {
        listed: &loaded.listed,
        read: &read,
    };
    let mut reached = places(&side, starters);
    let lost = lost::lost(loaded, &side, &reached, &changed)?;
    let base = |path: &str| git::file_at(&loaded.root, &loaded.base, path).ok()?;
    let changed: Vec<&str> = changed
        .iter()
        .filter(|path| **path != SETTINGS || reach::is_other_build(&base, &read))
        .map(String::as_str)
        .collect();
    reached.retain(|place| reach::is_reached(&side, place, &changed));
    Ok(Asked { reached, lost })
}

/// On GitHub the steps before write files that no commit holds, so there the commits alone say what changed.
fn changed(loaded: &Loaded) -> Result<Vec<String>, CheckError> {
    if std::env::var_os("GITHUB_ACTIONS").is_some_and(|value| value == "true") {
        let head = git::resolve(&loaded.root, "HEAD")?;
        let edits = git::edits_between(&loaded.root, &loaded.base, &head)?;
        return Ok(edits.into_iter().map(|edit| edit.path).collect());
    }
    let paths = loaded.changes.iter().map(|change| change.path.clone());
    Ok(paths.collect())
}

/// What this change needs of `verify`, or none. Only the workflow that install writes has a job on a Mac.
pub(crate) fn due(loaded: &Loaded) -> Result<Option<&Asked>, CheckError> {
    if let Some(known) = loaded.apple.get() {
        return Ok(known.as_ref());
    }
    let found = found(loaded)?;
    Ok(loaded.apple.get_or_init(|| found).as_ref())
}

fn found(loaded: &Loaded) -> Result<Option<Asked>, CheckError> {
    let has_swift = loaded.listed.iter().any(|path| is_swift(path));
    if !has_swift || loaded.is_unchanged() || !pin::is_written(&loaded.root) {
        return Ok(None);
    }
    let asked = asked(loaded, &BTreeSet::new())?;
    Ok((!asked.reached.is_empty() || !asked.lost.is_empty()).then_some(asked))
}

/// The Swift files that the job on a Mac judges.
pub(crate) fn judged(loaded: &Loaded) -> BTreeSet<String> {
    let read = |path: &str| git::read_project_file(&loaded.root, path);
    let side = Side {
        listed: &loaded.listed,
        read: &read,
    };
    match due(loaded) {
        Ok(Some(_)) => places(&side, &BTreeSet::new())
            .into_iter()
            .flat_map(|place| place.sources.into_iter().chain(place.tests))
            .collect(),
        _ => BTreeSet::new(),
    }
}
