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

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RowId(String);

impl RowId {
    pub fn new(text: &str) -> Option<Self> {
        is_row_id(text).then(|| Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TestName(String);

impl TestName {
    pub fn new(text: &str) -> Option<Self> {
        is_test_name(text).then(|| Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CommitId(String);

impl CommitId {
    pub fn new(text: &str) -> Option<Self> {
        is_commit_id(text).then(|| Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlainPath(String);

impl PlainPath {
    pub fn new(text: &str) -> Option<Self> {
        text.split('/')
            .all(is_plain_segment)
            .then(|| Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_row_id(text: &str) -> bool {
    text.len() <= 128
        && text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-/+@#=".contains(c))
}

fn is_test_name(text: &str) -> bool {
    text.len() <= 512
        && text.contains(|c: char| c.is_ascii_alphanumeric())
        && !text.starts_with(' ')
        && !text.ends_with(' ')
        && text.chars().all(|c| matches!(c, ' '..='~'))
}

fn is_commit_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_plain_segment(segment: &str) -> bool {
    !matches!(segment, "" | "." | "..")
        && !segment.starts_with(' ')
        && !segment.ends_with(' ')
        && segment
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " ._-+@~#%=,()[]{}!$&'".contains(c))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    test: Test,
    fixes: BTreeSet<PlainPath>,
    base_row: Option<BaseRow>,
    base: Base,
    commits: Vec<Commit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Test {
    file: PlainPath,
    name: TestName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BaseRow {
    test: Test,
    fixes: BTreeSet<PlainPath>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Base {
    id: CommitId,
    holders: BTreeSet<PlainPath>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Commit {
    id: CommitId,
    parents: Vec<CommitId>,
    changes: BTreeSet<PlainPath>,
    holders: BTreeSet<PlainPath>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Refused {
    pub place: Place,
    pub why: Why,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    RowId,
    TestFile,
    TestName,
    Fix(usize),
    BaseRowFile,
    BaseRowName,
    BaseRowFix(usize),
    BaseId,
    BaseHolder(usize),
    CommitId(usize),
    Parent { commit: usize, at: usize },
    Change { commit: usize, at: usize },
    Holder { commit: usize, at: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    Form,
    SameId,
}

impl Row {
    pub fn new(facts: &Facts) -> Result<Row, Vec<Refused>> {
        let mut door = Door::default();
        door.one(Place::RowId, &facts.id, RowId::new);
        let test = door.test(Place::TestFile, Place::TestName, &facts.test);
        let fixes = door.paths(Place::Fix, &facts.fixes);
        let base_row = facts.base_row.as_ref().and_then(|old| {
            let test = door.test(Place::BaseRowFile, Place::BaseRowName, &old.test);
            let fixes = door.paths(Place::BaseRowFix, &old.fixes);
            test.map(|test| BaseRow { test, fixes })
        });
        let base_id = door.one(Place::BaseId, &facts.base.id, CommitId::new);
        let holders = door.paths(Place::BaseHolder, &facts.base.holders);
        let mut ids: BTreeSet<CommitId> = base_id.iter().cloned().collect();
        let mut commits = Vec::new();
        for (commit, facts) in facts.commits.iter().enumerate() {
            let id = door.one(Place::CommitId(commit), &facts.id, CommitId::new);
            if id.as_ref().is_some_and(|id| !ids.insert(id.clone())) {
                door.refuse(Place::CommitId(commit), Why::SameId);
            }
            let parents = facts
                .parents
                .iter()
                .enumerate()
                .filter_map(|(at, id)| door.one(Place::Parent { commit, at }, id, CommitId::new))
                .collect();
            let changes = door.paths(|at| Place::Change { commit, at }, &facts.changes);
            let holders = door.paths(|at| Place::Holder { commit, at }, &facts.holders);
            commits.extend(id.map(|id| Commit {
                id,
                parents,
                changes,
                holders,
            }));
        }
        match (test, base_id) {
            (Some(test), Some(base_id)) if door.refused.is_empty() => Ok(Row {
                test,
                fixes,
                base_row,
                base: Base {
                    id: base_id,
                    holders,
                },
                commits,
            }),
            _ => Err(door.refused),
        }
    }
}

#[derive(Default)]
struct Door {
    refused: Vec<Refused>,
}

impl Door {
    fn one<T>(&mut self, place: Place, text: &str, new: fn(&str) -> Option<T>) -> Option<T> {
        let value = new(text);
        if value.is_none() {
            self.refuse(place, Why::Form);
        }
        value
    }

    fn refuse(&mut self, place: Place, why: Why) {
        self.refused.push(Refused { place, why });
    }

    fn test(&mut self, file: Place, name: Place, facts: &TestFacts) -> Option<Test> {
        let file = self.one(file, &facts.file, PlainPath::new);
        let name = self.one(name, &facts.name, TestName::new);
        file.zip(name).map(|(file, name)| Test { file, name })
    }

    fn paths(
        &mut self,
        place: impl Fn(usize) -> Place,
        texts: &BTreeSet<String>,
    ) -> BTreeSet<PlainPath> {
        texts
            .iter()
            .enumerate()
            .filter_map(|(at, text)| self.one(place(at), text, PlainPath::new))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub row: usize,
    pub id: Option<RowId>,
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
    Refused(Vec<Refused>),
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

pub fn lines(rows: &[Facts]) -> Vec<Line> {
    rows.iter()
        .enumerate()
        .map(|(row, facts)| Line {
            row,
            id: RowId::new(&facts.id),
            choice: Row::new(facts).map_or_else(
                |refused| Choice::Faulty(vec![Fault::Refused(refused)]),
                |row| choose(&row),
            ),
        })
        .collect()
}

pub fn choose(row: &Row) -> Choice {
    let head = row.commits.last().map_or(&row.base.holders, |c| &c.holders);
    let walk = if head.contains(&row.test.file) {
        walk(row, &row.test.file, row.commits.len())
    } else {
        Walk {
            stop: Stop::NotInHead,
            replay: None,
        }
    };
    let faults = proved_by_every_reading(row, &walk.stop);
    match (walk.stop, walk.replay) {
        (Stop::AtBase(_), _) if faults.is_empty() => Choice::Settled,
        (Stop::Start(_), Some(replay)) if faults.is_empty() => replay,
        _ => Choice::Faulty(faults),
    }
}

fn is_unchanged(row: &Row, file: &PlainPath) -> bool {
    row.base_row.as_ref().is_some_and(|old| {
        old.test.name == row.test.name && old.fixes == row.fixes && old.test.file == *file
    })
}

struct Walk<'a> {
    stop: Stop<'a>,
    replay: Option<Choice>,
}

enum Stop<'a> {
    NotInHead,
    AtBase(&'a PlainPath),
    Start(usize),
    NoParent(usize),
    Sources(usize, Vec<&'a PlainPath>),
    NotKnown,
}

fn walk<'a>(row: &'a Row, file: &'a PlainPath, commits: usize) -> Walk<'a> {
    let mut file = file;
    let mut replay = None;
    let mut stop = None;
    for (at, step) in steps(row).enumerate().take(commits).rev() {
        match step.commit.parents.as_slice() {
            [only] if only == step.parent => {}
            [] => {
                stop = Some(Stop::NoParent(at));
                break;
            }
            _ => {
                stop = Some(Stop::NotKnown);
                break;
            }
        }
        if !step.before.contains(file) {
            let ended: Vec<&PlainPath> = step.before.difference(&step.commit.holders).collect();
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
                commit: step.parent.0.clone(),
                name: row.test.name.0.clone(),
                replay_file: file.0.clone(),
                head_file: row.test.file.0.clone(),
            });
        }
    }
    Walk {
        stop: stop.unwrap_or(Stop::AtBase(file)),
        replay,
    }
}

fn proved_by_every_reading(row: &Row, stop: &Stop) -> Vec<Fault> {
    let mut faults = link_faults(row);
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
            let files = files.iter().map(|file| file.0.clone()).collect();
            faults.push(Fault::SourceNotKnown(files));
        }
        Stop::AtBase(_) | Stop::NoParent(_) | Stop::NotKnown => {}
    }
    faults.extend(proved_by_every_begin(row, stop));
    faults.sort();
    faults
}

fn proved_by_every_begin(row: &Row, stop: &Stop) -> Option<Fault> {
    let Stop::Sources(at, files) = stop else {
        return proved_by_begin(row, stop);
    };
    let mut pending: Vec<(usize, &PlainPath)> = files.iter().map(|file| (*at, *file)).collect();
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

fn proved_by_begin(row: &Row, stop: &Stop) -> Option<Fault> {
    match stop {
        Stop::AtBase(file) => (!is_unchanged(row, file)).then_some(Fault::TestNotNew),
        Stop::Start(at) | Stop::NoParent(at) => {
            (!is_fixed_after(row, *at)).then_some(Fault::NoFixAfterStart)
        }
        Stop::NotInHead | Stop::NotKnown | Stop::Sources(..) => None,
    }
}

fn fix_never_changed(row: &Row) -> Option<Fault> {
    let never: Vec<String> = row
        .fixes
        .iter()
        .filter(|path| !row.commits.iter().any(|c| c.changes.contains(*path)))
        .map(|path| path.0.clone())
        .collect();
    (!never.is_empty()).then_some(Fault::FixNeverChanged(never))
}

fn is_fixed_after(row: &Row, start: usize) -> bool {
    row.commits
        .iter()
        .skip(start + 1)
        .any(|commit| !commit.changes.is_disjoint(&row.fixes))
}

struct Step<'a> {
    parent: &'a CommitId,
    before: &'a BTreeSet<PlainPath>,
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
            [_] => other.push(commit.id.0.clone()),
            _ => not_one.push(commit.id.0.clone()),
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
