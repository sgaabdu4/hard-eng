//! The versions of the files that pushed commits write, and their copies for the scanner.

use super::Base;
use crate::git::{self, Added, AddedLine, short};
use crate::plain;
use crate::report::Location;
use crate::tools::sha256_hex;
use crate::work::{CheckError, io};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// The files that the pushed commits write, copied to a folder of their own.
pub(super) struct Pushed {
    pub(super) added: Added,
    /// The name and the commit of the copy in the folder with that number.
    pub(super) copies: Vec<(String, String)>,
}

/// One version of a file, and its added lines, or none when they are not known.
pub(super) struct Version {
    pub(super) commit: String,
    pub(super) path: String,
    pub(super) bytes: Vec<u8>,
    pub(super) lines: Option<BTreeMap<u32, String>>,
}

impl Version {
    /// A scan of this version read each line that the other one adds.
    pub(super) fn holds(&self, other: &Version) -> bool {
        self.path == other.path
            && self.bytes == other.bytes
            && match (&self.lines, &other.lines) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(all), Some(some)) => some.keys().all(|line| all.contains_key(line)),
            }
    }
}

/// A commit, and what its files are compared with.
pub(super) struct Step {
    pub(super) from: Vec<String>,
    pub(super) commit: String,
}

impl Step {
    pub(super) fn whole(base: &Base, head: &str) -> Self {
        Self {
            from: vec![base.id.clone()],
            commit: head.to_owned(),
        }
    }

    /// Each commit since the base against its parents, so a secret that a later commit removes is found.
    pub(super) fn of(top: &Path, base: &Base, head: &str) -> Result<Vec<Self>, CheckError> {
        let empty = git::compared(top, git::EMPTY_TREE)?.from;
        let commits = git::commits(top, base.commit.as_deref(), head)?;
        let step = |(commit, mut from): (String, Vec<String>)| {
            if from.is_empty() {
                from.push(empty.clone());
            }
            Self { from, commit }
        };
        Ok(commits.into_iter().map(step).collect())
    }

    /// The files that the commit writes. Of a merge, the lines that no parent holds.
    pub(super) fn written(&self, top: &Path) -> Result<Vec<Version>, CheckError> {
        let mut parents = self.from.iter();
        let mut versions: Vec<Version> = Vec::new();
        if let Some(first) = parents.next() {
            for file in git::written_between(top, first, &self.commit)? {
                versions.push(Version {
                    commit: self.commit.clone(),
                    path: file.path,
                    bytes: file.bytes,
                    lines: file.lines.map(|lines| lines.into_iter().collect()),
                });
            }
        }
        for parent in parents {
            let mut others: BTreeMap<String, Option<BTreeSet<u32>>> =
                git::written_between(top, parent, &self.commit)?
                    .into_iter()
                    .map(|file| {
                        let lines = file.lines;
                        let numbers = lines.map(|all| all.into_iter().map(|one| one.0).collect());
                        (file.path, numbers)
                    })
                    .collect();
            versions.retain_mut(|version| match others.remove(&version.path) {
                None => false,
                Some(None) => true,
                Some(Some(other)) => match &mut version.lines {
                    Some(lines) => {
                        lines.retain(|line, _| other.contains(line));
                        !lines.is_empty()
                    }
                    None => true,
                },
            });
        }
        Ok(versions)
    }
}

/// The versions of the files that the steps write, each one time.
pub(super) fn written<'a>(
    top: &Path,
    steps: impl IntoIterator<Item = &'a Step>,
) -> Result<Vec<Version>, CheckError> {
    let mut versions: Vec<Version> = Vec::new();
    let mut known: BTreeMap<(String, String), usize> = BTreeMap::new();
    for step in steps {
        for version in step.written(top)? {
            let id = (version.path.clone(), sha256_hex(&version.bytes));
            match known.get(&id).and_then(|at| versions.get_mut(*at)) {
                Some(old) => match (&mut old.lines, version.lines) {
                    (Some(old), Some(more)) => old.extend(more),
                    (old, _) => *old = None,
                },
                None => {
                    known.insert(id, versions.len());
                    versions.push(version);
                }
            }
        }
    }
    Ok(versions)
}

impl Pushed {
    pub(super) fn write(folder: &Path, versions: Vec<Version>) -> Result<Self, CheckError> {
        let mut pushed = Pushed {
            added: Added {
                lines: Vec::new(),
                unknown: Vec::new(),
                known: std::collections::BTreeMap::new(),
            },
            copies: Vec::new(),
        };
        for (number, version) in versions.into_iter().enumerate() {
            pushed.copy(folder, number, version)?;
        }
        Ok(pushed)
    }

    pub(super) fn copy(
        &mut self,
        folder: &Path,
        number: usize,
        version: Version,
    ) -> Result<(), CheckError> {
        if version.lines.as_ref().is_some_and(BTreeMap::is_empty) {
            self.copies.push((version.path, version.commit));
            return Ok(());
        }
        let name = format!("{number}/{}", version.path);
        if !plain::is_inside(Path::new(&name)) {
            return Err(CheckError(format!(
                "{name} is not a path inside the project"
            )));
        }
        let target = folder.join(&name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(io)?;
        }
        fs::write(target, version.bytes).map_err(io)?;
        match version.lines {
            Some(lines) => self
                .added
                .lines
                .extend(lines.into_iter().map(|(line, text)| AddedLine {
                    path: name.clone(),
                    line,
                    text,
                })),
            None => self.added.unknown.push(name),
        }
        self.copies.push((version.path, version.commit));
        Ok(())
    }

    /// A finding of the scanner with the name in the project and the commit that wrote it.
    pub(super) fn line(&self, place: &Location) -> String {
        let found = place.file.split_once('/').and_then(|(number, _)| {
            let number: usize = number.parse().ok()?;
            self.copies.get(number)
        });
        let (path, commit) = found.map_or((place.file.as_str(), ""), |(path, commit)| {
            (path.as_str(), short(commit))
        });
        let line = place
            .line
            .map_or_else(String::new, |line| format!(":{line}"));
        let rule = place.rule.as_deref().unwrap_or_default();
        format!("{}{line} {rule} in commit {commit}", plain::one_line(path))
    }
}
