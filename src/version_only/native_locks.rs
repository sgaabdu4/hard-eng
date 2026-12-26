//! The lock files of iOS and macOS that did not change with `pubspec.lock`. Only a Mac can write
//! them, and only it knows if they had to change, so this is told and never refused.
use super::{above, joined, yaml};
use crate::git::{self, TreeHasher, shell_word};
use crate::stack::find::split;
use crate::work::CheckError;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const LOCK: &str = "pubspec.lock";
pub(super) const PODS: &str = "Podfile.lock";
pub(super) const SWIFT: &str = "Package.resolved";

pub(super) fn is_lock(path: &str) -> bool {
    split(path).1 == LOCK
}

/// The folder of the app and the platform that a lock file belongs to.
fn owner(file: &str, is_app: impl Fn(&str) -> bool) -> Option<(&str, &str)> {
    let (mut folder, name) = split(file);
    let is_pods = name == PODS;
    if !is_pods && name != SWIFT {
        return None;
    }
    loop {
        let (app, platform) = split(folder);
        if matches!(platform, "ios" | "macos") && is_app(app) {
            return Some((app, platform));
        }
        if is_pods || app.is_empty() {
            return None;
        }
        folder = app;
    }
}

/// The lines for the present files. `asked` is the project folder in the words of the caller.
/// With `is_project` only the files of that folder count, and their names start there.
pub(crate) fn told(asked: &Path, base: &str, is_project: bool) -> Result<Vec<String>, CheckError> {
    // The caller tells of a wrong folder or a wrong base itself.
    let Ok(root) = asked.canonicalize() else {
        return Ok(Vec::new());
    };
    let Ok(git::Compared { from, .. }) = git::compared(&root, base) else {
        return Ok(Vec::new());
    };
    let tree = TreeHasher::new(&root).hash()?;
    between(asked, &root, (&from, &tree), is_project)
}

/// The same between two commits or trees, for the folder `root`.
pub(super) fn between(
    asked: &Path,
    root: &Path,
    (from, tree): (&str, &str),
    is_project: bool,
) -> Result<Vec<String>, CheckError> {
    let changed: BTreeSet<String> = git::paths_between(root, from, tree)?.into_iter().collect();
    if !changed.iter().any(|path| is_lock(path)) {
        return Ok(Vec::new());
    }
    let top = git::repository(root)?;
    let place = git::prefix(root)?;
    let files: BTreeSet<String> = git::files_at(&top, tree, ".")?.into_iter().collect();
    let has_changed = |path: &str| changed.contains(&git::plain_path(path.as_bytes()));
    let mut lines = Vec::new();
    for file in &files {
        let is_app = |folder: &str| files.contains(&joined(folder, "pubspec.yaml"));
        let Some((app, platform)) = owner(file, is_app) else {
            continue;
        };
        let spec = joined(app, "pubspec.yaml");
        let Some((lock, inner)) = above(&spec, LOCK, |lock| files.contains(lock)) else {
            continue;
        };
        if has_changed(file) || !has_changed(&lock) || !has_moved((&top, from, tree), &lock)? {
            continue;
        }
        if !inner.is_empty() && !is_member(&git::blob_at(&top, tree, &spec)?) {
            continue;
        }
        let own = file.strip_prefix(&place);
        if is_project && own.is_none() {
            continue;
        }
        let named = |path: &str| {
            let own = path.strip_prefix(&place).filter(|_| is_project);
            own.unwrap_or(path).to_owned()
        };
        // From where the caller stands, so that the command works there.
        let folder = match own {
            Some(_) => {
                let app = if app.is_empty() {
                    String::new()
                } else {
                    format!("{app}/")
                };
                asked.join(app.strip_prefix(&place).unwrap_or_default())
            }
            None => top.join(app),
        };
        lines.push(format!(
            "{} did not change with {}. {}",
            named(file),
            named(&lock),
            step(file, platform, &named(&joined(app, platform)), &folder)
        ));
    }
    Ok(lines)
}

/// If a package of the lock differs, and not only the SDK that it asks for.
fn has_moved((top, from, tree): (&Path, &str, &str), lock: &str) -> Result<bool, CheckError> {
    let packages = |bytes: Vec<u8>| {
        let text = String::from_utf8(bytes).ok()?;
        yaml::read(&text).ok()?.0.get("packages").cloned()
    };
    let before = git::file_at(top, from, lock)?.and_then(packages);
    let after = packages(git::blob_at(top, tree, lock)?);
    Ok(before.is_none() || before != after)
}

/// If a package takes the lock of the workspace above it. One that cannot be read counts as such.
pub(crate) fn is_member(spec: &[u8]) -> bool {
    let text = std::str::from_utf8(spec).unwrap_or_default();
    yaml::read(text).map_or(true, |(spec, _)| {
        spec.get("resolution")
            .is_some_and(|value| value == "workspace")
    })
}

fn step(file: &str, platform: &str, native: &str, folder: &Path) -> String {
    let (system, build) = if platform == "ios" {
        ("iOS", "flutter build ios --config-only --no-codesign")
    } else {
        ("macOS", "flutter build macos --config-only")
    };
    let start = format!("If a moved package has code for {system},");
    // No documentation says that a command of Flutter writes this file.
    if split(file).1 == SWIFT {
        return format!(
            "{start} resolve the Swift packages of {native} on a Mac and commit the file"
        );
    }
    let folder: PathBuf = folder
        .components()
        .filter(|part| !matches!(part, std::path::Component::CurDir))
        .collect();
    let enter = if folder.as_os_str().is_empty() {
        String::new()
    } else {
        format!("cd {} && ", shell_word(&folder))
    };
    format!(
        "{start} run this on a Mac and commit the file: {enter}flutter pub get && {build} && cd {platform} && pod install"
    )
}
