use super::Life;
use super::joined::{Joins, Read, State, Stopped, distance};
use crate::git::{self, GitError};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Clean rounds one after the other, where a file of a round can clash. Nothing of that file counts then: it stands as at
/// the start of the change, until a round read all of it on top of the files that count so far.
#[derive(Clone, Default)]
pub(super) struct Way<'a> {
    pub(super) state: State,
    pub(super) lives: Vec<&'a Life>,
    /// Each file that clashed, with the files that its next reader must have had.
    owed: BTreeMap<String, BTreeSet<String>>,
}

impl<'a> Way<'a> {
    /// These rounds bring this state with no file that clashes.
    pub(super) fn whole(lives: Vec<&'a Life>, state: State) -> Way<'a> {
        Way {
            state,
            lives,
            owed: BTreeMap::new(),
        }
    }
}

pub(super) struct Clash<'j, 'a> {
    pub(super) root: &'j Path,
    pub(super) joins: Joins<'j>,
    pub(super) reads: &'j [Read<'a>],
    pub(super) goal: &'j State,
    /// What each round starts on, beside the start of the change.
    starts: BTreeMap<String, State>,
    /// The new lines of each file of the change.
    lines: BTreeMap<String, usize>,
}

impl<'j, 'a> Clash<'j, 'a> {
    pub(super) fn new(
        root: &'j Path,
        joins: Joins<'j>,
        reads: &'j [Read<'a>],
        [start, head]: [&'j str; 2],
        goal: &'j State,
    ) -> Result<Self, GitError> {
        let mut starts = BTreeMap::new();
        for read in reads {
            let from = &read.round.start;
            if !starts.contains_key(from) {
                let state = super::joined::state(joins.objects, start, from)?;
                starts.insert(from.clone(), state);
            }
        }
        let edits = git::edits_between(root, start, head)?.into_iter();
        let lines = edits.map(|edit| (edit.path, edit.lines.map_or(0, |(added, _)| added)));
        Ok(Clash {
            lines: lines.collect(),
            root,
            joins,
            reads,
            goal,
            starts,
        })
    }

    /// The files that this state lacks, and their new lines.
    pub(super) fn left(&self, state: &State) -> (usize, usize) {
        let lacks = self
            .goal
            .iter()
            .filter(|(path, side)| state.get(*path) != Some(side));
        let lines = lacks.filter_map(|(path, _)| self.lines.get(&git::plain_path(path.as_bytes())));
        (distance(state, self.goal), lines.sum())
    }

    pub(super) fn is_whole(&self, way: &Way) -> bool {
        way.owed.is_empty() && way.state == *self.goal
    }

    /// The way with this round behind it, or none when the round brings nothing that counts.
    fn with(&mut self, way: &Way<'a>, read: &Read<'a>) -> Option<Way<'a>> {
        let from = self.starts.get(&read.round.start)?;
        let mut next = way.clone();
        let (mut kept, mut left) = (false, Vec::new());
        for file in &read.files {
            let path = &file.path;
            let at_start = read.moved.get(path).unwrap_or(&file.before);
            let now = way.state.get(path).unwrap_or(at_start);
            let after = match self.joins.side(&file.before, now, &file.after) {
                Ok(after) => Some(after).filter(|after| after != at_start),
                Err(Stopped::Conflict) => {
                    left.push(path);
                    continue;
                }
                Err(Stopped::Unknown) => return None,
            };
            if let Some(seen) = way.owed.get(path) {
                let is_same = |one: &String| from.get(one) == way.state.get(one);
                if is_same(path) && seen.iter().all(is_same) {
                    next.owed.remove(path);
                } else {
                    left.push(path);
                    continue;
                }
            }
            match after {
                Some(after) => next.state.insert(path.clone(), after),
                None => next.state.remove(path),
            };
            kept = true;
        }
        if !left.is_empty() && !kept {
            return None;
        }
        for path in &left {
            // With no line of it in the change, nobody would be asked to read it again.
            self.goal.get(*path)?;
            next.state.remove(*path);
        }
        let seen: BTreeSet<String> = next.state.keys().cloned().collect();
        for path in left {
            let owed = next.owed.entry(path.clone()).or_default();
            owed.extend(seen.iter().cloned());
        }
        next.lives.push(read.life);
        Some(next)
    }

    /// The nearest state to HEAD that clean rounds reach from here. Each step takes the round that helps most.
    pub(super) fn go_on(&mut self, mut way: Way<'a>) -> Way<'a> {
        loop {
            let far = self.left(&way.state);
            let mut best: Option<((usize, usize), Way<'a>)> = None;
            for read in self.reads.iter().filter(|read| !read.is_open) {
                if let Some(next) = self.with(&way, read) {
                    let left = self.left(&next.state);
                    if left < best.as_ref().map_or(far, |(least, _)| *least) {
                        best = Some((left, next));
                    }
                }
            }
            match best {
                Some((_, next)) => way = next,
                None => return way,
            }
        }
    }

    /// The ways that earlier lists of parts were cut from, each with the parts of its list that are clean now.
    pub(super) fn earlier(&mut self) -> Result<Vec<Way<'a>>, GitError> {
        let starts: Vec<&str> = self.starts.keys().map(String::as_str).collect();
        let words = git::unnamed_words(self.root, &starts)?;
        let mut lists: BTreeMap<&str, Vec<(usize, &Read<'a>)>> = BTreeMap::new();
        for read in self.reads.iter().filter(|read| !read.is_open) {
            let told = words.get(&read.round.start);
            if let Some((list, part)) = told.and_then(|told| told.rsplit_once(PART)) {
                let part = part.trim().parse().unwrap_or(usize::MAX);
                lists.entry(list).or_default().push((part, read));
            }
        }
        let mut ways = Vec::new();
        for (list, mut parts) in lists {
            parts.sort_by_key(|(part, _)| *part);
            let before = list.lines().filter_map(|line| {
                let (start, head) = line.strip_prefix(READ)?.split_once(' ')?;
                self.reads.iter().find(|read| {
                    let mut rounds = read.life.rounds.iter();
                    !read.is_open && rounds.any(|one| one.start == start && one.head == head)
                })
            });
            let order: Vec<&Read> = before
                .chain(parts.into_iter().map(|(_, read)| read))
                .collect();
            let mut way = Way::default();
            for read in order {
                way = self.with(&way, read).unwrap_or(way);
            }
            ways.push(way);
        }
        Ok(ways)
    }
}

const READ: &str = "read ";
const PART: &str = "\npart ";

/// A list of parts was cut at this commit, because files clash. Then only a reader of the part itself can end it.
/// Once such a part landed, its commit is a base like any other.
pub(super) fn is_cut_at(root: &Path, commit: &str) -> Result<bool, GitError> {
    let words = git::unnamed_words(root, &[commit])?;
    Ok(words.values().any(|words| words.contains(PART))
        && git::branches_with(root, commit)?
            .iter()
            .all(|branch| branch.contains(super::size::PART)))
}

/// The words of a commit that a part starts at. They only give the order: each round is looked up and joined again.
pub(super) fn words(lives: &[Life], part: usize) -> String {
    let rounds = lives.iter().filter_map(|life| life.rounds.last());
    let rows: Vec<String> = rounds
        .map(|round| format!("{READ}{} {}", round.start, round.head))
        .collect();
    format!("{}{PART}{part}", rows.join("\n"))
}
