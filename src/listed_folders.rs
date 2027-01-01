//! The folders of `packages`: whether each can be judged, named all at once.

use crate::git;
use crate::graph;
use crate::work::{CheckError, Loaded, MANIFEST};
use std::collections::BTreeSet;
use std::path::Path;

/// A folder of `packages` that cannot be judged is refused, so it is never passed over.
pub(crate) fn refuse_listed(root: &Path, separate: &BTreeSet<String>) -> Result<(), CheckError> {
    if separate.is_empty() {
        return Ok(());
    }
    let Some(manifest) = git::read_project_file(root, MANIFEST) else {
        return Err(CheckError(
            "hard-eng.json lists packages, but there is no package.json at the project root. Next step: add one, or remove packages from hard-eng.json.".into(),
        ));
    };
    let manifest = serde_json::from_slice::<serde_json::Value>(&manifest);
    let Some(manifest) = manifest.ok().filter(serde_json::Value::is_object) else {
        return Err(CheckError(
            "the package.json at the project root is no strict JSON object, so its packages are not known. Next step: repair package.json.".into(),
        ));
    };
    if manifest.get("workspaces").is_some() {
        return Err(CheckError(
            "package.json has workspaces and hard-eng.json has packages: use one of the two. Next step: remove packages from hard-eng.json, or add those folders to workspaces.".into(),
        ));
    }
    Ok(())
}

/// Each fault of each folder of `packages` at once, judged from its own files whatever the state of the root,
/// so no folder waits for the next run.
pub(crate) fn folder_faults(
    root: &Path,
    separate: &BTreeSet<String>,
    listed: &BTreeSet<String>,
) -> Vec<String> {
    let mut faults = Vec::new();
    let mut unmatched = Vec::new();
    for folder in separate {
        let own = git::read_project_file(root, &graph::join(folder, MANIFEST));
        let own = own.and_then(|own| serde_json::from_slice::<serde_json::Value>(&own).ok());
        if own.is_some_and(|own| own.get("workspaces").is_some()) {
            faults.push(format!(
                "{folder}/package.json has workspaces, and a folder of packages in hard-eng.json is one package. Next step: remove workspaces from {folder}/package.json, or list those folders in packages instead of {folder}."
            ));
        }
        let missing: Vec<String> = [MANIFEST, "bun.lock"]
            .into_iter()
            .map(|name| graph::join(folder, name))
            .filter(|file| !listed.contains(file))
            .collect();
        for file in &missing {
            faults.push(format!(
                "{file} is not a file of the project: it is missing, or Git ignores it. Next step: run bun install in {folder} and commit {folder}/bun.lock, or remove {folder} from packages in hard-eng.json."
            ));
        }
        if missing.is_empty() && !graph::lock_matches(root, folder) {
            unmatched.push(folder.as_str());
        }
    }
    faults.extend(unmatched_locks(&unmatched));
    faults
}

/// Every fault of the listed folders, their installs too, read afresh for a refusal that came first.
pub(crate) fn all_faults(root: &Path) -> Vec<String> {
    let separate = graph::separate(root);
    let files: Vec<(String, bool)> = separate
        .iter()
        .flat_map(|folder| [MANIFEST, "bun.lock"].map(|name| (graph::join(folder, name), false)))
        .collect();
    let ignored = git::ignored(root, &files);
    let listed: BTreeSet<String> = files
        .into_iter()
        .map(|(file, _)| file)
        .filter(|file| git::is_project_file(root, file) && !ignored.contains(file))
        .collect();
    let mut faults = folder_faults(root, &separate, &listed);
    faults.extend(not_installed(&bare_folders(root, &separate)));
    faults
}

pub(crate) fn unmatched_locks(folders: &[&str]) -> Option<String> {
    let first = folders.first()?;
    let locks: Vec<String> = folders
        .iter()
        .map(|folder| format!("{folder}/bun.lock"))
        .collect();
    let (which, verb) = if folders.len() == 1 {
        (format!("{first}/package.json"), "does")
    } else {
        ("the package.json beside it".to_owned(), "do")
    };
    Some(format!(
        "{} {verb} not match {which}, or cannot be read, so the packages that the tests depend on are not known. Next step: run bun install in {}.",
        locks.join(", "),
        folders.join(" and in ")
    ))
}

pub(crate) fn bare_folders<'a>(root: &Path, separate: &'a BTreeSet<String>) -> Vec<&'a String> {
    let bare = |folder: &&String| {
        let place = root.join(folder);
        !place.join("node_modules").is_dir() && !crate::key::installs_nothing(&place)
    };
    separate.iter().filter(bare).collect()
}

pub(crate) fn not_installed(folders: &[&String]) -> Option<String> {
    let names: Vec<&str> = folders.iter().map(|folder| folder.as_str()).collect();
    let (named, each) = (names.join(", "), names.join(" and in "));
    let it = if names.len() == 1 { "it" } else { "they" };
    (!names.is_empty()).then(|| {
        format!(
            "no packages are installed in {named}, so {it} cannot be judged. Next step: run bun install in {each}."
        )
    })
}

/// The install of the root does not count for a folder of `packages`.
pub(crate) fn uninstalled(loaded: &Loaded) -> Vec<&String> {
    bare_folders(&loaded.root, &loaded.separate)
}

/// One refusal for every missing install: that of the root, when the caller found one, and that of each listed folder.
pub(crate) fn refuse_uninstalled(loaded: &Loaded, root: Option<String>) -> Result<(), CheckError> {
    let lines: Vec<String> = root
        .into_iter()
        .chain(not_installed(&uninstalled(loaded)))
        .collect();
    if lines.is_empty() {
        Ok(())
    } else {
        Err(CheckError(lines.join("\n")))
    }
}
