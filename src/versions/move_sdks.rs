//! Moves the SDK in `hard-eng.json` and in each file beside it that has to name the same version.
use super::moves::{Before, Step, Why};
use super::tree::{Held, Tree};
use crate::plain;
use crate::stack::find::split;
use crate::version_only::sdk::{is_beside, moved, names, version};
use std::collections::BTreeSet;
use std::path::Path;

pub(super) struct Done {
    /// For each step nothing, or why it cannot be made.
    pub(super) whys: Vec<Option<Why>>,
    pub(super) files: BTreeSet<String>,
    /// The other files that still name an old version.
    pub(super) lines: Vec<String>,
}

pub(super) fn run(root: &Path, steps: &[Step<'_>]) -> Result<Done, String> {
    let mut done = Done {
        whys: Vec::new(),
        files: BTreeSet::new(),
        lines: Vec::new(),
    };
    for step in steps {
        let mut files = BTreeSet::new();
        for held in &step.held {
            let folder = split(&held.file).0;
            let tree = Tree::present(root)?;
            let beside = tree.files.iter().filter(|file| is_beside(folder, file));
            let mut own: BTreeSet<String> = beside.cloned().collect();
            own.insert(held.file.clone());
            // A file that is no text is none that names a version.
            own.retain(|file| {
                tree.text(file)
                    .is_ok_and(|text| names(&text, &held.version))
            });
            let before = Before::read(root, own.clone())?;
            let write = || -> Result<(), String> {
                for file in &own {
                    let old = before.text(file);
                    let new = if *file == held.file {
                        settings(old, held, &step.to)?
                    } else {
                        moved(old, (step.name, &held.version, &step.to))
                    };
                    if new != old {
                        before.write(file, &new)?;
                    }
                }
                Ok(())
            };
            before.or_restore(write)??;
            let now = Tree::present(root)?;
            for file in &now.files {
                let text = now.text(file).unwrap_or_default();
                if own.contains(file) && text != before.text(file) {
                    files.insert(file.clone());
                }
                if can_name(file) && names(&text, &held.version) {
                    done.lines.push(format!(
                        "{file} still names {}. Next step: look if that is {}, and move it too",
                        held.version, step.name
                    ));
                }
            }
        }
        done.files.append(&mut files);
        done.whys.push(None);
    }
    done.lines.sort();
    done.lines.dedup();
    Ok(done)
}

fn can_name(file: &str) -> bool {
    let name = split(file).1;
    name == "Dockerfile" || name.ends_with(".yaml") || name.ends_with(".yml")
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
