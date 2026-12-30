use super::clash::{self, Clash, Way};
use super::{Life, Record, Round, stored::open_points};
use crate::git::{self, GitError, ObjectGit, Side, Sides};
use crate::review::blocking_files;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The files that differ from the start of the change.
pub(super) type State = BTreeMap<String, Side>;

/// Past these numbers the search ends, and the change counts as not read.
const MOST_STATES: usize = 4_000;
const MOST_JOINS: usize = 200;

/// The last round of a stored life, as the files that it changed.
pub(super) struct Read<'a> {
    pub(super) life: &'a Life,
    pub(super) round: &'a Round,
    pub(super) files: Vec<Sides>,
    /// It left a must-fix point open.
    pub(super) is_open: bool,
    /// What the files of the round are at the start of the change, where that is another commit than its own.
    pub(super) moved: State,
}

/// What clean rounds reach from the start of a change, when Git's own join puts one read diff on the other.
#[derive(Default)]
pub(super) struct Reached<'a> {
    /// Each state, with the state and the round before it.
    came: BTreeMap<State, Option<(State, &'a Life)>>,
    goal: State,
    /// Where they come nearer than those states, because files that clash were read again or still wait for a reader.
    clash: Option<Clashed>,
    /// Rounds with an open must-fix point in a text that the change still has.
    pub(super) open: Vec<&'a Life>,
}

struct Clashed {
    is_whole: bool,
    state: State,
    lives: Vec<Life>,
}

impl<'a> Reached<'a> {
    /// Each line of the change was read.
    pub(super) fn is_whole(&self) -> bool {
        self.open.is_empty() && self.is_joined()
    }

    fn is_joined(&self) -> bool {
        self.came.contains_key(&self.goal) || self.clash.as_ref().is_some_and(|one| one.is_whole)
    }

    /// The rounds that are together the change.
    pub(super) fn lives(&self) -> Vec<Life> {
        match &self.clash {
            Some(clash) => clash.lives.clone(),
            None => self.way_to(&self.goal).into_iter().cloned().collect(),
        }
    }

    /// The words for the commits of the parts that are left, when the clean rounds clash.
    pub(super) fn words(&self) -> Option<&[Life]> {
        self.clash.as_ref().map(|clash| clash.lives.as_slice())
    }

    fn way_to<'s>(&'s self, mut at: &'s State) -> Vec<&'a Life> {
        let mut lives = Vec::new();
        while let Some(Some((before, life))) = self.came.get(at) {
            lives.push(*life);
            at = before;
        }
        lives.reverse();
        lives
    }

    /// The state that lacks the fewest files of the change.
    pub(super) fn nearest(&self) -> State {
        if let Some(clash) = &self.clash {
            return clash.state.clone();
        }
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

pub(super) struct Joins<'a> {
    pub(super) objects: &'a ObjectGit,
    empty: String,
    known: BTreeMap<[Side; 3], Option<Side>>,
}

/// Why a round reaches no next state.
pub(super) enum Stopped {
    Conflict,
    /// Git cannot say, or the search is too long.
    Unknown,
}

impl Joins<'_> {
    pub(super) fn side(
        &mut self,
        before: &Side,
        now: &Side,
        after: &Side,
    ) -> Result<Side, Stopped> {
        if now == before || now == after {
            return Ok(after.clone());
        }
        let key = [before, now, after].map(Side::clone);
        if !self.known.contains_key(&key) {
            if self.known.len() == MOST_JOINS {
                return Err(Stopped::Unknown);
            }
            let joined = self.objects.join_side(&self.empty, [before, now, after]);
            let joined = joined.map_err(|_| Stopped::Unknown)?;
            self.known.insert(key.clone(), joined);
        }
        let joined = self.known.get(&key).cloned().flatten();
        joined.ok_or(Stopped::Conflict)
    }

    /// The change has the line that an open point names, or all that the round of the point brought to its files.
    fn still_has_point(&mut self, root: &Path, read: &Read, goal: &State, ends: [&str; 2]) -> bool {
        let [start, head] = ends;
        let mut is_there = |file: &Sides| {
            goal.get(&file.path).is_some_and(|now| {
                match self.side(&file.before, now, &file.after) {
                    Ok(joined) => joined == *now,
                    Err(Stopped::Conflict) => false,
                    Err(Stopped::Unknown) => *now == file.after,
                }
            })
        };
        read.life.blocking().iter().any(|point| {
            let named = blocking_files(std::slice::from_ref(point));
            let is_named =
                |file: &&Sides| named.contains(git::plain_path(file.path.as_bytes()).as_str());
            let of_point: Vec<&Sides> = read.files.iter().filter(is_named).collect();
            let place = point.finding.place();
            let has_line = of_point.iter().any(|file| {
                let rows = |commit: &str| rows_of(root, commit, &file.path);
                let is_place = git::plain_path(file.path.as_bytes()) == place.file();
                let number = place.line().filter(|_| is_place);
                let Some(number) = number.and_then(|line| usize::try_from(line.get()).ok()) else {
                    return false;
                };
                let after = rows(&read.round.head);
                after.get(number - 1).is_some_and(|row| {
                    row.chars().any(char::is_alphanumeric)
                        && goal.contains_key(&file.path)
                        && rows(head).contains(row)
                        && ![start, &read.round.start]
                            .iter()
                            .any(|one| rows(one).contains(row))
                })
            });
            has_line
                || if of_point.is_empty() {
                    read.files.iter().all(&mut is_there)
                } else {
                    of_point.into_iter().all(&mut is_there)
                }
        })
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

/// The lines of a file at a commit, without the space around them. None of a file that is no text.
fn rows_of(root: &Path, commit: &str, file: &str) -> Vec<String> {
    let bytes = git::name_of(file).and_then(|name| git::file_at(root, commit, &name).ok()?);
    let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok());
    let rows = text.iter().flat_map(|text| text.lines());
    rows.map(|row| row.trim().to_owned()).collect()
}

/// The number of files in which two states differ.
pub(super) fn distance(state: &State, goal: &State) -> usize {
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
    // Each push comes here, and with no round to join there is nothing to ask Git.
    if !reads.is_empty() && clash::is_cut_at(root, start)? {
        return Ok(Reached {
            goal,
            ..Reached::default()
        });
    }
    let mut joins = Joins {
        objects: &objects,
        empty: git::empty_tree(root)?,
        known: BTreeMap::new(),
    };
    let mut waiting = BTreeSet::from([(goal.len(), State::new())]);
    let mut found = Reached {
        came: BTreeMap::from([(State::new(), None)]),
        goal,
        clash: None,
        open: Vec::new(),
    };
    for read in reads.iter().filter(|read| read.is_open) {
        if joins.still_has_point(root, read, &found.goal, [start, head]) {
            found.open.push(read.life);
        }
    }
    // The state nearest to HEAD goes first.
    while let Some((_, state)) = waiting.pop_first() {
        let (mut clean, mut open) = (BTreeMap::new(), BTreeSet::new());
        for read in &reads {
            match joins.next(&state, read) {
                Ok(next) if read.is_open => {
                    open.insert(next);
                }
                Ok(next) => {
                    clean.insert(next, read.life);
                }
                // Without its answer an open round could reach a state that a clean one reaches too.
                Err(Stopped::Unknown) if read.is_open => return Ok(found),
                Err(Stopped::Conflict | Stopped::Unknown) => {}
            }
        }
        for (next, life) in clean {
            if open.contains(&next) || found.came.contains_key(&next) {
                continue;
            }
            waiting.insert((distance(&next, &found.goal), next.clone()));
            found.came.insert(next, Some((state.clone(), life)));
        }
        if found.is_joined() || found.came.len() > MOST_STATES {
            break;
        }
    }
    if !found.is_joined() {
        found.clash = clashed(root, &found, joins, &reads, start)?;
    }
    Ok(found)
}

fn clashed<'a>(
    root: &Path,
    found: &Reached<'a>,
    joins: Joins,
    reads: &[Read<'a>],
    start: &str,
) -> Result<Option<Clashed>, GitError> {
    let mut clash = Clash::new(root, joins, reads, start, &found.goal)?;
    let state = found.nearest();
    let least = distance(&state, &found.goal);
    let mut ways = clash.earlier()?;
    ways.push(Way::default());
    ways.push(Way::whole(found.way_to(&state), state));
    let mut best: Option<(usize, Way)> = None;
    for way in ways {
        let way = clash.go_on(way);
        let left = distance(&way.state, &found.goal);
        if left < best.as_ref().map_or(least, |(left, _)| *left) {
            best = Some((left, way));
        }
    }
    Ok(best.map(|(_, way)| Clashed {
        is_whole: clash.is_whole(&way),
        state: way.state,
        lives: way.lives.into_iter().cloned().collect(),
    }))
}
