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
    pub own_base: String,
    pub paths: Vec<String>,
    pub passed_alone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Join {
    pub onto: String,
    pub member: Branch,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Move {
    pub from: String,
    pub to: String,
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
    pub moves: BTreeMap<Move, Vec<String>>,
    pub joins: BTreeMap<Join, Joined>,
    /// Each is a check of the whole tree. A check that also depends on the base is not stored here.
    pub checks: BTreeMap<String, Checked>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Batch,
    Base,
    Member { place: usize, branch: Branch },
    Move(Move),
    Join(Join),
    Check { tree: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    NoMember,
    SameName,
    SameHead,
    BadName,
    BadCommit,
    BadTree,
    BadPath,
    NotPassedAlone,
    AgainstOwnBase,
    NoBaseMove,
    NoMovedPath,
    NoMove,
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

/// A cause is proved by a path that touches the conflict, or as the only change between a tree that
/// passed and the tree that failed. Only `OneOf` names what is possible and not proved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum With {
    Base,
    Member(String),
    Each(Proved),
    OneOf(Possible),
}

/// Two or more proved causes. One cause alone is `Base` or `Member`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proved {
    members: Vec<String>,
    base: bool,
}

impl Proved {
    pub fn new(members: Vec<String>, base: bool) -> Option<Proved> {
        let causes = members.len() + usize::from(base);
        (causes > 1 && are_members(&members)).then_some(Proved { members, base })
    }

    pub fn members(&self) -> &[String] {
        &self.members
    }

    pub fn base(&self) -> bool {
        self.base
    }
}

/// Possible causes, not proved. A list of one entry is also not proved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Possible {
    members: Vec<String>,
    base: bool,
}

impl Possible {
    pub fn new(members: Vec<String>, base: bool) -> Option<Possible> {
        ((base || !members.is_empty()) && are_members(&members))
            .then_some(Possible { members, base })
    }

    pub fn members(&self) -> &[String] {
        &self.members
    }

    pub fn base(&self) -> bool {
        self.base
    }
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
        base: String,
        tree: String,
    },
    BaseFails {
        jobs: Vec<String>,
    },
    Nothing {
        aside: Vec<Aside>,
    },
    Review {
        base: String,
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
    let mut failed = BTreeMap::new();
    loop {
        let Round { kept, aside } = match join_all(base, members, facts, &failed) {
            Ok(round) => round,
            Err(answer) => return answer,
        };
        let Some(whole) = kept.last() else {
            return Answer::Nothing {
                aside: aside.into_values().collect(),
            };
        };
        let jobs = match result(whole.tree, members, facts) {
            None => {
                return Answer::Check {
                    base: base.tree.clone(),
                    tree: whole.tree.into(),
                };
            }
            Some(Checked::Passed) => {
                return Answer::Review {
                    base: base.tree.clone(),
                    tree: whole.tree.into(),
                    kept: kept.iter().map(|one| one.member.branch.clone()).collect(),
                    aside: aside.into_values().collect(),
                };
            }
            Some(Checked::Failed { jobs }) => jobs,
        };
        match first_bad(base, members, facts, &kept, jobs) {
            Ok((index, found)) => failed.insert(index, found),
            Err(answer) => return answer,
        };
    }
}

struct Kept<'a> {
    index: usize,
    member: &'a Member,
    tree: &'a str,
    changed: bool,
}

struct Round<'a> {
    kept: Vec<Kept<'a>>,
    aside: BTreeMap<usize, Aside>,
}

fn join_all<'a>(
    base: &'a Base,
    members: &'a [Member],
    facts: &'a Facts,
    failed: &BTreeMap<usize, Aside>,
) -> Result<Round<'a>, Answer> {
    let mut kept: Vec<Kept> = Vec::new();
    let mut aside = failed.clone();
    for (index, member) in members.iter().enumerate() {
        if failed.contains_key(&index) {
            continue;
        }
        let onto = tip(base, &kept);
        let join = Join {
            onto: onto.into(),
            member: member.branch.clone(),
        };
        match facts.joins.get(&join) {
            None => return Err(Answer::Join(join)),
            Some(Joined::Tree(tree)) => kept.push(Kept {
                index,
                member,
                tree,
                changed: tree != onto,
            }),
            Some(Joined::Conflict { paths }) => {
                let cause = Cause::Paths(paths.clone());
                let found = set_aside(base, members, facts, &kept, index, cause)?;
                aside.insert(index, found);
            }
        }
    }
    Ok(Round { kept, aside })
}

fn first_bad(
    base: &Base,
    members: &[Member],
    facts: &Facts,
    kept: &[Kept],
    whole: &[String],
) -> Result<(usize, Aside), Answer> {
    let look = |tree: &str| {
        result(tree, members, facts).ok_or_else(|| Answer::Check {
            base: base.tree.clone(),
            tree: tree.into(),
        })
    };
    let (mut passing, mut failing, mut jobs) = (0, kept.len(), whole);
    while failing - passing > 1 {
        let middle = passing + (failing - passing) / 2;
        match look(kept[middle - 1].tree)? {
            Checked::Passed => passing = middle,
            Checked::Failed { jobs: found } => (failing, jobs) = (middle, found),
        }
    }
    if passing == 0
        && let Checked::Failed { jobs } = look(&base.tree)?
    {
        return Err(Answer::BaseFails { jobs: jobs.clone() });
    }
    let index = kept[failing - 1].index;
    let cause = Cause::Jobs(jobs.to_vec());
    set_aside(base, members, facts, &kept[..failing - 1], index, cause).map(|aside| (index, aside))
}

fn set_aside(
    base: &Base,
    members: &[Member],
    facts: &Facts,
    kept: &[Kept],
    index: usize,
    cause: Cause,
) -> Result<Aside, Answer> {
    let member = &members[index];
    let built_here = member.own_base == base.tree;
    let on_this_base = tip(base, kept) == base.tree;
    let possible: Vec<&Kept> = kept
        .iter()
        .filter(|one| one.changed && !on_this_base)
        .collect();
    let base_possible = !built_here && !passes_here(base, members, facts, member);
    let (proved, base_proved) = match &cause {
        Cause::Paths(paths) => {
            let touches = |changed: &[String]| {
                changed
                    .iter()
                    .any(|one| paths.iter().any(|path| touch(one, path)))
            };
            let touching = possible.iter().filter(|one| touches(&one.member.paths));
            let moved = base_move(base, member, facts);
            (
                names(touching),
                base_possible && moved.is_some_and(|moved| touches(moved)),
            )
        }
        Cause::Jobs(_) if possible.len() + usize::from(base_possible) == 1 => {
            (names(&possible), base_possible)
        }
        Cause::Jobs(_) => (Vec::new(), false),
    };
    let with = match (proved.as_slice(), base_proved) {
        ([], true) => Some(With::Base),
        ([one], false) => Some(With::Member(one.clone())),
        ([_, ..], base) => Proved::new(proved, base).map(With::Each),
        ([], false) => Possible::new(names(&possible), base_possible).map(With::OneOf),
    };
    match with {
        Some(with) => Ok(Aside {
            member: member.branch.clone(),
            cause,
            with,
        }),
        None => Err(Answer::Refused(refuse(
            &subject(index, member),
            [(true, Fault::AgainstOwnBase)],
        ))),
    }
}

fn names<'a>(kept: impl IntoIterator<Item = &'a &'a Kept<'a>>) -> Vec<String> {
    kept.into_iter()
        .map(|one| one.member.branch.name.clone())
        .collect()
}

fn tip<'a>(base: &'a Base, kept: &[Kept<'a>]) -> &'a str {
    kept.last().map_or(base.tree.as_str(), |one| one.tree)
}

fn touch(one: &str, other: &str) -> bool {
    let holds = |folder: &str, path: &str| {
        path.strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
    };
    one == other || holds(one, other) || holds(other, one)
}

fn passes_here(base: &Base, members: &[Member], facts: &Facts, member: &Member) -> bool {
    let alone = Join {
        onto: base.tree.clone(),
        member: member.branch.clone(),
    };
    matches!(
        facts.joins.get(&alone),
        Some(Joined::Tree(tree)) if result(tree, members, facts) == Some(&Checked::Passed)
    )
}

fn base_move<'a>(base: &Base, member: &Member, facts: &'a Facts) -> Option<&'a Vec<String>> {
    facts.moves.get(&Move {
        from: member.own_base.clone(),
        to: base.tree.clone(),
    })
}

static PASSED: Checked = Checked::Passed;

fn result<'a>(tree: &str, members: &[Member], facts: &'a Facts) -> Option<&'a Checked> {
    if members.iter().any(|member| member.tree == tree) {
        return Some(&PASSED);
    }
    facts.checks.get(tree)
}

fn refusals(base: &Base, members: &[Member], facts: &Facts) -> Vec<Refusal> {
    let mut found = refuse(&Subject::Batch, [(members.is_empty(), Fault::NoMember)]);
    found.extend(refuse(
        &Subject::Base,
        [
            (!is_object(&base.commit), Fault::BadCommit),
            (!is_object(&base.tree), Fault::BadTree),
        ],
    ));
    for (index, member) in members.iter().enumerate() {
        found.extend(member_faults(index, member, base, members, facts));
    }
    for (moved, paths) in &facts.moves {
        found.extend(refuse(
            &Subject::Move(moved.clone()),
            [
                (
                    !is_object(&moved.from) || !is_object(&moved.to),
                    Fault::BadTree,
                ),
                (paths.is_empty(), Fault::NoMovedPath),
                (moved.from == moved.to, Fault::NoMove),
                (!all_paths(paths), Fault::BadPath),
            ],
        ));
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

fn subject(index: usize, member: &Member) -> Subject {
    Subject::Member {
        place: index + 1,
        branch: member.branch.clone(),
    }
}

fn member_faults(
    index: usize,
    member: &Member,
    base: &Base,
    members: &[Member],
    facts: &Facts,
) -> Vec<Refusal> {
    let Branch { name, head } = &member.branch;
    let names = members.iter().filter(|other| other.branch.name == *name);
    let heads = members.iter().filter(|other| other.branch.head == *head);
    let failed = matches!(facts.checks.get(&member.tree), Some(Checked::Failed { .. }));
    let own_base_is_tree = is_object(&member.own_base);
    let built_elsewhere = own_base_is_tree && is_object(&base.tree) && member.own_base != base.tree;
    refuse(
        &subject(index, member),
        [
            (!is_name(name), Fault::BadName),
            (!is_object(head), Fault::BadCommit),
            (
                !is_object(&member.tree) || !own_base_is_tree,
                Fault::BadTree,
            ),
            (!all_paths(&member.paths), Fault::BadPath),
            (names.count() > 1, Fault::SameName),
            (heads.count() > 1, Fault::SameHead),
            (!member.passed_alone || failed, Fault::NotPassedAlone),
            (
                built_elsewhere && base_move(base, member, facts).is_none(),
                Fault::NoBaseMove,
            ),
        ],
    )
}

fn join_faults(join: &Join, joined: &Joined) -> Vec<Refusal> {
    let (bad_tree, no_path, bad_path) = match joined {
        Joined::Tree(tree) => (!is_object(tree), false, false),
        Joined::Conflict { paths } => (false, paths.is_empty(), !all_paths(paths)),
    };
    refuse(
        &Subject::Join(join.clone()),
        [
            (!is_name(&join.member.name), Fault::BadName),
            (!is_object(&join.member.head), Fault::BadCommit),
            (!is_object(&join.onto) || bad_tree, Fault::BadTree),
            (no_path, Fault::NoConflictPath),
            (bad_path, Fault::BadPath),
        ],
    )
}

fn check_faults(tree: &str, checked: &Checked) -> Vec<Refusal> {
    let (no_job, bad_job) = match checked {
        Checked::Passed => (false, false),
        Checked::Failed { jobs } => (jobs.is_empty(), !jobs.iter().all(|job| is_name(job))),
    };
    refuse(
        &Subject::Check { tree: tree.into() },
        [
            (!is_object(tree), Fault::BadTree),
            (no_job, Fault::NoFailedJob),
            (bad_job, Fault::BadName),
        ],
    )
}

fn is_object(text: &str) -> bool {
    matches!(text.len(), 40 | 64)
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_name(text: &str) -> bool {
    text.len() <= 128
        && text.starts_with(|letter: char| letter.is_ascii_alphanumeric())
        && text
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "._-/+@#=".contains(letter))
}

fn are_members(names: &[String]) -> bool {
    names
        .iter()
        .enumerate()
        .all(|(index, name)| is_name(name) && !names[..index].contains(name))
}

fn all_paths(list: &[String]) -> bool {
    list.iter().all(|path| path.split('/').all(is_segment))
}

fn is_segment(text: &str) -> bool {
    !matches!(text, "" | "." | "..")
        && !text.starts_with(' ')
        && !text.ends_with(' ')
        && text.chars().all(|letter| {
            letter.is_ascii_alphanumeric() || " ._-+@~#%=,()[]{}!$&'".contains(letter)
        })
}
