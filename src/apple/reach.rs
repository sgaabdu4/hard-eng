//! Which files the build of a folder takes, so that a change of one of them starts a Mac.

use super::{Kind, PACKAGE, PROJECT, Place, Side, below};
use crate::dart_jobs;
use crate::graph::join;
use crate::work::has_modules_folder;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

const MANIFEST: &str = "pubspec.yaml";
/// The settings of Hard Eng that change what the Mac builds with.
const BUILD: [&str; 4] = ["flutter", "xcode_settings", "prepare", "prepare_variables"];

/// Whether a change of one of these files can change what the Mac says.
pub(super) fn is_reached(side: &Side<'_>, place: &Place, changed: &[&str]) -> bool {
    let beside = match place.kind {
        Kind::Runner { .. } => shared(side, &place.folder),
        Kind::Package { .. } => taken(side, &place.folder),
    };
    let used = OnceCell::new();
    let used = || used.get_or_init(|| plugins(side, place.app()));
    changed
        .iter()
        .any(|path| is_taken(side, place, path, (&beside, &used)))
}

fn is_taken<'u>(
    side: &Side<'_>,
    place: &Place,
    path: &str,
    (beside, used): (&BTreeSet<String>, &dyn Fn() -> &'u BTreeSet<String>),
) -> bool {
    if path.ends_with(".md") || has_modules_folder(path) {
        return false;
    }
    if path == super::SETTINGS {
        return true;
    }
    let is_in = |folder: &String| path == folder || below(folder, path).is_some();
    let Kind::Runner { platform, .. } = place.kind else {
        let is_own = below(&place.folder, path).is_some_and(|rest| {
            let top = rest.split('/').next().unwrap_or(rest);
            ["Sources", "Tests"].contains(&top)
                || top.starts_with("Package.")
                || top == ".swift-format"
        });
        return is_own || beside.iter().any(is_in);
    };
    if below(&place.folder, path).is_some() {
        return true;
    }
    let app = place.app();
    // A workspace above the app decides its packages too.
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    if [MANIFEST, "pubspec.lock"].contains(&name) && (folder == app || below(folder, app).is_some())
    {
        return true;
    }
    if beside.iter().any(is_in) {
        return true;
    }
    let native = path.match_indices('/').filter_map(|(at, _)| {
        let part = path.get(..at)?;
        let (plugin, name) = part.rsplit_once('/').unwrap_or(("", part));
        ([platform, "darwin"].contains(&name) && side.listed.contains(&join(plugin, MANIFEST)))
            .then_some(plugin)
    });
    let native: Vec<&str> = native.collect();
    native.iter().any(|plugin| used().contains(*plugin))
}

/// Whether the settings of Hard Eng give the Mac another build than those of the base.
pub(super) fn is_other_build(
    base: &dyn Fn(&str) -> Option<Vec<u8>>,
    now: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> bool {
    let read = |side: &dyn Fn(&str) -> Option<Vec<u8>>| {
        let settings = side(super::SETTINGS)
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
        BUILD.map(|name| settings.as_ref().and_then(|all| all.get(name).cloned()))
    };
    read(base) != read(now)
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

/// The folders that the manifest of a Swift package names, of its targets and of the packages beside it, and theirs.
pub(super) fn taken(side: &Side<'_>, folder: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut left = vec![folder.to_owned()];
    while let Some(folder) = left.pop() {
        let manifest = join(&folder, PACKAGE);
        if !side.listed.contains(&manifest) {
            continue;
        }
        let text = side.text(&manifest);
        let named = text.split("path:").skip(1).filter_map(|rest| {
            let (name, _) = rest.trim_start().strip_prefix('"')?.split_once('"')?;
            resolved(&folder, name)
        });
        for name in named {
            if found.insert(name.clone()) {
                left.push(name);
            }
        }
    }
    found
}

/// The packages of this project that the app needs, by the names in the manifests. Their native code builds into the app.
fn plugins(side: &Side<'_>, app: &str) -> BTreeSet<String> {
    let mut folders = BTreeMap::new();
    let mut needs = BTreeMap::new();
    for path in side.listed {
        let Some(folder) = path.strip_suffix(MANIFEST) else {
            continue;
        };
        let folder = folder.trim_end_matches('/');
        if let Ok((name, needed)) = dart_jobs::manifest_of(side.read, folder) {
            folders.extend(name.map(|name| (name, folder.to_owned())));
            needs.insert(folder.to_owned(), needed);
        }
    }
    let mut found = BTreeSet::new();
    let mut left = vec![app.to_owned()];
    while let Some(folder) = left.pop() {
        for name in needs.get(&folder).into_iter().flatten() {
            if let Some(folder) = folders.get(name)
                && found.insert(folder.clone())
            {
                left.push(folder.clone());
            }
        }
    }
    found
}

/// The paths of files, groups and packages in the text of an Xcode project.
pub(super) fn named_paths(text: &str) -> impl Iterator<Item = &str> {
    let named = text.split("ath = ").skip(1);
    named.filter_map(|rest| Some(rest.split([';', '\n']).next()?.trim().trim_matches('"')))
}

/// The files and folders outside this one that the Xcode project names, such as `macos/Runner/Native` in the one of `ios`.
/// The groups of the project decide where such a path starts, so each folder above counts.
fn shared(side: &Side<'_>, folder: &str) -> BTreeSet<String> {
    let text = side.text(&join(folder, PROJECT));
    let named = named_paths(&text)
        .filter(|path| path.starts_with("../"))
        .map(|path| path.trim_start_matches("../"));
    let named: BTreeSet<&str> = named.filter(|name| !name.is_empty()).collect();
    let mut found = BTreeSet::new();
    for name in named {
        for (at, _) in folder.match_indices('/').chain([(0, "")]) {
            let one = join(folder.get(..at).unwrap_or_default(), name);
            found.extend(taken(side, &one));
            found.insert(one);
        }
    }
    found
}
