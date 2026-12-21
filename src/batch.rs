use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    pub commit: String,
    pub tree: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Branch {
    pub name: String,
    pub head: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub branch: Branch,
    pub tree: String,
    pub paths: Vec<String>,
    pub passed_alone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Join {
    pub onto: String,
    pub member: Branch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Joined {
    Tree(String),
    Conflict { paths: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    Passed,
    Failed { jobs: Vec<String> },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub joins: BTreeMap<Join, Joined>,
    pub checks: BTreeMap<String, Checked>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Batch,
    Base,
    Member { place: usize, branch: Branch },
    Join(Join),
    Check { tree: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    NoMember,
    SameName,
    SameHead,
    EmptyName,
    EmptyCommit,
    EmptyTree,
    EmptyPath,
    NotPassedAlone,
    NoConflictPath,
    NoFailedJob,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub subject: Subject,
    pub fault: Fault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    Paths(Vec<String>),
    Jobs(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum With {
    Base,
    Member(String),
    Each(Vec<String>),
    OneOf(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aside {
    pub member: Branch,
    pub cause: Cause,
    pub with: With,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Refused(Vec<Refusal>),
    Join(Join),
    Check {
        tree: String,
    },
    BaseFails {
        jobs: Vec<String>,
    },
    Nothing {
        aside: Vec<Aside>,
    },
    Review {
        tree: String,
        kept: Vec<Branch>,
        aside: Vec<Aside>,
    },
}

pub fn next(base: &Base, members: &[Member], facts: &Facts) -> Answer {
    let refused = refusals(base, members, facts);
    if !refused.is_empty() {
        return Answer::Refused(refused);
    }
    Answer::Nothing { aside: Vec::new() }
}

fn refusals(base: &Base, members: &[Member], facts: &Facts) -> Vec<Refusal> {
    let mut found = refuse(&Subject::Batch, [(members.is_empty(), Fault::NoMember)]);
    found.extend(refuse(
        &Subject::Base,
        [
            (base.commit.is_empty(), Fault::EmptyCommit),
            (base.tree.is_empty(), Fault::EmptyTree),
        ],
    ));
    for (index, member) in members.iter().enumerate() {
        found.extend(member_faults(index + 1, member, members, facts));
    }
    for (join, joined) in &facts.joins {
        found.extend(join_faults(join, joined));
    }
    for (tree, checked) in &facts.checks {
        found.extend(check_faults(tree, checked));
    }
    found
}

fn refuse(subject: &Subject, faults: impl IntoIterator<Item = (bool, Fault)>) -> Vec<Refusal> {
    faults
        .into_iter()
        .filter(|(present, _)| *present)
        .map(|(_, fault)| Refusal {
            subject: subject.clone(),
            fault,
        })
        .collect()
}

fn member_faults(place: usize, member: &Member, members: &[Member], facts: &Facts) -> Vec<Refusal> {
    let Branch { name, head } = &member.branch;
    let names = members.iter().filter(|other| other.branch.name == *name);
    let heads = members.iter().filter(|other| other.branch.head == *head);
    let failed = matches!(facts.checks.get(&member.tree), Some(Checked::Failed { .. }));
    refuse(
        &Subject::Member {
            place,
            branch: member.branch.clone(),
        },
        [
            (name.is_empty(), Fault::EmptyName),
            (head.is_empty(), Fault::EmptyCommit),
            (member.tree.is_empty(), Fault::EmptyTree),
            (has_empty(&member.paths), Fault::EmptyPath),
            (names.count() > 1, Fault::SameName),
            (heads.count() > 1, Fault::SameHead),
            (!member.passed_alone || failed, Fault::NotPassedAlone),
        ],
    )
}

fn join_faults(join: &Join, joined: &Joined) -> Vec<Refusal> {
    let (no_tree, no_path, empty_path) = match joined {
        Joined::Tree(tree) => (tree.is_empty(), false, false),
        Joined::Conflict { paths } => (false, paths.is_empty(), has_empty(paths)),
    };
    refuse(
        &Subject::Join(join.clone()),
        [
            (join.member.name.is_empty(), Fault::EmptyName),
            (join.member.head.is_empty(), Fault::EmptyCommit),
            (join.onto.is_empty() || no_tree, Fault::EmptyTree),
            (no_path, Fault::NoConflictPath),
            (empty_path, Fault::EmptyPath),
        ],
    )
}

fn check_faults(tree: &str, checked: &Checked) -> Vec<Refusal> {
    let (no_job, empty_job) = match checked {
        Checked::Passed => (false, false),
        Checked::Failed { jobs } => (jobs.is_empty(), has_empty(jobs)),
    };
    refuse(
        &Subject::Check { tree: tree.into() },
        [
            (tree.is_empty(), Fault::EmptyTree),
            (no_job, Fault::NoFailedJob),
            (empty_job, Fault::EmptyName),
        ],
    )
}

fn has_empty(list: &[String]) -> bool {
    list.iter().any(String::is_empty)
}
