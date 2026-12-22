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
    Replay { commit: String, file: String },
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    FailedByTest,
    Passed,
    DidNotStart,
    NotListed,
    Skipped,
    TimedOut,
    NotRun,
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
    let answer = match trace(row) {
        Trace::NotInHead => {
            faults.push(Fault::TestNotInHead);
            None
        }
        Trace::AtBase if row.base_row.is_some() => Some(Choice::Settled),
        Trace::AtBase => {
            faults.push(Fault::TestNotNew);
            None
        }
        Trace::New { replay: None } => {
            faults.push(Fault::NoFixAfterStart);
            None
        }
        Trace::New { replay } => replay,
        Trace::LinkBroken => None,
        Trace::Sources(files) => {
            faults.push(Fault::SourceNotKnown(files));
            None
        }
    };
    faults.extend(link_faults(row));
    if row.fixes.is_empty() {
        faults.push(Fault::NoFixPath);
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

enum Trace {
    NotInHead,
    AtBase,
    New { replay: Option<Choice> },
    LinkBroken,
    Sources(Vec<String>),
}

fn trace(row: &Row) -> Trace {
    let mut file = &row.test.file;
    let head = row.commits.last().map_or(&row.base.holders, |c| &c.holders);
    if !head.contains(file) {
        return Trace::NotInHead;
    }
    let mut replay = None;
    for (parent, before, commit) in steps(row).rev() {
        if commit.parents != [parent] {
            return Trace::LinkBroken;
        }
        if !before.contains(file) {
            let ended: Vec<&String> = before.difference(&commit.holders).collect();
            match ended.as_slice() {
                [] => return Trace::New { replay },
                [old] => file = old,
                _ => return Trace::Sources(ended.into_iter().cloned().collect()),
            }
        }
        if !commit.changes.is_disjoint(&row.fixes) {
            replay = Some(Choice::Replay {
                commit: parent.into(),
                file: file.clone(),
            });
        }
    }
    Trace::AtBase
}

fn steps(
    row: &Row,
) -> impl DoubleEndedIterator<Item = (&str, &BTreeSet<String>, &Commit)> + use<'_> {
    row.commits.iter().enumerate().map(|(at, commit)| {
        let before = at.checked_sub(1).and_then(|before| row.commits.get(before));
        let (id, holders) = before.map_or((&row.base.id, &row.base.holders), |before| {
            (&before.id, &before.holders)
        });
        (id.as_str(), holders, commit)
    })
}

fn link_faults(row: &Row) -> Vec<Fault> {
    let mut not_one = Vec::new();
    let mut other = Vec::new();
    for (parent, _, commit) in steps(row) {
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

pub fn prove(replay: Run, head: Run) -> State {
    let sides = [
        (Side::Replay, replay, Run::FailedByTest),
        (Side::Head, head, Run::Passed),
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
