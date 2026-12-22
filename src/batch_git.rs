use crate::batch::{Answer, Base, Checked, Facts, Member};
use std::fmt;
use std::path::Path;

/// A branch that is ready to merge. The caller answers for the pass of its head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ready<'a> {
    pub name: &'a str,
    pub head: &'a str,
    pub passed_alone: bool,
}

/// The members count from 1, in the order that they are given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commit {
    Base,
    Member(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    NoRepository,
    BadCommit(Commit),
    NotLocal(Commit),
    NoMergeBase(Commit),
    SeveralMergeBases(Commit),
    Unread(Commit),
    NotJoined(Commit),
}

impl fmt::Display for Commit {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Commit::Base => out.write_str("the base commit"),
            Commit::Member(place) => write!(out, "the head of member {place}"),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Fault::NoRepository => out.write_str("git cannot read a repository in this folder"),
            Fault::BadCommit(commit) => write!(
                out,
                "{commit} is not named by 40 or 64 lower-case hex digits"
            ),
            Fault::NotLocal(commit) => {
                write!(out, "the local store gives no commit for {commit}")
            }
            Fault::NoMergeBase(commit) => {
                write!(out, "{commit} and the base commit share no commit")
            }
            Fault::SeveralMergeBases(commit) => write!(
                out,
                "{commit} and the base commit have more than one merge base"
            ),
            Fault::Unread(commit) => write!(out, "git cannot show the change of {commit}"),
            Fault::NotJoined(commit) => write!(
                out,
                "git cannot join {commit}; this needs Git 2.45 or later and every object of the commit"
            ),
        }
    }
}

impl std::error::Error for Fault {}

/// The facts of one batch. It joins trees only: no checkout, no index and no branch changes.
pub struct Batch {
    base: Base,
    members: Vec<Member>,
    facts: Facts,
}

impl Batch {
    pub fn read(root: &Path, base: &str, ready: &[Ready]) -> Result<Batch, Vec<Fault>> {
        let _ = (root, base, ready);
        Err(vec![Fault::NoRepository])
    }

    pub fn base(&self) -> &Base {
        &self.base
    }

    pub fn members(&self) -> &[Member] {
        &self.members
    }

    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    pub fn checked(&mut self, tree: &str, result: Checked) {
        self.facts.checks.insert(tree.to_owned(), result);
    }

    /// Makes each join that the decision asks for, and gives its first other answer.
    pub fn next(&mut self) -> Result<Answer, Fault> {
        Err(Fault::NoRepository)
    }
}
