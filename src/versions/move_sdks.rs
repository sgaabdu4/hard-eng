//! Moves the SDK in `hard-eng.json` and in each file beside it that has to name the same version.
use super::moves::{Before, Step, Why};
use super::rule::order;
use super::tree::{Held, Tree};
use crate::git;
use crate::plain;
use crate::project::FILE;
use crate::stack::find::split;
use crate::version_only::sdk::{
    are_nested, is_beside, is_in, managed, manifest, moved, names, version,
};
use crate::version_only::tables::Moved;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct Done {
    /// For each step nothing, or why it cannot be made.
    pub(super) whys: Vec<Option<Why>>,
    pub(super) files: BTreeSet<String>,
    /// The other files that still name an old version.
    pub(super) lines: Vec<String>,
}

/// The files that move with these settings. A file of a version manager belongs to the nearest settings above it that name
/// the SDK, and one above all settings to each project below it.
fn beside(tree: &Tree<'_>, held: &Held) -> BTreeSet<String> {
    let folder = split(&held.file).0;
    let names_sdk = |file: &&String| {
        let settings = || plain::object(&tree.text(file).ok()?).ok();
        split(file).1 == FILE && settings().is_some_and(|text| version(&text, &held.name).is_some())
    };
    let owners: Vec<&str> = tree
        .files
        .iter()
        .filter(names_sdk)
        .map(|file| split(file).0)
        .collect();
    let is_own = |file: &&String| {
        let owner = managed(file)
            .or_else(|| manifest(file))
            .and_then(|managed| {
                let above = owners.iter().filter(|owner| is_in(owner, managed));
                above.max_by_key(|owner| owner.len())
            });
        is_beside(folder, file) && owner.is_none_or(|owner| *owner == folder)
    };
    // A file that is no text is none that names a version.
    let names_old = |file: &&String| {
        tree.text(file)
            .is_ok_and(|text| names(&text, &held.version))
    };
    let mut own: BTreeSet<String> = tree
        .files
        .iter()
        .filter(is_own)
        .filter(names_old)
        .cloned()
        .collect();
    own.insert(held.file.clone());
    own
}

/// A project in a folder of the repository, whose workflows and version managers above it name the version too: a move of
/// the project alone would leave them behind.
fn named_above(root: &Path, steps: &[Step<'_>]) -> Result<Option<String>, String> {
    let top = git::repository(root).map_err(|error| error.0)?;
    let below = git::prefix(root).map_err(|error| error.0)?;
    let below = below.trim_end_matches('/');
    if below.is_empty() {
        return Ok(None);
    }
    let tree = Tree::present(&top)?;
    let is_above = |file: &&String| !is_in(below, split(file).0) && is_beside(below, file);
    for file in tree.files.iter().filter(is_above) {
        let text = tree.text(file).unwrap_or_default();
        for step in steps {
            let moves = |held: &&&Held| {
                let one = (step.name.to_owned(), held.version.clone(), step.to.clone());
                moved(file, &text, &one).is_some_and(|new| new != text)
            };
            if let Some(held) = step.held.iter().find(moves) {
                return Ok(Some(format!(
                    "{file} above this project names {} {} too, and both move together. Next step: in {}, run hard-eng versions refresh and hard-eng versions move {}",
                    step.name,
                    held.version,
                    git::shown(&top),
                    step.name
                )));
            }
        }
    }
    Ok(None)
}

pub(super) fn run(root: &Path, steps: &[Step<'_>]) -> Result<Done, String> {
    if let Some(why) = named_above(root, steps)? {
        return Ok(Done {
            whys: steps.iter().map(|_| Some(vec![why.clone()])).collect(),
            files: BTreeSet::new(),
            lines: Vec::new(),
        });
    }
    let tree = Tree::present(root)?;
    let mut moves: Vec<(&Held, Moved, BTreeSet<String>)> = Vec::new();
    for step in steps {
        for held in &step.held {
            let one = (step.name.to_owned(), held.version.clone(), step.to.clone());
            moves.push((held, one, beside(&tree, held)));
        }
    }
    // The highest old version goes first, so that no move takes the new version of another one.
    moves.sort_by_key(|(held, _, _)| std::cmp::Reverse(order(&held.version)));
    let all: BTreeSet<String> = moves.iter().flat_map(|(_, _, own)| own.clone()).collect();
    let before = Before::read(root, all)?;
    let mut texts: BTreeMap<&str, String> = BTreeMap::new();
    for (held, one, own) in &moves {
        for file in own {
            let old = texts
                .get(file.as_str())
                .map_or(before.text(file), String::as_str);
            let new = if *file == held.file {
                settings(old, held, &one.2)?
            } else {
                moved(file, old, one).unwrap_or_else(|| old.to_owned())
            };
            texts.insert(file, new);
        }
    }
    texts.retain(|file, new| before.text(file) != new);
    let write = || {
        let mut texts = texts.iter();
        texts.try_for_each(|(file, new)| before.write(file, new))
    };
    before.or_restore(write)??;
    let mut done = Done {
        whys: steps.iter().map(|_| None).collect(),
        files: texts.keys().map(|file| (*file).to_owned()).collect(),
        lines: Vec::new(),
    };
    let now = Tree::present(root)?;
    for file in &now.files {
        let folder = split(file).0;
        let mut folders = moves.iter().map(|(held, _, _)| split(&held.file).0);
        if split(file).1 == "pubspec.lock" && folders.any(|one| are_nested(one, folder)) {
            done.files.insert(file.clone());
        }
        let is_script = is_script(file);
        if !can_name(file) && !is_script {
            continue;
        }
        let text = now.text(file).unwrap_or_default();
        // A script names many tools, and then the line has to name the SDK too.
        let left = moves.iter().filter(|(held, _, _)| {
            let is_of_sdk = |line: &str| {
                names(line, &held.version) && line.to_ascii_lowercase().contains(&held.name)
            };
            names(&text, &held.version) && (!is_script || text.lines().any(is_of_sdk))
        });
        done.lines.extend(left.map(|(held, _, _)| {
            format!(
                "{file} still names {}. Next step: look if that is {}, and move it too. The request is then more than a move of versions",
                held.version, held.name
            )
        }));
    }
    done.lines.sort();
    done.lines.dedup();
    Ok(done)
}

fn can_name(file: &str) -> bool {
    let name = split(file).1;
    if name == "pubspec.yaml" {
        return false;
    }
    name == "Dockerfile"
        || name.ends_with(".yaml")
        || name.ends_with(".yml")
        || managed(file).is_some()
}

/// A file of a build that can install an SDK beside other tools.
fn is_script(file: &str) -> bool {
    let name = split(file).1;
    name != "Dockerfile" && name.starts_with("Dockerfile")
        || ["Makefile", "justfile", "Justfile", "Jenkinsfile"].contains(&name)
        || [".sh", ".bash", ".toml", ".env", ".Dockerfile"]
            .iter()
            .any(|end| name.ends_with(end))
}

/// The settings with another version behind the name of the SDK, and each other byte as it was.
fn settings(text: &str, held: &Held, to: &str) -> Result<String, String> {
    let (key, old) = (
        format!("\"{}\"", held.name),
        format!("\"{}\"", held.version),
    );
    let places = text.match_indices(&key).filter_map(|(at, _)| {
        let from = at + key.len();
        let value = text.get(from..)?.trim_start().strip_prefix(':')?;
        let value = value.trim_start();
        value.starts_with(&old).then(|| text.len() - value.len())
    });
    for at in places {
        let mut new = text.to_owned();
        new.replace_range(at..at + old.len(), &format!("\"{to}\""));
        let is_moved = plain::object(&new).is_ok_and(|new| version(&new, &held.name) == Some(to));
        if is_moved {
            return Ok(new);
        }
    }
    Err(format!("{} was not written", held.file))
}
