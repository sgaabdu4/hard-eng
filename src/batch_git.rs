use crate::batch::{
    self, Answer, Aside, Base, Branch, Cause, Checked, Facts, Join, Joined, Member, Move, Possible,
    With,
};
use crate::forms;
use crate::git::{GitError, NotOpened, ObjectGit, TreeJoin};
use std::collections::{BTreeMap, BTreeSet};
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
    NoGit,
    NoFolder,
    NotPrepared,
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
            Fault::NoGit => out.write_str(
                "the program cannot start git; put a git that starts, from outside this folder, first on PATH and run again",
            ),
            Fault::NoFolder => out.write_str(
                "the program cannot make its temporary folder; set TMPDIR to a folder with space that the program can write to, and run again",
            ),
            Fault::NotPrepared => out.write_str(
                "git cannot make an empty repository in the folder for temporary files; `git init --bare --object-format=sha1` in a new folder there shows the reason",
            ),
            Fault::NoRepository => out.write_str("there is no git repository here that the program can open; give the folder of a repository, with the rights to enter and read it, and run again"),
            Fault::Refused => out.write_str(
                "git refuses the repository in this folder; `git status` there shows the reason, or no fault when git trusts the folder only through an environment variable: then put safe.directory into a settings file of git and run again",
            ),
            Fault::BadCommit(commit) => write!(
                out,
                "{commit} is not named by 40 or 64 lower-case hex digits"
            ),
            Fault::NotLocal(commit) => write!(
                out,
                "git reads no commit by the id of {commit}; if the id is not the whole id of a commit, give that id; if the clone does not have the commit, fetch it; if the object is damaged, make a new whole clone; then run again"
            ),
            Fault::NoMergeBase(commit) => {
                write!(out, "{commit} and the base commit share no commit")
            }
            Fault::SeveralMergeBases(commit) => write!(
                out,
                "{commit} and the base commit have more than one merge base"
            ),
            Fault::Unread(commit) => write!(
                out,
                "git cannot read every commit and tree for {commit}; if the clone does not hold the whole history, fetch it; if an object is missing or damaged, make a new whole clone; then run again"
            ),
            Fault::NotJoined(commit) => write!(
                out,
                "git cannot join {commit}; if git is older than 2.45, update it; if an object is missing or damaged, make a new whole clone; if git cannot write to the objects of the clone, give it the rights and the space; then run again"
            ),
        }
    }
}

impl std::error::Error for Fault {}

/// The facts of one batch. It joins trees only: no checkout, no index and no branch changes.
pub struct Batch {
    git: ObjectGit,
    base: Base,
    members: Vec<Member>,
    facts: Facts,
    /// Joins that the decision did not ask for. It does not see them.
    pairs: BTreeMap<Join, Joined>,
}

impl Batch {
    /// Every fault of the given commits, with those of the base first and then those of each member.
    pub fn read(root: &Path, base: &str, ready: &[Ready]) -> Result<Batch, Vec<Fault>> {
        let git = ObjectGit::open(root).map_err(|why| {
            let first = match why {
                NotOpened::NoRepository => Fault::NoRepository,
                NotOpened::Refused => Fault::Refused,
                NotOpened::NoFolder => Fault::NoFolder,
                NotOpened::NotPrepared => Fault::NotPrepared,
                NotOpened::NoGit => Fault::NoGit,
            };
            let heads = ready.iter().enumerate();
            let given = heads.map(|(place, one)| (member(place), one.head));
            std::iter::once(first)
                .chain(
                    std::iter::once((Commit::Base, base))
                        .chain(given)
                        .filter(|(_, id)| !forms::is_object_id(id))
                        .map(|(commit, _)| Fault::BadCommit(commit)),
                )
                .collect::<Vec<_>>()
        })?;
        let mut of_base = not_given(&git, Commit::Base, base);
        let good_base = of_base.is_none().then_some(base);
        let base_tree = good_base.and_then(|base| git.tree_of(base).ok());
        let mut facts = Facts::default();
        let (mut members, mut of_members) = (vec![], vec![]);
        let mut own_bases = BTreeSet::new();
        for (place, one) in ready.iter().enumerate() {
            match read_member(&git, good_base, member(place), one, &mut own_bases) {
                Ok(found) => members.extend(found),
                Err(found) => of_members.extend(found),
            }
        }
        if let Some(tree) = &base_tree {
            own_bases.remove(tree);
            for from in own_bases {
                let moved = Move {
                    from,
                    to: tree.clone(),
                };
                match git.paths_between(&moved.from, &moved.to) {
                    Ok(paths) => {
                        facts.moves.insert(moved, paths);
                    }
                    Err(_) => of_base = Some(Fault::Unread(Commit::Base)),
                }
            }
        } else if good_base.is_some() {
            of_base = Some(Fault::Unread(Commit::Base));
        }
        match base_tree {
            Some(tree) if of_base.is_none() && of_members.is_empty() => Ok(Batch {
                git,
                base: Base {
                    commit: base.to_owned(),
                    tree,
                },
                members,
                facts,
                pairs: BTreeMap::new(),
            }),
            _ => Err(of_base.into_iter().chain(of_members).collect()),
        }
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
                Answer::Review {
                    base,
                    tree,
                    kept,
                    aside,
                } => {
                    let aside = aside.into_iter().map(|one| self.proved(&kept, one));
                    return Ok(Answer::Review {
                        aside: aside.collect::<Result<_, _>>()?,
                        base,
                        tree,
                        kept,
                    });
                }
                answer => return Ok(answer),
            }
        }
    }

    /// The paths of a conflict do not prove its cause when another member changes how Git joins
    /// them. The share of a cause is the reported paths in conflict when the member set aside joins
    /// it alone; a path in conflict with the base alone is only in the share of the base. Each named
    /// cause must have a share, and each reported path must be in one.
    fn proved(&mut self, kept: &[Branch], mut one: Aside) -> Result<Aside, Fault> {
        let (reported, causes, with_base) = match (&one.cause, &one.with) {
            (Cause::Paths(paths), With::Member(name)) => (paths, vec![name.clone()], false),
            (Cause::Paths(paths), With::Each(causes)) => {
                (paths, causes.members().to_vec(), causes.base())
            }
            _ => return Ok(one),
        };
        let place = |branch: &Branch| self.members.iter().position(|one| one.branch == *branch);
        let Some(last) = place(&one.member).map(|place| self.members[place].clone()) else {
            return Ok(one);
        };
        let earlier = kept.iter().filter(|kept| place(kept) < place(&one.member));
        let earlier = earlier.map(|kept| kept.name.clone()).collect();
        let of_base = match self.facts.joins.get(&self.on_base(&last)) {
            Some(Joined::Conflict { paths }) => paths.clone(),
            _ => vec![],
        };
        let mut shares = vec![];
        for cause in causes {
            let mut share = self.conflict_alone(&cause, &last)?;
            share.retain(|path| !of_base.contains(path));
            shares.push(share);
        }
        shares.extend(with_base.then_some(of_base));
        let has_share = |share: &Vec<String>| share.iter().any(|path| reported.contains(path));
        let in_a_share = |path: &String| shares.iter().any(|share| share.contains(path));
        let proved = shares.iter().all(has_share) && reported.iter().all(in_a_share);
        if !proved && let Some(possible) = Possible::new(earlier, self.base_is_possible(&last)) {
            one.with = With::OneOf(possible);
        }
        Ok(one)
    }

    fn conflict_alone(&mut self, cause: &str, last: &Member) -> Result<Vec<String>, Fault> {
        let causes = self.members.iter().find(|one| one.branch.name == cause);
        let Some(cause) = causes.cloned() else {
            return Ok(vec![]);
        };
        let onto = if cause.own_base == self.base.tree {
            cause.tree
        } else {
            match self.pair(self.on_base(&cause))? {
                Joined::Tree(tree) => tree,
                Joined::Conflict { .. } => return Ok(vec![]),
            }
        };
        let member = last.branch.clone();
        Ok(match self.pair(Join { onto, member })? {
            Joined::Conflict { paths } => paths,
            Joined::Tree(_) => vec![],
        })
    }

    fn on_base(&self, member: &Member) -> Join {
        Join {
            onto: self.base.tree.clone(),
            member: member.branch.clone(),
        }
    }

    /// As in the decision: not when the member and the base passed together. On the base that it
    /// started from, that is the tree of the member.
    fn base_is_possible(&self, last: &Member) -> bool {
        match self.facts.joins.get(&self.on_base(last)) {
            Some(Joined::Tree(tree)) => {
                self.members.iter().all(|one| one.tree != *tree)
                    && self.facts.checks.get(tree) != Some(&Checked::Passed)
            }
            _ => true,
        }
    }

    fn pair(&mut self, join: Join) -> Result<Joined, Fault> {
        let known = self.facts.joins.get(&join).or(self.pairs.get(&join));
        if let Some(joined) = known {
            return Ok(joined.clone());
        }
        let joined = self.made(&join)?;
        self.pairs.insert(join, joined.clone());
        Ok(joined)
    }

    /// A member in conflict also joins each tree on the walk to the tree of that conflict, so that
    /// the decision proves no cause that Git contradicts.
    fn join(&mut self, asked: Join) -> Result<(), Fault> {
        let joined = self.made(&asked)?;
        let conflict = matches!(joined, Joined::Conflict { .. });
        let mut made = vec![(asked.clone(), joined)];
        if conflict {
            for onto in self.walk_to(&asked) {
                let earlier = Join {
                    onto,
                    member: asked.member.clone(),
                };
                if earlier != asked && !self.facts.joins.contains_key(&earlier) {
                    let joined = self.made(&earlier)?;
                    made.push((earlier, joined));
                }
            }
        }
        self.facts.joins.extend(made);
        Ok(())
    }

    /// The trees from which joins of the members before this one lead to the tree that it joins.
    fn walk_to(&self, asked: &Join) -> BTreeSet<String> {
        let place = |branch: &Branch| self.members.iter().position(|one| one.branch == *branch);
        let mut found = BTreeSet::new();
        let mut open = vec![(asked.onto.as_str(), place(&asked.member))];
        while let Some((tree, before)) = open.pop() {
            for (join, joined) in &self.facts.joins {
                let own = place(&join.member);
                let leads = matches!(joined, Joined::Tree(made) if made == tree) && own < before;
                if leads && found.insert((join.onto.as_str(), own)) {
                    open.push((&join.onto, own));
                }
            }
        }
        found.into_iter().map(|(tree, _)| tree.to_owned()).collect()
    }

    fn made(&self, join: &Join) -> Result<Joined, Fault> {
        let place = self
            .members
            .iter()
            .position(|one| one.branch == join.member)
            .ok_or(Fault::NotJoined(Commit::Base))?;
        let Member { own_base, tree, .. } = &self.members[place];
        match self.git.join(own_base, &join.onto, tree) {
            Ok(TreeJoin::Tree(tree)) => Ok(Joined::Tree(tree)),
            Ok(TreeJoin::Conflict(paths)) => Ok(Joined::Conflict { paths }),
            Err(_) => Err(Fault::NotJoined(member(place))),
        }
    }
}

fn member(place: usize) -> Commit {
    Commit::Member(u32::try_from(place).map_or(u32::MAX, |place| place.saturating_add(1)))
}

fn not_given(git: &ObjectGit, commit: Commit, id: &str) -> Option<Fault> {
    if !forms::is_object_id(id) {
        Some(Fault::BadCommit(commit))
    } else if !git.has_commit(id) {
        Some(Fault::NotLocal(commit))
    } else {
        None
    }
}

/// With no good base there is no member, only the faults that the head has alone.
fn read_member(
    git: &ObjectGit,
    base: Option<&str>,
    commit: Commit,
    one: &Ready,
    own_bases: &mut BTreeSet<String>,
) -> Result<Option<Member>, Vec<Fault>> {
    if let Some(fault) = not_given(git, commit, one.head) {
        return Err(vec![fault]);
    }
    let own_base = base.map(|base| git.merge_bases(base, one.head));
    let mut change = |own_base: &str| -> Result<_, GitError> {
        let tree = git.tree_of(own_base)?;
        own_bases.insert(tree.clone());
        Ok((tree, git.paths_between(own_base, one.head)?))
    };
    let (mut faults, mut changed) = (vec![], None);
    let mut unread = false;
    match own_base.as_ref().map(|found| found.as_deref()) {
        None => {}
        Some(Err(_)) => unread = true,
        Some(Ok([])) => faults.push(Fault::NoMergeBase(commit)),
        Some(Ok([own_base])) => changed = change(own_base).map_err(|_| unread = true).ok(),
        Some(Ok(_)) => faults.push(Fault::SeveralMergeBases(commit)),
    }
    let tree = git.tree_of(one.head).map_err(|_| unread = true).ok();
    if unread {
        faults.push(Fault::Unread(commit));
    }
    if !faults.is_empty() {
        return Err(faults);
    }
    Ok(tree.zip(changed).map(|(tree, (own_base, paths))| Member {
        branch: Branch {
            name: one.name.to_owned(),
            head: one.head.to_owned(),
        },
        tree,
        paths,
        own_base,
        passed_alone: one.passed_alone,
    }))
}
