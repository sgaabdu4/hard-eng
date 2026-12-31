use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub id: String,
    pub test: TestFacts,
    pub fixes: BTreeSet<String>,
    pub base_row: Option<BaseRowFacts>,
    pub base: BaseFacts,
    /// Oldest first.
    pub commits: Vec<CommitFacts>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestFacts {
    pub file: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseRowFacts {
    pub test: TestFacts,
    pub fixes: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseFacts {
    pub id: String,
    /// Only the files that hold a test of this row's name.
    pub holders: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFacts {
    pub id: String,
    pub parents: Vec<String>,
    pub changes: BTreeSet<String>,
    /// Only the files that hold a test of this row's name.
    pub holders: BTreeSet<String>,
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
    SourceNotKnown(Vec<String>),
    NoFixPath,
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
    /// Its own check failed, and the same code gave another end when it ran again.
    NotSteady,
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
    /// The head with the fix files as at the base.
    Unfixed,
    Head,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Proved,
    Failed(Vec<(Side, Run)>),
    Owed(Vec<Side>),
}

pub fn choose(row: &Facts) -> Choice {
    let head = row.commits.last().map_or(&row.base.holders, |c| &c.holders);
    let walk = if head.contains(&row.test.file) {
        walk(row, &row.test.file, row.commits.len())
    } else {
        Walk {
            stop: Stop::NotInHead,
            replay: None,
            file: &row.test.file,
        }
    };
    let faults = proved_by_every_reading(row, &walk.stop);
    match (walk.stop, walk.replay) {
        (Stop::AtBase(_), _) if faults.is_empty() => Choice::Settled,
        (Stop::Start(_), Some(replay)) if faults.is_empty() => replay,
        _ => Choice::Faulty(faults),
    }
}

/// The commit that a test runs on when no commit before its fix holds it.
pub(crate) fn late_start<'a>(row: &'a Facts, choice: &Choice) -> Option<&'a str> {
    let is_late = *choice == Choice::Faulty(vec![Fault::NoFixAfterStart]);
    is_late.then(|| before_fix(row)).flatten()
}

/// The commit before the first change of a fix path since the base.
pub(crate) fn before_fix(row: &Facts) -> Option<&str> {
    steps(row)
        .find(|step| !step.commit.changes.is_disjoint(&row.fixes))
        .map(|step| step.parent)
}

/// The place of the commit that brought the test, and the file that held it there.
pub(crate) fn start(row: &Facts) -> Option<(usize, &str)> {
    let walk = walk(row, &row.test.file, row.commits.len());
    let Stop::Start(at) = walk.stop else {
        return None;
    };
    Some((at, walk.file))
}

/// The commit before the test and its fix, when one commit brought both. A later change of the same files then says
/// nothing about the fault.
pub(crate) fn before_early_fix(row: &Facts) -> Option<&str> {
    let Stop::Start(start) = walk(row, &row.test.file, row.commits.len()).stop else {
        return None;
    };
    let step = steps(row).nth(start)?;
    (!step.commit.changes.is_disjoint(&row.fixes)).then_some(step.parent)
}

fn is_unchanged(row: &Facts, file: &str) -> bool {
    row.base_row.as_ref().is_some_and(|old| {
        old.test.name == row.test.name && old.fixes == row.fixes && old.test.file == file
    })
}

struct Walk<'a> {
    stop: Stop<'a>,
    replay: Option<Choice>,
    /// The file that holds the test where the walk stopped.
    file: &'a str,
}

enum Stop<'a> {
    NotInHead,
    AtBase(&'a str),
    Start(usize),
    Sources(usize, Vec<&'a str>),
}

fn walk<'a>(row: &'a Facts, file: &'a str, commits: usize) -> Walk<'a> {
    let mut file = file;
    let mut replay = None;
    let mut stop = None;
    for (at, step) in steps(row).enumerate().take(commits).rev() {
        if step.commit.parents.is_empty() {
            stop = Some(Stop::Start(at));
            break;
        }
        if !step.before.contains(file) {
            let ended: Vec<&str> = step
                .before
                .difference(&step.commit.holders)
                .map(String::as_str)
                .collect();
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
                replay_file: file.into(),
                head_file: row.test.file.clone(),
            });
        }
    }
    Walk {
        stop: stop.unwrap_or(Stop::AtBase(file)),
        replay,
        file,
    }
}

fn proved_by_every_reading(row: &Facts, stop: &Stop) -> Vec<Fault> {
    let mut faults: Vec<Fault> = link_faults(row).into_iter().collect();
    if row.fixes.is_empty() {
        faults.push(Fault::NoFixPath);
    }
    match stop {
        Stop::NotInHead => {
            faults.push(Fault::TestNotInHead);
            faults.extend(fix_never_changed(row));
        }
        Stop::Start(_) => faults.extend(fix_never_changed(row)),
        Stop::Sources(_, files) => {
            let files = files.iter().map(|file| (*file).into()).collect();
            faults.push(Fault::SourceNotKnown(files));
        }
        Stop::AtBase(_) => {}
    }
    faults.extend(proved_by_every_begin(row, stop));
    faults.sort();
    faults
}

fn proved_by_every_begin(row: &Facts, stop: &Stop) -> Option<Fault> {
    let Stop::Sources(at, files) = stop else {
        return proved_by_begin(row, stop);
    };
    let mut pending: Vec<(usize, &str)> = files.iter().map(|file| (*at, *file)).collect();
    let mut read = BTreeSet::new();
    let mut proved = None;
    while let Some((at, file)) = pending.pop() {
        if !read.insert((at, file)) {
            continue;
        }
        let stop = walk(row, file, at).stop;
        if let Stop::Sources(at, files) = stop {
            pending.extend(files.into_iter().map(|file| (at, file)));
            continue;
        }
        let fault = proved_by_begin(row, &stop)?;
        if *proved.get_or_insert_with(|| fault.clone()) != fault {
            return None;
        }
    }
    proved
}

fn proved_by_begin(row: &Facts, stop: &Stop) -> Option<Fault> {
    match stop {
        Stop::AtBase(file) => (!is_unchanged(row, file)).then_some(Fault::TestNotNew),
        Stop::Start(at) => (!is_fixed_after(row, *at)).then_some(Fault::NoFixAfterStart),
        Stop::NotInHead | Stop::Sources(..) => None,
    }
}

fn fix_never_changed(row: &Facts) -> Option<Fault> {
    let never: Vec<String> = row
        .fixes
        .iter()
        .filter(|path| !row.commits.iter().any(|c| c.changes.contains(*path)))
        .cloned()
        .collect();
    (!never.is_empty()).then_some(Fault::FixNeverChanged(never))
}

fn is_fixed_after(row: &Facts, start: usize) -> bool {
    row.commits
        .iter()
        .skip(start + 1)
        .any(|commit| !commit.changes.is_disjoint(&row.fixes))
}

struct Step<'a> {
    parent: &'a str,
    before: &'a BTreeSet<String>,
    commit: &'a CommitFacts,
}

fn steps(row: &Facts) -> impl DoubleEndedIterator<Item = Step<'_>> + ExactSizeIterator {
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

fn link_faults(row: &Facts) -> Option<Fault> {
    let not_one: Vec<String> = row
        .commits
        .iter()
        .filter(|commit| commit.parents.len() != 1)
        .map(|commit| commit.id.clone())
        .collect();
    (!not_one.is_empty()).then_some(Fault::NotOneParent(not_one))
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
