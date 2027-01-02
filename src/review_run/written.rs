use super::{Args, Change};
use crate::git::{self, GitError};
use crate::install;
use std::path::Path;

/// The changed files that hold exactly what `install` of this program makes of the file at the start.
/// One other byte or a changed file mode makes such a file one of the project.
pub(super) fn written(change: &Change, args: &Args) -> Result<Vec<String>, GitError> {
    let root = Path::new(args.root.as_deref().unwrap_or("."));
    between(&change.top, root, (&change.start, &change.head))
}

/// The same for two commits or trees.
pub(crate) fn between(
    top: &Path,
    root: &Path,
    (start, head): (&str, &str),
) -> Result<Vec<String>, GitError> {
    let folder = git::prefix(root)?;
    let place = |name: &str| format!("{folder}{name}");
    let pin = git::file_at(top, head, &place(install::pin::LOCK))?;
    let folder = git::plain_path(folder.as_bytes());
    let of_pin = pin.is_some().then(|| install::pin::made(root));
    let of_pin = of_pin.unwrap_or_default();
    let mut found = Vec::new();
    for edit in git::edits_between(top, start, head)? {
        let name = edit.path.strip_prefix(&folder);
        let Some(name) =
            name.filter(|name| install::FILES.contains(name) || install::pin::MADE.contains(name))
        else {
            continue;
        };
        let old = git::file_at(top, start, &place(name))?;
        let new = git::file_at(top, head, &place(name))?;
        let is_same_mode = edit.is_edit || old.is_none();
        let made = match old.map(String::from_utf8).transpose() {
            _ if install::pin::MADE.contains(&name) => of_pin.get(name).cloned(),
            Ok(old) => install::text_of(name, old.as_deref(), root, pin.is_some()),
            Err(_) => None,
        };
        let is_made = made.is_some() && made.map(String::into_bytes) == new;
        if edit.is_plain && is_same_mode && is_made {
            found.push(edit.path);
        }
    }
    Ok(found)
}

/// The patch with no part of these files. A line of content never starts with the word of a file header.
pub(super) fn without(patch: Vec<u8>, files: &[String]) -> Vec<u8> {
    let headers: Vec<String> = files
        .iter()
        .filter_map(|file| git::name_of(file))
        .map(|name| format!("diff --git a/{name} b/{name}\n"))
        .collect();
    if headers.is_empty() {
        return patch;
    }
    let mut kept = Vec::new();
    let mut is_written = false;
    for line in patch.split_inclusive(|byte| *byte == b'\n') {
        if line.starts_with(b"diff --git ") {
            is_written = headers.iter().any(|header| header.as_bytes() == line);
        }
        if !is_written {
            kept.extend_from_slice(line);
        }
    }
    kept
}
