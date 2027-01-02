use crate::git::{DIFF_OPTIONS, GitError, blobs, git, split_nul};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

struct Rename {
    id: String,
    from: String,
    to: String,
}

/// The files that Git calls renamed from `base` to `tree`. Git is asked once, when a rule first needs it.
pub(crate) struct Renames<'a> {
    root: &'a Path,
    base: &'a str,
    /// The tree of the work tree. With none, nothing is renamed.
    tree: Option<&'a str>,
    found: OnceCell<Vec<Rename>>,
}

impl<'a> Renames<'a> {
    pub(crate) fn new(root: &'a Path, base: &'a str, tree: Option<&'a str>) -> Renames<'a> {
        Renames {
            root,
            base,
            tree,
            found: OnceCell::new(),
        }
    }

    fn all(&self) -> Result<&[Rename], GitError> {
        if let Some(found) = self.found.get() {
            return Ok(found);
        }
        let Some(tree) = self.tree else {
            return Ok(&[]);
        };
        let found = asked(self.root, self.base, tree)?;
        Ok(self.found.get_or_init(|| found))
    }

    /// The old path of each file in `wanted` that was renamed.
    pub(crate) fn sources(
        &self,
        wanted: &BTreeSet<&str>,
    ) -> Result<BTreeMap<String, String>, GitError> {
        let moved = self.all()?.iter();
        Ok(moved
            .filter(|one| wanted.contains(one.to.as_str()))
            .map(|one| (one.to.clone(), one.from.clone()))
            .collect())
    }

    /// The old path and the text at the base of each file in `wanted` that was renamed.
    pub(crate) fn with_texts(
        &self,
        wanted: &BTreeSet<&str>,
    ) -> Result<BTreeMap<String, (String, Option<String>)>, GitError> {
        let moved: Vec<&Rename> = self
            .all()?
            .iter()
            .filter(|one| wanted.contains(one.to.as_str()))
            .collect();
        let ids: Vec<&str> = moved.iter().map(|one| one.id.as_str()).collect();
        // A base text that cannot be read holds no old finding.
        let olds = blobs(self.root, &ids).unwrap_or_default();
        let mut olds = olds.into_iter().map(|blob| String::from_utf8(blob).ok());
        Ok(moved
            .into_iter()
            .map(|one| (one.to.clone(), (one.from.clone(), olds.next().flatten())))
            .collect())
    }
}

/// The path and the text at `base` of each file in `wanted` that Git calls renamed in `tree`.
pub(crate) fn renamed(
    root: &Path,
    base: &str,
    tree: &str,
    wanted: &BTreeSet<&str>,
) -> Result<BTreeMap<String, (String, Option<String>)>, GitError> {
    Renames::new(root, base, Some(tree)).with_texts(wanted)
}

fn asked(root: &Path, base: &str, tree: &str) -> Result<Vec<Rename>, GitError> {
    let options = [
        "diff",
        "--raw",
        "-z",
        "--find-renames=50%",
        "-l1000",
        "--diff-filter=R",
    ];
    let out = git(
        root,
        &[&options, &DIFF_OPTIONS[1..], &[base, tree, "--"]].concat(),
        None,
    )?;
    let words = split_nul(&out)?;
    let read = |record: &[String]| {
        let found = match record {
            [meta, from, to] if meta.contains(" R") => meta.split(' ').nth(2).map(|id| Rename {
                id: id.to_owned(),
                from: from.clone(),
                to: to.clone(),
            }),
            _ => None,
        };
        found.ok_or_else(|| {
            GitError(format!(
                "git diff printed a rename that cannot be read: {record:?}"
            ))
        })
    };
    words.chunks(3).map(read).collect()
}
