use super::{Life, Record, Round, stored::open_points};
use crate::git::{GitError, ObjectGit, Side, Sides};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The files that differ from the start of the change.
pub(super) type State = BTreeMap<String, Side>;

/// Past these numbers the search ends, and the change counts as not read.
const MOST_STATES: usize = 4_000;
const MOST_JOINS: usize = 200;

/// The last round of a stored life, as the files that it changed.
struct Read<'a> {
    life: &'a Life,
    round: &'a Round,
    files: Vec<Sides>,
    /// It left a must-fix point open.
    is_open: bool,
    /// What the files of the round are at the start of the change, where that is another commit than its own.
    moved: State,
}

/// What clean rounds reach from the start of a change, when Git's own join puts one read diff on the other.
#[derive(Default)]
pub(super) struct Reached<'a> {
    /// Each state, with the state and the round before it.
    came: BTreeMap<State, Option<(State, &'a Life)>>,
    goal: State,
    /// The search ended at its limit before it reached HEAD.
    pub(super) is_cut: bool,
}

impl Reached<'_> {
    /// Each line of the change was read.
    pub(super) fn is_whole(&self) -> bool {
        self.came.contains_key(&self.goal)
    }

    /// The rounds that are together the change.
    pub(super) fn lives(&self) -> Vec<Life> {
        let mut lives = Vec::new();
        let mut at = &self.goal;
        while let Some(Some((before, life))) = self.came.get(at) {
            lives.push((*life).clone());
            at = before;
        }
        lives.reverse();
        lives
    }

    /// The state that lacks the fewest files of the change.
    pub(super) fn nearest(&self) -> State {
        let states = self.came.keys();
        let nearest = states.min_by_key(|state| distance(state, &self.goal));
        nearest.cloned().unwrap_or_default()
    }

    /// The files in which that state is not the change.
    pub(super) fn unread(&self) -> BTreeSet<String> {
        let nearest = self.nearest();
        let paths = nearest.keys().chain(self.goal.keys());
        paths
            .filter(|path| nearest.get(*path) != self.goal.get(*path))
            .cloned()
            .collect()
    }

    /// Each line from the start of the change to this commit was read.
    pub(super) fn holds(
        &self,
        objects: &ObjectGit,
        start: &str,
        commit: &str,
    ) -> Result<bool, GitError> {
        Ok(self.came.contains_key(&state(objects, start, commit)?))
    }
}

pub(super) fn state(objects: &ObjectGit, from: &str, to: &str) -> Result<State, GitError> {
    let files = objects.sides_between(from, to)?;
    Ok(files
        .into_iter()
        .map(|file| (file.path, file.after))
        .collect())
}

/// The rounds that share a file with the change, or with another such round: a part can write a file that a later
/// part removes.
fn beside<'a>(
    objects: &ObjectGit,
    records: &'a [Record],
    start: &str,
    goal: &State,
) -> Result<Vec<Read<'a>>, GitError> {
    let mut waiting = Vec::new();
    for life in records.iter().flat_map(|record| &record.lives) {
        // Git can have lost the commits of an old round.
        if let Some(round) = life.rounds.last()
            && let Ok(files) = objects.sides_between(&round.start, &round.head)
        {
            waiting.push(Read {
                life,
                round,
                files,
                is_open: open_points(life).map_or(true, |points| points > 0),
                moved: State::new(),
            });
        }
    }
    let mut paths: BTreeSet<String> = goal.keys().cloned().collect();
    let mut found: Vec<Read> = Vec::new();
    loop {
        let (near, far): (Vec<Read>, Vec<Read>) = waiting
            .into_iter()
            .partition(|read| read.files.iter().any(|file| paths.contains(&file.path)));
        if near.is_empty() {
            break;
        }
        paths.extend(
            near.iter()
                .flat_map(|read| &read.files)
                .map(|file| file.path.clone()),
        );
        found.extend(near);
        waiting = far;
    }
    let mut starts: BTreeMap<&str, State> = BTreeMap::new();
    for read in &mut found {
        let from = read.round.start.as_str();
        if !starts.contains_key(from) {
            starts.insert(from, state(objects, from, start)?);
        }
        if let Some(moved) = starts.get(from) {
            let own = read.files.iter().filter_map(|file| {
                let side = moved.get(&file.path)?;
                Some((file.path.clone(), side.clone()))
            });
            read.moved = own.collect();
        }
    }
    Ok(found)
}

struct Joins<'a> {
    objects: &'a ObjectGit,
    empty: String,
    known: BTreeMap<[Side; 3], Option<Side>>,
    is_full: bool,
}

/// Why a round reaches no next state.
enum Stopped {
    Conflict,
    /// Git cannot say, or the search is too long.
    Unknown,
}

impl Joins<'_> {
    fn side(&mut self, before: &Side, now: &Side, after: &Side) -> Result<Side, Stopped> {
        if now == before || now == after {
            return Ok(after.clone());
        }
        let key = [before, now, after].map(Side::clone);
        if !self.known.contains_key(&key) {
            if self.known.len() == MOST_JOINS {
                self.is_full = true;
                return Err(Stopped::Unknown);
            }
            let joined = self.objects.join_side(&self.empty, [before, now, after]);
            let joined = joined.map_err(|_| Stopped::Unknown)?;
            self.known.insert(key.clone(), joined);
        }
        let joined = self.known.get(&key).cloned().flatten();
        joined.ok_or(Stopped::Conflict)
    }

    fn next(&mut self, state: &State, read: &Read) -> Result<State, Stopped> {
        let mut next = state.clone();
        for file in &read.files {
            let at_start = read.moved.get(&file.path).unwrap_or(&file.before);
            let now = state.get(&file.path).unwrap_or(at_start);
            let after = self.side(&file.before, now, &file.after)?;
            if after == *at_start {
                next.remove(&file.path);
            } else {
                next.insert(file.path.clone(), after);
            }
        }
        Ok(next)
    }
}

/// The files in which two states differ.
fn changed<'a>(state: &'a State, next: &'a State) -> BTreeSet<&'a str> {
    let paths = state.keys().chain(next.keys());
    paths
        .filter(|path| state.get(*path) != next.get(*path))
        .map(String::as_str)
        .collect()
}

/// The round changes each of these files.
fn holds(read: &Read, paths: &BTreeSet<&str>) -> bool {
    paths
        .iter()
        .all(|path| read.files.iter().any(|file| file.path == *path))
}

/// The number of files in which two states differ.
fn distance(state: &State, goal: &State) -> usize {
    let other = state
        .iter()
        .filter(|(path, side)| goal.get(*path) != Some(side));
    let lacking = goal.keys().filter(|path| !state.contains_key(*path));
    other.count() + lacking.count()
}

/// A part with an open must-fix point reaches nothing, also when another round found the same part clean.
pub(super) fn reached<'a>(
    root: &Path,
    records: &'a [Record],
    start: &str,
    head: &str,
) -> Result<Reached<'a>, GitError> {
    let Ok(objects) = ObjectGit::open(root) else {
        return Ok(Reached::default());
    };
    let goal = state(&objects, start, head)?;
    let reads = beside(&objects, records, start, &goal)?;
    let mut joins = Joins {
        objects: &objects,
        empty: objects.empty_tree().to_owned(),
        known: BTreeMap::new(),
        is_full: false,
    };
    let mut waiting = BTreeSet::from([(goal.len(), State::new())]);
    let mut found = Reached {
        came: BTreeMap::from([(State::new(), None)]),
        goal,
        is_cut: false,
    };
    let (open, clean): (Vec<&Read>, Vec<&Read>) = reads.iter().partition(|read| read.is_open);
    // The state nearest to HEAD goes first.
    while let Some((_, state)) = waiting.pop_first() {
        let mut nexts = BTreeMap::new();
        for read in &clean {
            if let Ok(next) = joins.next(&state, read) {
                nexts.insert(next, read.life);
            }
        }
        for (next, life) in nexts {
            if found.came.contains_key(&next) {
                continue;
            }
            // An open round can reach this state only when it holds each file that the step changes.
            let changed = changed(&state, &next);
            let mut is_open = false;
            for read in open.iter().filter(|read| holds(read, &changed)) {
                match joins.next(&state, read) {
                    Ok(other) => is_open |= other == next,
                    // Without its answer the open round could reach the state that the clean one reaches.
                    Err(Stopped::Unknown) => {
                        found.is_cut = joins.is_full;
                        return Ok(found);
                    }
                    Err(Stopped::Conflict) => {}
                }
            }
            if is_open {
                continue;
            }
            waiting.insert((distance(&next, &found.goal), next.clone()));
            found.came.insert(next, Some((state.clone(), life)));
        }
        if found.is_whole() || found.came.len() > MOST_STATES {
            break;
        }
    }
    found.is_cut = !found.is_whole() && (joins.is_full || found.came.len() > MOST_STATES);
    Ok(found)
}
