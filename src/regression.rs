use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub test: Test,
    pub fixes: BTreeSet<String>,
    pub base_row: Option<BaseRow>,
    pub base: Base,
    pub commits: Vec<Commit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Test {
    pub file: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseRow {
    pub test: Test,
    pub fixes: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    pub id: String,
    pub holders: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub changes: BTreeSet<String>,
    pub holders: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub id: String,
    pub choice: Choice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Replay {
        commit: String,
        name: String,
        replay_file: String,
        head_file: String,
    },
    Settled,
    Faulty(Vec<Fault>),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    FixNeverChanged(Vec<String>),
    TestNotInHead,
    TestNotNew,
    NoFixAfterStart,
    NotOneParent(Vec<String>),
    OtherParent(Vec<String>),
    SourceNotKnown(Vec<String>),
    NoFixPath,
    EmptyFact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// The report says that this test ran and its own check failed; never a crash or a setup error.
    FailedByTest,
    Passed,
    /// Also a crash, an import error or a setup error.
    DidNotStart,
    NotListed,
    Skipped,
    TimedOut,
    NotRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Runs {
    pub replay: Run,
    pub head: Run,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Replay,
    Head,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Proved,
    Failed(Vec<(Side, Run)>),
    Owed(Vec<Side>),
}

pub fn lines(rows: &[Row]) -> Vec<Line> {
    rows.iter()
        .map(|row| Line {
            id: row.id.clone(),
            choice: choose(row),
        })
        .collect()
}

pub fn choose(row: &Row) -> Choice {
    let mut faults = Vec::new();
    let mut answer = None;
    let head = row.commits.last().map_or(&row.base.holders, |c| &c.holders);
    if head.contains(&row.test.file) {
        let walk = walk(row, &row.test.file, row.commits.len());
        match walk.stop {
            Stop::AtBase(file) if is_unchanged(row, file) => answer = Some(Choice::Settled),
            Stop::Start(_) if walk.replay.is_some() => answer = walk.replay,
            stop => {
                if let Stop::Sources(_, files) = &stop {
                    faults.push(Fault::SourceNotKnown(
                        files.iter().copied().cloned().collect(),
                    ));
                }
                faults.extend(proved_by_every_reading(row, stop));
            }
        }
    } else {
        faults.push(Fault::TestNotInHead);
    }
    faults.extend(link_faults(row));
    if row.fixes.is_empty() {
        faults.push(Fault::NoFixPath);
    }
    if required(row).any(str::is_empty) {
        faults.push(Fault::EmptyFact);
    }
    if faults.is_empty() && answer == Some(Choice::Settled) {
        return Choice::Settled;
    }
    let never: Vec<String> = row
        .fixes
        .iter()
        .filter(|path| !row.commits.iter().any(|c| c.changes.contains(*path)))
        .cloned()
        .collect();
    if !never.is_empty() {
        faults.push(Fault::FixNeverChanged(never));
    }
    faults.sort();
    match answer {
        Some(answer) if faults.is_empty() => answer,
        _ => Choice::Faulty(faults),
    }
}

fn required(row: &Row) -> impl Iterator<Item = &str> {
    [&row.id, &row.test.file, &row.test.name, &row.base.id]
        .into_iter()
        .chain(row.commits.iter().map(|commit| &commit.id))
        .map(String::as_str)
}

fn is_unchanged(row: &Row, file: &String) -> bool {
    row.base_row.as_ref().is_some_and(|old| {
        old.test.name == row.test.name && old.fixes == row.fixes && old.test.file == *file
    })
}

struct Walk<'a> {
    stop: Stop<'a>,
    replay: Option<Choice>,
}

enum Stop<'a> {
    AtBase(&'a String),
    Start(usize),
    Sources(usize, Vec<&'a String>),
    NotKnown,
}

fn walk<'a>(row: &'a Row, file: &'a String, commits: usize) -> Walk<'a> {
    let mut file = file;
    let mut replay = None;
    let mut stop = None;
    for (at, step) in steps(row).enumerate().take(commits).rev() {
        match step.commit.parents.as_slice() {
            [only] if only == step.parent => {}
            [] => {
                stop = Some(Stop::Start(at));
                break;
            }
            _ => {
                stop = Some(Stop::NotKnown);
                break;
            }
        }
        if !step.before.contains(file) {
            let ended: Vec<&String> = step.before.difference(&step.commit.holders).collect();
            match ended.as_slice() {
                [] => {
                    stop = Some(Stop::Start(at));
                    break;
                }
                [old] => file = old,
                _ => {
                    stop = Some(Stop::Sources(at, ended));
                    break;
                }
            }
        }
        if !step.commit.changes.is_disjoint(&row.fixes) {
            replay = Some(Choice::Replay {
                commit: step.parent.into(),
                name: row.test.name.clone(),
                replay_file: file.clone(),
                head_file: row.test.file.clone(),
            });
        }
    }
    Walk {
        stop: stop.unwrap_or(Stop::AtBase(file)),
        replay,
    }
}

fn proved_by_every_reading<'a>(row: &'a Row, stop: Stop<'a>) -> Option<Fault> {
    let mut pending = vec![stop];
    let mut read = BTreeSet::new();
    let mut proved = None;
    while let Some(stop) = pending.pop() {
        let fault = match stop {
            Stop::Sources(at, files) => {
                for file in files {
                    if read.insert((at, file)) {
                        pending.push(walk(row, file, at).stop);
                    }
                }
                continue;
            }
            Stop::AtBase(file) if is_unchanged(row, file) => None,
            Stop::AtBase(_) => Some(Fault::TestNotNew),
            Stop::Start(at) if is_fixed_after(row, at) => None,
            Stop::Start(_) => Some(Fault::NoFixAfterStart),
            Stop::NotKnown => None,
        };
        let fault = fault?;
        if *proved.get_or_insert_with(|| fault.clone()) != fault {
            return None;
        }
    }
    proved
}

fn is_fixed_after(row: &Row, start: usize) -> bool {
    row.commits
        .iter()
        .skip(start + 1)
        .any(|commit| !commit.changes.is_disjoint(&row.fixes))
}

struct Step<'a> {
    parent: &'a str,
    before: &'a BTreeSet<String>,
    commit: &'a Commit,
}

fn steps(row: &Row) -> impl DoubleEndedIterator<Item = Step<'_>> + ExactSizeIterator {
    row.commits.iter().enumerate().map(|(at, commit)| {
        let before = at.checked_sub(1).and_then(|before| row.commits.get(before));
        let (parent, before) = before.map_or((&row.base.id, &row.base.holders), |before| {
            (&before.id, &before.holders)
        });
        Step {
            parent,
            before,
            commit,
        }
    })
}

fn link_faults(row: &Row) -> Vec<Fault> {
    let mut not_one = Vec::new();
    let mut other = Vec::new();
    for Step { parent, commit, .. } in steps(row) {
        match commit.parents.as_slice() {
            [only] if only == parent => {}
            [_] => other.push(commit.id.clone()),
            _ => not_one.push(commit.id.clone()),
        }
    }
    let mut faults = Vec::new();
    if !not_one.is_empty() {
        faults.push(Fault::NotOneParent(not_one));
    }
    if !other.is_empty() {
        faults.push(Fault::OtherParent(other));
    }
    faults
}

pub fn prove(runs: Runs) -> State {
    let sides = [
        (Side::Replay, runs.replay, Run::FailedByTest),
        (Side::Head, runs.head, Run::Passed),
    ];
    let mut wrong = Vec::new();
    let mut missing = Vec::new();
    for (side, run, wanted) in sides {
        if run == Run::NotRun {
            missing.push(side);
        } else if run != wanted {
            wrong.push((side, run));
        }
    }
    if !wrong.is_empty() {
        State::Failed(wrong)
    } else if !missing.is_empty() {
        State::Owed(missing)
    } else {
        State::Proved
    }
}
