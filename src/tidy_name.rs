//! Which compose project name can belong to one worktree alone.
use crate::tidy_git::{self, Tree};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The project name that compose makes from a folder name. It drops the bytes that are no text.
fn compose_name(folder: &Path) -> Option<String> {
    let bytes = folder.file_name()?.as_encoded_bytes().utf8_chunks();
    let lower: String = bytes.map(|part| part.valid().to_lowercase()).collect();
    let kept: String = lower
        .chars()
        .filter(|one| one.is_ascii_lowercase() || one.is_ascii_digit() || "_-".contains(*one))
        .collect();
    Some(kept.trim_start_matches(['_', '-']).to_owned())
}

/// The names that compose can make from the folders of the checkouts.
pub(crate) struct Names {
    tops: Vec<(PathBuf, String)>,
    /// The folders that a checkout has in Git. None when one of them was not read.
    below: Option<BTreeSet<String>>,
}

fn folders_below(tree: &Path) -> Result<Vec<String>, String> {
    let files = tidy_git::tracked(tree)?;
    let submodules = tidy_git::gitlinks(tree)?;
    let of_files = files.iter().flat_map(|name| name.ancestors().skip(1));
    let of_submodules = submodules.iter().flat_map(|name| name.ancestors());
    Ok(of_files
        .chain(of_submodules)
        .filter_map(compose_name)
        .collect())
}

impl Names {
    pub(crate) fn of(trees: &[Tree]) -> Names {
        let mut tops = Vec::new();
        let mut below = Some(BTreeSet::new());
        for tree in trees {
            let real = tree.path.canonicalize();
            let is_there = real.is_ok();
            let real = real.unwrap_or_else(|_| tree.path.clone());
            for folder in [&tree.path, &real] {
                tops.extend(compose_name(folder).map(|name| (real.clone(), name)));
            }
            if is_there {
                match folders_below(&real) {
                    Ok(found) => below.iter_mut().for_each(|all| all.extend(found.clone())),
                    Err(_) => below = None,
                }
            }
        }
        Names { tops, below }
    }

    /// The name from the folder of this worktree, when no other checkout can make it too.
    pub(crate) fn sole(&self, tree: &Path) -> Option<String> {
        let name = compose_name(tree)?;
        let is_elsewhere = self
            .tops
            .iter()
            .any(|(of, other)| of != tree && *other == name);
        let is_below = self.below.as_ref()?.contains(&name);
        (!is_elsewhere && !is_below).then_some(name)
    }
}
