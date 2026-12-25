//! Packages that no import shows, because the build of the app or another tool reads them by their name.

use super::{Mark, Marked};
use crate::git;
use crate::graph::{dependencies, join};
use std::path::Path;

/// A package that is needed when the project also has the second one.
const NEEDED: [(&str, &str); 7] = [
    ("expo-dev-client", "expo"),
    ("expo-navigation-bar", "expo"),
    ("expo-system-ui", "expo"),
    ("expo-updates", "expo"),
    ("react-native-web", "expo"),
    ("sharp", "next"),
    ("workbox-window", "vite-plugin-pwa"),
];
/// `cap sync` puts each of these into the app.
const CAPACITOR: &str = "@capacitor/";
const CAPACITOR_CORE: &str = "@capacitor/core";
const LIGHTHOUSE: &str = "@lhci/cli";
const LIGHTHOUSE_FILES: [&str; 6] = [
    ".lighthouserc.js",
    ".lighthouserc.json",
    ".lighthouserc.yml",
    "lighthouserc.js",
    "lighthouserc.json",
    "lighthouserc.yml",
];

fn is_needed(root: &Path, folder: &str, package: &str) -> bool {
    let has = |wanted: &str| dependencies(root, folder).iter().any(|name| name == wanted);
    let mut needed = NEEDED.iter().filter(|(name, _)| *name == package);
    needed.any(|(_, beside)| has(beside))
        || package.starts_with(CAPACITOR) && has(CAPACITOR_CORE)
        || package == LIGHTHOUSE
            && LIGHTHOUSE_FILES.iter().any(|name| {
                let mut folders = [folder, ""].into_iter();
                folders.any(|folder| git::is_project_file(root, &join(folder, name)))
            })
}

pub(super) fn drop_needed(root: &Path, places: &mut Marked) {
    places.retain(|(file, _, rule), told| {
        if !super::is_of_package(rule) {
            return true;
        }
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
        let is_needed = |words: &str| {
            let package = words.split('\'').nth(1);
            package.is_some_and(|package| is_needed(root, folder, package))
        };
        told.words.retain(|words| !is_needed(words));
        told.marks
            .retain(|mark| !matches!(mark, Mark::Said(words) if is_needed(words)));
        !told.words.is_empty()
    });
}
