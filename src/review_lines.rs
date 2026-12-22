use crate::forms;
use crate::git::{self, Between, GitError, MergeBaseError};
use crate::review::{Changed, FileState};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::num::NonZeroU32;
use std::path::Path;

/// The files of the newest read head, in the form that `review::Loop` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundLines {
    files: BTreeMap<String, FileState>,
    unknown: BTreeSet<String>,
    rebased: bool,
}

impl RoundLines {
    pub fn files(&self) -> &BTreeMap<String, FileState> {
        &self.files
    }

    /// Files whose lines Git cannot show; `review::decide` would count a line of such a file as base.
    pub fn unknown(&self) -> &BTreeSet<String> {
        &self.unknown
    }

    /// Whether the newest read head has another merge base with the base commit than the first one.
    pub fn rebased(&self) -> bool {
        self.rebased
    }
}

/// The read heads count from 1, the oldest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commit {
    Base,
    Head(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    NoRepository,
    NoHead,
    BadName(Commit),
    NotLocal(Commit),
    NoMergeBase(Commit),
    SeveralMergeBases(Commit),
    Unread(Commit),
}

impl fmt::Display for Commit {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Commit::Base => out.write_str("the base commit"),
            Commit::Head(place) => write!(out, "read head {place}"),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Fault::NoRepository => out.write_str("git cannot read a repository in this folder"),
            Fault::NoHead => out.write_str("no read head is given"),
            Fault::BadName(commit) => {
                write!(
                    out,
                    "{commit} is not named by 40 or 64 lower-case hex digits"
                )
            }
            Fault::NotLocal(commit) => {
                write!(out, "the local store gives no commit for {commit}")
            }
            Fault::NoMergeBase(commit) => {
                write!(out, "{commit} and the base commit share no commit")
            }
            Fault::SeveralMergeBases(commit) => {
                write!(
                    out,
                    "{commit} and the base commit have more than one merge base"
                )
            }
            Fault::Unread(commit) => write!(out, "git cannot show the change of {commit}"),
        }
    }
}

impl std::error::Error for Fault {}

/// `heads` are the commits that the read rounds saw, the oldest first; a carried round gives none.
pub fn round_lines(root: &Path, base: &str, heads: &[&str]) -> Result<RoundLines, Vec<Fault>> {
    let bases = merge_bases(root, base, heads)?;
    let (Some((newest, earlier)), Some(newest_base)) = (heads.split_last(), bases.last()) else {
        return Err(vec![Fault::NoHead]);
    };
    let rebased = bases.first() != bases.last();
    let unread = |place: usize| move |_: GitError| vec![Fault::Unread(head(place))];
    let last = earlier.len();
    let mut unknown = BTreeSet::new();
    let mut changed: BTreeMap<String, Changed> = BTreeMap::new();
    let mut has_lines = BTreeSet::new();
    for (path, change) in git::added_between(root, newest_base, newest).map_err(unread(last))? {
        let branch = match change {
            Between::Added(lines) => {
                if !rebased || !lines.is_empty() {
                    has_lines.insert(path.clone());
                }
                numbers(&lines)
            }
            Between::Deleted => BTreeSet::new(),
            Between::Unknown => {
                unknown.insert(path.clone());
                BTreeSet::new()
            }
        };
        let repair = BTreeSet::new();
        changed.insert(path, Changed { branch, repair });
    }
    if let Some(first) = earlier.first() {
        let since_first =
            git::added_between_matching(root, first, newest, |path| has_lines.contains(path));
        for (path, change) in since_first.map_err(unread(last))? {
            let Some(file) = changed.get_mut(&path) else {
                continue;
            };
            if let Between::Added(lines) = change {
                file.repair = numbers(&lines);
                if rebased {
                    file.repair.retain(|line| file.branch.contains(line));
                }
            } else {
                *file = Changed::default();
                unknown.insert(path);
            }
        }
    }
    let mut files: BTreeMap<String, FileState> = changed
        .into_iter()
        .map(|(path, file)| (path, FileState::Changed(file)))
        .collect();
    for (place, (seen, base)) in earlier.iter().zip(&bases).enumerate() {
        for path in git::paths_between(root, base, seen).map_err(unread(place))? {
            files.entry(path).or_insert(FileState::Left);
        }
    }
    Ok(RoundLines {
        files,
        unknown,
        rebased,
    })
}

/// The merge base of the base commit with each read head, or every fault of the given commits.
fn merge_bases(root: &Path, base: &str, heads: &[&str]) -> Result<Vec<String>, Vec<Fault>> {
    let mut faults = vec![];
    let repository = git::repository(root).is_ok();
    if !repository {
        faults.push(Fault::NoRepository);
    }
    if heads.is_empty() {
        faults.push(Fault::NoHead);
    }
    let fault_of = |commit: Commit, id: &str| {
        if !forms::is_object_id(id) {
            Some(Fault::BadName(commit))
        } else if repository && git::resolve(root, id).ok().as_deref() != Some(id) {
            Some(Fault::NotLocal(commit))
        } else {
            None
        }
    };
    let base_fault = fault_of(Commit::Base, base);
    faults.extend(base_fault);
    let mut found = vec![];
    for (place, id) in heads.iter().enumerate() {
        let commit = head(place);
        if let Some(fault) = fault_of(commit, id) {
            faults.push(fault);
        } else if repository && base_fault.is_none() {
            match git::merge_base(root, base, id) {
                Ok(merge_base) => found.push(merge_base),
                Err(MergeBaseError::None) => faults.push(Fault::NoMergeBase(commit)),
                Err(MergeBaseError::Several) => faults.push(Fault::SeveralMergeBases(commit)),
                Err(MergeBaseError::BadCommit) => faults.push(Fault::BadName(commit)),
                Err(MergeBaseError::Git(_)) => faults.push(Fault::Unread(commit)),
            }
        }
    }
    if faults.is_empty() {
        Ok(found)
    } else {
        Err(faults)
    }
}

fn head(place: usize) -> Commit {
    Commit::Head(u32::try_from(place).map_or(u32::MAX, |place| place.saturating_add(1)))
}

fn numbers(lines: &[(u32, String)]) -> BTreeSet<NonZeroU32> {
    lines
        .iter()
        .filter_map(|(line, _)| NonZeroU32::new(*line))
        .collect()
}
