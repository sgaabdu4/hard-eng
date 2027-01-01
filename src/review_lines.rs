use crate::forms;
use crate::git::{self, Between, GitError, MergeBaseError, TreeJoin};
use crate::review::{Changed, FileState};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;
use std::path::Path;

/// The files of the newest read head, in the form that `review::Loop` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundLines {
    pub files: BTreeMap<String, FileState>,
    /// Files whose lines Git cannot show; `review::decide` would count a line of such a file as base.
    pub unknown: BTreeSet<String>,
    /// Whether the newest read head has another merge base with the base commit than the first one.
    pub rebased: bool,
    /// Whether Git cannot replay the change of the first read head onto the newest merge base; then each branch line is a repair line.
    pub origin_unknown: bool,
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

/// Each tree of round 1's change replayed on a newer base, kept for one command, which reads the lines more than once.
#[derive(Debug, Clone, Default)]
pub struct Replays(RefCell<BTreeMap<[String; 3], Option<String>>>);

impl Replays {
    fn tree(&self, root: &Path, sides: [&str; 3]) -> Option<String> {
        let key = sides.map(str::to_owned);
        let kept = self.0.borrow().get(&key).cloned();
        kept.unwrap_or_else(|| {
            let tree = replayed(root, sides);
            self.0.borrow_mut().insert(key, tree.clone());
            tree
        })
    }
}

/// `heads` are the commits that the read rounds saw, the oldest first; a carried round gives none.
pub fn round_lines(root: &Path, base: &str, heads: &[&str]) -> Result<RoundLines, Vec<Fault>> {
    round_lines_kept(root, base, heads, &Replays::default())
}

/// As `round_lines`, with the replays that this command already made.
pub fn round_lines_kept(
    root: &Path,
    base: &str,
    heads: &[&str],
    replays: &Replays,
) -> Result<RoundLines, Vec<Fault>> {
    let bases = merge_bases(root, base, heads)?;
    let (Some((newest, earlier)), Some(newest_base)) = (heads.split_last(), bases.last()) else {
        return Err(vec![Fault::NoHead]);
    };
    let rebased = bases.first() != bases.last();
    let since = match (earlier.first(), bases.first()) {
        (Some(first), _) if !rebased => Some((*first).to_owned()),
        (Some(first), Some(first_base)) => replays.tree(root, [first_base, newest_base, first]),
        _ => None,
    };
    let origin_unknown = rebased && since.is_none();
    let unread = |place: usize| move |_: GitError| vec![Fault::Unread(head(place))];
    let last = earlier.len();
    let mut unknown = BTreeSet::new();
    let mut changed: BTreeMap<String, Changed> = BTreeMap::new();
    let mut has_lines = BTreeSet::new();
    for (path, change) in git::added_between(root, newest_base, newest).map_err(unread(last))? {
        let branch = match change {
            Between::Added(lines) => {
                has_lines.insert(path.clone());
                numbers(&lines)
            }
            Between::Deleted => BTreeSet::new(),
            Between::Unknown => {
                unknown.insert(path.clone());
                BTreeSet::new()
            }
        };
        let repair = if origin_unknown {
            branch.clone()
        } else {
            BTreeSet::new()
        };
        changed.insert(path, Changed { branch, repair });
    }
    if let Some(first) = since {
        let since_first =
            git::added_between_matching(root, &first, newest, |path| has_lines.contains(path));
        for (path, change) in since_first.map_err(unread(last))? {
            let Some(file) = changed.get_mut(&path) else {
                continue;
            };
            if let Between::Added(lines) = change {
                file.repair = numbers(&lines);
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
        origin_unknown,
    })
}

/// The tree of the first read head's change on the newest merge base, where Git replays it with no conflict.
fn replayed(root: &Path, sides: [&str; 3]) -> Option<String> {
    let objects = git::ObjectGit::open(root).ok()?;
    match objects.join_read(objects.empty_tree(), sides) {
        Ok(TreeJoin::Tree(tree)) => Some(tree),
        Ok(TreeJoin::Conflict) | Err(_) => None,
    }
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
