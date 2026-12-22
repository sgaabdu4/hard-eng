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
    /// The tree of the head, which `passed_alone` speaks of.
    pub tree: String,
    pub own_base: String,
    /// The paths that changed from `own_base` to the head, with the old name of each rename.
    pub paths: Vec<String>,
    /// A pass of the checks that depend on the whole tree only, not on the base.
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

/// A place counts from one: a member in the list, a move, a join or a check in the order of its map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    Batch,
    Base,
    Member { place: usize },
    Move { place: usize },
    Join { place: usize },
    Check { place: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    NoMember,
    SameName,
    SameHead,
    BadName,
    BadCommit,
    BadTree,
    BadOwnBase,
    BadFrom,
    BadTo,
    BadOnto,
    BadPath,
    NotPassedAlone,
    FailedAlone,
    AgainstOwnBase,
    NoBaseMove,
    NoMovedPath,
    NoMove,
    NoConflictPath,
    NoFailedJob,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refusal {
    pub subject: Subject,
    pub fault: Fault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    Paths(Vec<String>),
    Jobs(Vec<String>),
}

/// A cause is proved when each conflict path is touched by one possible cause alone, or as the only
/// change between a tree that passed and the tree that failed. `OneOf` is possible and not proved.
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
    let mut sources = net_changes(base, kept);
    if !passes_here(base, members, facts, member) {
        sources.extend(base_move(base, member, facts).map(|paths| Source {
            member: None,
            paths,
            crossed: false,
        }));
    }
    let proved = match &cause {
        Cause::Paths(paths) => {
            let earlier = earlier_joins(base, facts, kept, member);
            let counts: Vec<usize> = paths
                .iter()
                .map(|path| touching(&sources, &earlier, path))
                .collect();
            if !counts.contains(&0) {
                sources.retain(|one| paths.iter().any(|path| one.touches(path)));
            }
            counts.iter().all(|count| *count == 1)
        }
        Cause::Jobs(_) => sources.len() == 1,
    };
    let names: Vec<String> = sources
        .iter()
        .filter_map(|one| one.member.map(Into::into))
        .collect();
    let with_base = sources.iter().any(|one| one.member.is_none());
    let with = match (proved, names.as_slice(), with_base) {
        (true, [], true) => Some(With::Base),
        (true, [one], false) => Some(With::Member(one.clone())),
        (true, _, _) => Proved::new(names, with_base).map(With::Each),
        (false, _, _) => Possible::new(names, with_base).map(With::OneOf),
    };
    match with {
        Some(with) => Ok(Aside {
            member: member.branch.clone(),
            cause,
            with,
        }),
        None => Err(Answer::Refused(refuse(
            Subject::Member { place: index + 1 },
            [(true, Fault::AgainstOwnBase)],
        ))),
    }
}

struct Source<'a> {
    member: Option<&'a str>,
    paths: &'a [String],
    crossed: bool,
}

impl Source<'_> {
    fn touches(&self, path: &str) -> bool {
        self.paths.iter().any(|one| touch(one, path))
    }

    fn stood_in(&self, changes: &[Source]) -> bool {
        self.member.is_none() || changes.iter().any(|one| one.member == self.member)
    }
}

/// A member alone on a way back that another crosses counts as none: the tree also stood without it.
/// So do sources that do not agree with an earlier join: a later or an earlier change takes part.
fn touching(sources: &[Source], earlier: &[Earlier], path: &str) -> usize {
    let found: Vec<&Source> = sources.iter().filter(|one| one.touches(path)).collect();
    match found.as_slice() {
        [one] if one.crossed => 0,
        _ if earlier.iter().any(|join| join.speaks_against(&found, path)) => 0,
        _ => found.len(),
    }
}

/// A recorded join of the member onto an earlier tree of the walk, with the changes in that tree.
struct Earlier<'a> {
    changes: Vec<Source<'a>>,
    conflict: &'a [String],
}

impl Earlier<'_> {
    /// All of them stood there with no conflict in the path itself, or a conflict that touches the
    /// path was there without them.
    fn speaks_against(&self, found: &[&Source], path: &str) -> bool {
        let stood = |one: &&Source| one.stood_in(&self.changes);
        let quiet = !self.conflict.iter().any(|one| one == path);
        let loud = self.conflict.iter().any(|one| touch(one, path));
        quiet && found.iter().all(stood) || loud && !found.iter().any(stood)
    }
}

fn earlier_joins<'a>(
    base: &'a Base,
    facts: &'a Facts,
    kept: &[Kept<'a>],
    member: &Member,
) -> Vec<Earlier<'a>> {
    (0..kept.len())
        .filter_map(|count| {
            let before = &kept[..count];
            let joined = facts.joins.get(&Join {
                onto: tip(base, before).into(),
                member: member.branch.clone(),
            })?;
            Some(Earlier {
                changes: net_changes(base, before),
                conflict: match joined {
                    Joined::Tree(_) => &[],
                    Joined::Conflict { paths } => paths,
                },
            })
        })
        .collect()
}

/// A way back to an earlier tree takes away the members on it, but not when another way back crosses
/// it: then each of the two could have made the tree, and every member of both stays possible.
fn net_changes<'a>(base: &'a Base, kept: &[Kept<'a>]) -> Vec<Source<'a>> {
    let trees: Vec<&str> = std::iter::once(base.tree.as_str())
        .chain(kept.iter().map(|one| one.tree))
        .collect();
    let crossed = |from: usize, to: usize| {
        trees[from + 1..to]
            .iter()
            .any(|inside| trees[..from].contains(inside) || trees[to + 1..].contains(inside))
    };
    let on_a_way_back = |join: usize, is_crossed: bool| {
        (0..=join).any(|from| {
            (join + 1..trees.len())
                .any(|to| trees[from] == trees[to] && crossed(from, to) == is_crossed)
        })
    };
    kept.iter()
        .enumerate()
        .filter(|(join, _)| !on_a_way_back(*join, false))
        .map(|(join, one)| Source {
            member: Some(&one.member.branch.name),
            paths: &one.member.paths,
            crossed: on_a_way_back(join, true),
        })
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
    let mut found = refuse(Subject::Batch, [(members.is_empty(), Fault::NoMember)]);
    found.extend(refuse(
        Subject::Base,
        [
            (!is_object(&base.commit), Fault::BadCommit),
            (!is_object(&base.tree), Fault::BadTree),
        ],
    ));
    for (place, member) in (1..).zip(members) {
        found.extend(member_faults(place, member, base, members, facts));
    }
    for (place, (moved, paths)) in (1..).zip(&facts.moves) {
        found.extend(move_faults(place, moved, paths));
    }
    for (place, (join, joined)) in (1..).zip(&facts.joins) {
        found.extend(join_faults(place, join, joined));
    }
    for (place, (tree, checked)) in (1..).zip(&facts.checks) {
        found.extend(check_faults(place, tree, checked));
    }
    found
}

fn refuse(subject: Subject, faults: impl IntoIterator<Item = (bool, Fault)>) -> Vec<Refusal> {
    faults
        .into_iter()
        .filter(|(present, _)| *present)
        .map(|(_, fault)| Refusal { subject, fault })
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
    let (good_name, good_head) = (is_name(name), is_object(head));
    let (good_tree, good_own_base) = (is_object(&member.tree), is_object(&member.own_base));
    let built_elsewhere = good_own_base && is_object(&base.tree) && member.own_base != base.tree;
    let joined = good_name && good_head && good_own_base;
    refuse(
        Subject::Member { place },
        [
            (!good_name, Fault::BadName),
            (!good_head, Fault::BadCommit),
            (!good_tree, Fault::BadTree),
            (!good_own_base, Fault::BadOwnBase),
            (!all_paths(&member.paths), Fault::BadPath),
            (good_name && names.count() > 1, Fault::SameName),
            (good_head && heads.count() > 1, Fault::SameHead),
            (!member.passed_alone, Fault::NotPassedAlone),
            (
                member.passed_alone && good_tree && has_failed(&member.tree, facts),
                Fault::FailedAlone,
            ),
            (
                member.passed_alone && joined && fails_on_own_base(member, facts),
                Fault::AgainstOwnBase,
            ),
            (
                built_elsewhere && base_move(base, member, facts).is_none(),
                Fault::NoBaseMove,
            ),
        ],
    )
}

fn has_failed(tree: &str, facts: &Facts) -> bool {
    matches!(facts.checks.get(tree), Some(Checked::Failed { .. }))
}

fn fails_on_own_base(member: &Member, facts: &Facts) -> bool {
    let join = Join {
        onto: member.own_base.clone(),
        member: member.branch.clone(),
    };
    match facts.joins.get(&join) {
        Some(Joined::Conflict { .. }) => true,
        Some(Joined::Tree(tree)) => {
            is_object(&member.tree)
                && *tree != member.tree
                && is_object(tree)
                && has_failed(tree, facts)
        }
        None => false,
    }
}

fn move_faults(place: usize, moved: &Move, paths: &[String]) -> Vec<Refusal> {
    let (good_from, good_to) = (is_object(&moved.from), is_object(&moved.to));
    refuse(
        Subject::Move { place },
        [
            (!good_from, Fault::BadFrom),
            (!good_to, Fault::BadTo),
            (paths.is_empty(), Fault::NoMovedPath),
            (good_from && moved.from == moved.to, Fault::NoMove),
            (!all_paths(paths), Fault::BadPath),
        ],
    )
}

fn join_faults(place: usize, join: &Join, joined: &Joined) -> Vec<Refusal> {
    let (bad_tree, no_path, bad_path) = match joined {
        Joined::Tree(tree) => (!is_object(tree), false, false),
        Joined::Conflict { paths } => (false, paths.is_empty(), !all_paths(paths)),
    };
    refuse(
        Subject::Join { place },
        [
            (!is_name(&join.member.name), Fault::BadName),
            (!is_object(&join.member.head), Fault::BadCommit),
            (!is_object(&join.onto), Fault::BadOnto),
            (bad_tree, Fault::BadTree),
            (no_path, Fault::NoConflictPath),
            (bad_path, Fault::BadPath),
        ],
    )
}

fn check_faults(place: usize, tree: &str, checked: &Checked) -> Vec<Refusal> {
    let (no_job, bad_job) = match checked {
        Checked::Passed => (false, false),
        Checked::Failed { jobs } => (jobs.is_empty(), !jobs.iter().all(|job| is_name(job))),
    };
    refuse(
        Subject::Check { place },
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
