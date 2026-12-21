use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub test: Test,
    pub fixes: BTreeSet<String>,
    pub at_base: bool,
    pub base: Base,
    pub commits: Vec<Commit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Test {
    pub file: String,
    pub name: String,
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

pub fn lines(_rows: &[Row]) -> Vec<Line> {
    Vec::new()
}

pub fn choose(_row: &Row) -> Choice {
    Choice::Faulty(Vec::new())
}

pub fn prove(_replay: Run, _head: Run) -> State {
    State::Failed(Vec::new())
}
