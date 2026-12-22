use crate::batch::{self, Answer, Base, Branch, Checked, Facts, Join, Joined, Member, Move};
use crate::forms;
use crate::git::{self, GitError, MergeBaseError, TreeJoin, TreeJoiner};
use std::collections::BTreeSet;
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
    Refused,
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
            Fault::Refused => out.write_str(
                "git refuses the repository in this folder; `git status` there shows the reason",
            ),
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
    joiner: TreeJoiner,
    base: Base,
    members: Vec<Member>,
    facts: Facts,
}

impl Batch {
    pub fn read(root: &Path, base: &str, ready: &[Ready]) -> Result<Batch, Vec<Fault>> {
        let own_bases = merge_bases(root, base, ready)?;
        let unread = |commit| move |_: GitError| vec![Fault::Unread(commit)];
        let of_base = || unread(Commit::Base);
        let base = Base {
            commit: base.to_owned(),
            tree: git::tree_of(root, base).map_err(of_base())?,
        };
        let mut facts = Facts::default();
        let mut members = vec![];
        for (place, (one, merge_base)) in ready.iter().zip(own_bases).enumerate() {
            let of_member = || unread(member(place));
            let own_base = git::tree_of(root, &merge_base).map_err(of_member())?;
            members.push(Member {
                branch: Branch {
                    name: one.name.to_owned(),
                    head: one.head.to_owned(),
                },
                tree: git::tree_of(root, one.head).map_err(of_member())?,
                paths: git::paths_between(root, &merge_base, one.head).map_err(of_member())?,
                own_base: own_base.clone(),
                passed_alone: one.passed_alone,
            });
            let moved = Move {
                from: own_base,
                to: base.tree.clone(),
            };
            if moved.from != moved.to && !facts.moves.contains_key(&moved) {
                let paths = git::paths_between(root, &moved.from, &moved.to);
                facts.moves.insert(moved, paths.map_err(of_base())?);
            }
        }
        Ok(Batch {
            joiner: TreeJoiner::new(root, &base.tree).map_err(of_base())?,
            base,
            members,
            facts,
        })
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
    pub fn answer(&mut self) -> Result<Answer, Fault> {
        loop {
            match batch::next(&self.base, &self.members, &self.facts) {
                Answer::Join(asked) => self.join(asked)?,
                answer => return Ok(answer),
            }
        }
    }

    /// A member in conflict also joins each tree that a member joined so far, so that the decision
    /// proves no cause that Git contradicts.
    fn join(&mut self, asked: Join) -> Result<(), Fault> {
        let joined = self.made(&asked)?;
        if matches!(joined, Joined::Conflict { .. }) {
            let trees: BTreeSet<String> = self
                .facts
                .joins
                .keys()
                .map(|join| join.onto.clone())
                .collect();
            for onto in trees {
                let earlier = Join {
                    onto,
                    member: asked.member.clone(),
                };
                if earlier != asked && !self.facts.joins.contains_key(&earlier) {
                    let joined = self.made(&earlier)?;
                    self.facts.joins.insert(earlier, joined);
                }
            }
        }
        self.facts.joins.insert(asked, joined);
        Ok(())
    }

    fn made(&self, join: &Join) -> Result<Joined, Fault> {
        let place = self
            .members
            .iter()
            .position(|one| one.branch == join.member)
            .ok_or(Fault::NotJoined(Commit::Base))?;
        let Member { own_base, tree, .. } = &self.members[place];
        match self.joiner.join(own_base, &join.onto, tree) {
            Ok(TreeJoin::Tree(tree)) => Ok(Joined::Tree(tree)),
            Ok(TreeJoin::Conflict(paths)) => Ok(Joined::Conflict { paths }),
            Err(_) => Err(Fault::NotJoined(member(place))),
        }
    }
}

fn member(place: usize) -> Commit {
    Commit::Member(u32::try_from(place).map_or(u32::MAX, |place| place.saturating_add(1)))
}

/// The merge base of the base commit with each head, or every fault of the given commits.
fn merge_bases(root: &Path, base: &str, ready: &[Ready]) -> Result<Vec<String>, Vec<Fault>> {
    let mut faults = vec![];
    let repository = git::repository(root).is_ok();
    if !repository {
        faults.push(Fault::NoRepository);
    }
    let fault_of = |commit: Commit, id: &str| {
        if !forms::is_object_id(id) {
            Some(Fault::BadCommit(commit))
        } else if repository && git::resolve(root, id).ok().as_deref() != Some(id) {
            Some(Fault::NotLocal(commit))
        } else {
            None
        }
    };
    let base_fault = fault_of(Commit::Base, base);
    faults.extend(base_fault);
    let mut found = vec![];
    for (place, one) in ready.iter().enumerate() {
        let commit = member(place);
        if let Some(fault) = fault_of(commit, one.head) {
            faults.push(fault);
        } else if repository && base_fault.is_none() {
            match git::merge_base(root, base, one.head) {
                Ok(merge_base) => found.push(merge_base),
                Err(MergeBaseError::None) => faults.push(Fault::NoMergeBase(commit)),
                Err(MergeBaseError::Several) => faults.push(Fault::SeveralMergeBases(commit)),
                Err(MergeBaseError::BadCommit) => faults.push(Fault::BadCommit(commit)),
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
