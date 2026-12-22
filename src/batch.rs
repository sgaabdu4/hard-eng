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
    EmptyName,
    EmptyCommit,
    EmptyTree,
    EmptyPath,
    NotPassedAlone,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum With {
    Base,
    Member(String),
    Each { members: Vec<String>, base: bool },
    OneOf { members: Vec<String>, base: bool },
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
            Err(missing) => return Answer::Join(missing),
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
) -> Result<Round<'a>, Join> {
    let mut kept: Vec<Kept> = Vec::new();
    let mut aside = failed.clone();
    for (index, member) in members.iter().enumerate() {
        if failed.contains_key(&index) {
            continue;
        }
        let join = Join {
            onto: kept
                .last()
                .map_or(base.tree.as_str(), |one| one.tree)
                .into(),
            member: member.branch.clone(),
        };
        match facts.joins.get(&join) {
            None => return Err(join),
            Some(Joined::Tree(tree)) => kept.push(Kept {
                index,
                member,
                tree,
            }),
            Some(Joined::Conflict { paths }) => {
                let changes = |list: &[String]| paths.iter().any(|path| list.contains(path));
                let changers = kept.iter().filter(|one| changes(&one.member.paths));
                let base_changes =
                    base_move(base, member, facts).is_some_and(|moved| changes(moved));
                aside.insert(
                    index,
                    Aside {
                        member: member.branch.clone(),
                        cause: Cause::Paths(paths.clone()),
                        with: with(changers, base_changes, |members, base| With::Each {
                            members,
                            base,
                        }),
                    },
                );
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
    let bad = &kept[failing - 1];
    let aside = Aside {
        member: bad.member.branch.clone(),
        cause: Cause::Jobs(jobs.to_vec()),
        with: with(
            kept[..failing - 1].iter(),
            bad.member.own_base != base.tree,
            |members, base| With::OneOf { members, base },
        ),
    };
    Ok((bad.index, aside))
}

fn with<'a>(
    kept: impl Iterator<Item = &'a Kept<'a>>,
    base: bool,
    many: fn(Vec<String>, bool) -> With,
) -> With {
    let names: Vec<String> = kept.map(|one| one.member.branch.name.clone()).collect();
    match (names.as_slice(), base) {
        ([], _) => With::Base,
        ([one], false) => With::Member(one.clone()),
        _ => many(names, base),
    }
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
            (base.commit.is_empty(), Fault::EmptyCommit),
            (base.tree.is_empty(), Fault::EmptyTree),
        ],
    ));
    for (index, member) in members.iter().enumerate() {
        found.extend(member_faults(index + 1, member, base, members, facts));
    }
    for (moved, paths) in &facts.moves {
        found.extend(refuse(
            &Subject::Move(moved.clone()),
            [
                (
                    moved.from.is_empty() || moved.to.is_empty(),
                    Fault::EmptyTree,
                ),
                (paths.is_empty(), Fault::NoMovedPath),
                (moved.from == moved.to, Fault::NoMove),
                (has_empty(paths), Fault::EmptyPath),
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

fn member_faults(
    place: usize,
    member: &Member,
    base: &Base,
    members: &[Member],
    facts: &Facts,
) -> Vec<Refusal> {
    let Branch { name, head } = &member.branch;
    let names = members.iter().filter(|other| other.branch.name == *name);
    let heads = members.iter().filter(|other| other.branch.head == *head);
    let failed = matches!(facts.checks.get(&member.tree), Some(Checked::Failed { .. }));
    let no_own_base = member.own_base.is_empty();
    let stands_elsewhere = !no_own_base && !base.tree.is_empty() && member.own_base != base.tree;
    refuse(
        &Subject::Member {
            place,
            branch: member.branch.clone(),
        },
        [
            (name.is_empty(), Fault::EmptyName),
            (head.is_empty(), Fault::EmptyCommit),
            (member.tree.is_empty() || no_own_base, Fault::EmptyTree),
            (has_empty(&member.paths), Fault::EmptyPath),
            (names.count() > 1, Fault::SameName),
            (heads.count() > 1, Fault::SameHead),
            (!member.passed_alone || failed, Fault::NotPassedAlone),
            (
                stands_elsewhere && base_move(base, member, facts).is_none(),
                Fault::NoBaseMove,
            ),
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
