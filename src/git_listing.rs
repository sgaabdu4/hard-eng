use crate::git::{GitError, git, utf8};
use std::collections::BTreeMap;
use std::path::Path;

/// The files at a commit, each with the id of its text, which a link or a submodule has none of. A name that is not UTF-8 is left out.
pub(crate) fn listed_at(
    root: &Path,
    rev: &str,
) -> Result<BTreeMap<String, Option<String>>, GitError> {
    let listed = git(root, &["ls-tree", "-r", "-z", rev], None)?;
    let mut files = BTreeMap::new();
    for row in listed
        .split(|byte| *byte == 0)
        .filter(|row| !row.is_empty())
    {
        let mut halves = row.splitn(2, |byte| *byte == b'\t');
        let facts = utf8(halves.next().unwrap_or_default())?;
        let (Some((mode, rest)), Some(name)) = (facts.split_once(' '), halves.next()) else {
            return Err(GitError(
                "git ls-tree printed a row that cannot be read".into(),
            ));
        };
        let id = rest.rsplit(' ').next().filter(|_| mode.starts_with("100"));
        if let Ok(name) = utf8(name) {
            files.insert(name.to_owned(), id.map(str::to_owned));
        }
    }
    Ok(files)
}
