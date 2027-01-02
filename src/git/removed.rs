//! The lines that a change takes out of its files.

use super::{Entry, GITLINK, GitError, SYMLINK, blobs, entries_between, inserted_lines};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// By path, for each wanted file that the change from `from` to `to` edits or deletes, the lines of `from` that `to`
/// no longer holds, by their numbers at `from`. None where either side is no text: a link, a submodule or other bytes.
pub(crate) fn removed_between(
    root: &Path,
    from: &str,
    to: &str,
    is_wanted: impl Fn(&str) -> bool,
) -> Result<BTreeMap<String, Option<BTreeSet<u32>>>, GitError> {
    let entries = entries_between(root, from, to)?;
    let is_text = |mode: &str| mode != GITLINK && mode != SYMLINK;
    let wanted: Vec<&(Entry, String)> = entries
        .iter()
        .filter(|(entry, _)| is_wanted(&entry.path) && matches!(entry.status, 'M' | 'D'))
        .collect();
    let (texts, others): (Vec<_>, Vec<_>) = wanted
        .into_iter()
        .partition(|(entry, _)| is_text(&entry.src_mode) && is_text(&entry.dst_mode));
    let mut ids = Vec::new();
    for (entry, object) in &texts {
        ids.push(entry.src_sha.as_str());
        if entry.status == 'M' {
            ids.push(object.as_str());
        }
    }
    let mut read = blobs(root, &ids)?.into_iter().map(|blob| {
        String::from_utf8(blob)
            .ok()
            .filter(|text| !text.contains('\0'))
    });
    let mut found = BTreeMap::new();
    for (entry, _) in texts {
        let old = read.next().flatten();
        let new = match entry.status {
            'M' => read.next().flatten(),
            _ => Some(String::new()),
        };
        let lines = old.zip(new).map(|(old, new)| inserted_lines(&new, &old));
        found.insert(entry.path.clone(), lines);
    }
    found.extend(
        others
            .into_iter()
            .map(|(entry, _)| (entry.path.clone(), None)),
    );
    Ok(found)
}
