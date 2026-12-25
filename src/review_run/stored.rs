use super::{Change, Life, Loop, Point, Record, Refusal, Round, Step, decide, shelf_folder};
use crate::git::{self, GitError, ObjectGit, TreeJoin};
use crate::small_change::{is_documents, parts};
use crate::tools::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// What the stored rounds of all branches of the clone say about one diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stored {
    Clean,
    Open {
        branch: String,
        points: usize,
    },
    /// The last round read another diff, and left this many points open.
    Outdated {
        branch: String,
        read: String,
        start: String,
        points: usize,
    },
    Missing,
    /// HEAD holds nothing but commits of this remote branch and Git's own merges of them.
    Landed(String),
    Unreadable(Vec<PathBuf>),
}

impl Stored {
    pub(crate) fn is_settled(&self) -> bool {
        matches!(self, Stored::Clean | Stored::Landed(_))
    }
}

/// A stored round that read the same change on another base commit or in other commits.
pub(super) struct Held {
    pub life: Life,
    pub branch: String,
    pub read: String,
    start: String,
    points: usize,
}

/// The change is the same when Git's own join of a read diff with the present start gives the tree of HEAD.
/// An open round goes before a clean one, unless the clean one read the change on a later base.
/// These are each open round that no clean one settles, or else one clean round.
fn held(root: &Path, records: &[Record], start: &str, tree: &str) -> Result<Vec<Held>, String> {
    let Ok(objects) = ObjectGit::open(root) else {
        return Ok(Vec::new());
    };
    let fault = |error: git::GitError| error.0;
    let empty = git::empty_tree(root).map_err(fault)?;
    let (mut clean, mut open) = (Vec::new(), Vec::new());
    for record in records {
        for life in &record.lives {
            let Some(round) = life.rounds.last() else {
                continue;
            };
            let joined = objects.join_read(&empty, [&round.start, start, &round.head]);
            if !matches!(joined, Ok(TreeJoin::Tree(joined)) if joined == tree) {
                continue;
            }
            let points = open_points(life)?;
            let found = Held {
                life: life.clone(),
                branch: record.branch.clone(),
                read: round.head.clone(),
                start: round.start.clone(),
                points,
            };
            if points > 0 { &mut open } else { &mut clean }.push(found);
        }
    }
    let mut unsettled = Vec::new();
    for held in open {
        let mut is_settled = false;
        for later in clean.iter().filter(|later| later.start != held.start) {
            let outside =
                git::commits_outside(root, &later.start, &[&held.start]).map_err(fault)?;
            is_settled |= !outside.contains(&held.start);
        }
        if !is_settled {
            unsettled.push(held);
        }
    }
    if unsettled.is_empty() {
        unsettled.extend(clean.pop());
    }
    Ok(unsettled)
}

/// The rounds that changed no other file than this change does, each with whether it left a must-fix point open.
fn within<'a>(
    objects: &ObjectGit,
    records: &'a [Record],
    start: &str,
    head: &str,
) -> Result<Vec<(&'a Life, &'a Round, bool)>, GitError> {
    let changed: BTreeSet<String> = objects.paths_between(start, head)?.into_iter().collect();
    let mut found = Vec::new();
    for life in records.iter().flat_map(|record| &record.lives) {
        let Some(round) = life.rounds.last() else {
            continue;
        };
        // Git can have lost the commits of an old round.
        let Ok(paths) = objects.paths_between(&round.start, &round.head) else {
            continue;
        };
        if !paths.is_empty() && paths.iter().all(|path| changed.contains(path)) {
            let is_open = open_points(life).map_or(true, |points| points > 0);
            found.push((life, round, is_open));
        }
    }
    Ok(found)
}

/// The trees that clean rounds reach from the start of a change, when Git's own join puts one read diff on the
/// other. When they reach the tree of HEAD, each line of the change was read. A part with an open must-fix point
/// reaches nothing, also when another round found the same part clean.
fn reached(
    root: &Path,
    records: &[Record],
    start: &str,
    head: &str,
) -> Result<BTreeSet<String>, GitError> {
    const MOST_JOINS: usize = 1_000;
    let Ok(objects) = ObjectGit::open(root) else {
        return Ok(BTreeSet::new());
    };
    let rounds = within(&objects, records, start, head)?;
    let empty = git::empty_tree(root)?;
    let goal = objects.tree_of(head)?;
    let first = objects.tree_of(start)?;
    let mut trees = BTreeSet::from([first.clone()]);
    let mut waiting = vec![first];
    let mut joins = 0;
    while let Some(tree) = waiting.pop() {
        let (mut clean, mut open) = (BTreeSet::new(), BTreeSet::new());
        for (_, round, is_open) in &rounds {
            joins += 1;
            if joins > MOST_JOINS {
                return Ok(trees);
            }
            if let Ok(TreeJoin::Tree(next)) =
                objects.join_read(&empty, [&round.start, &tree, &round.head])
            {
                if *is_open { &mut open } else { &mut clean }.insert(next);
            }
        }
        for next in clean.difference(&open) {
            if trees.insert(next.clone()) {
                waiting.push(next.clone());
            }
        }
        if trees.contains(&goal) {
            break;
        }
    }
    Ok(trees)
}

/// The trees that the clean rounds of all branches reach from the start of this change.
pub(super) fn read_trees(change: &Change) -> Result<BTreeSet<String>, Refusal> {
    let Change {
        top, start, head, ..
    } = change;
    Ok(match records(top)? {
        Ok(records) => reached(top, &records, start, head)?,
        Err(_) => BTreeSet::new(),
    })
}

/// What the rounds of all branches say about the change of a HEAD that this branch has not read.
pub(super) enum Elsewhere {
    Clean(Held),
    /// A clean round read all but documents, which came later.
    Documents(Life, String),
    Open(Vec<Held>),
    Landed(String),
    /// Clean rounds of several parts are together the whole change.
    Parts(Vec<Life>),
    Nothing,
}

pub(super) fn elsewhere(change: &Change, objects: &ObjectGit) -> Result<Elsewhere, Refusal> {
    let Change {
        top, start, head, ..
    } = change;
    let Ok(records) = records(top)? else {
        return Ok(Elsewhere::Nothing);
    };
    let tree = git::tree_of(top, head)?;
    let mut found = held(top, &records, start, &tree).map_err(Refusal)?;
    if found.iter().any(|held| held.points > 0) {
        return Ok(Elsewhere::Open(found));
    }
    // The merge decision has to say the same.
    Ok(match stored(top, start, head).map_err(Refusal)? {
        Stored::Clean => match found.pop() {
            Some(held) => Elsewhere::Clean(held),
            None => Elsewhere::Parts(
                within(objects, &records, start, head)?
                    .into_iter()
                    .filter(|(.., is_open)| !is_open)
                    .map(|(life, ..)| life.clone())
                    .collect(),
            ),
        },
        Stored::Outdated {
            branch,
            read,
            start: from,
            points: 0,
        } if from == *start && is_documents_since(top, &read, head)? => {
            let of_branch = records.iter().filter(|record| record.branch == branch);
            let mut lives = of_branch.flat_map(|record| &record.lives);
            let life = lives.find(|life| {
                let last = life.rounds.last();
                last.is_some_and(|round| round.head == read && round.start == from)
            });
            life.map_or(Elsewhere::Nothing, |life| {
                Elsewhere::Documents(life.clone(), read)
            })
        }
        Stored::Landed(branch) => Elsewhere::Landed(branch),
        _ => Elsewhere::Nothing,
    })
}

/// The default branch of the remote, when each commit after `start` is on it or is a merge that Git
/// makes in the same way with no hand.
fn landed(root: &Path, start: &str, head: &str) -> Result<Option<String>, GitError> {
    let Some(name) = git::origin_default(root)? else {
        return Ok(None);
    };
    let name = format!("origin/{name}");
    let Ok(tip) = git::resolve(root, &format!("refs/remotes/{name}")) else {
        return Ok(None);
    };
    let outside = git::commits_outside(root, &tip, &[head])?;
    let mut own = git::history(root, start, head)?;
    own.retain(|(id, _)| outside.contains(id));
    // A HEAD on the branch itself is no join: a clone can take the branch under review as its default.
    if own.is_empty() || own.iter().any(|(_, parents)| parents.len() != 2) {
        return Ok(None);
    }
    let Ok(objects) = ObjectGit::open(root) else {
        return Ok(None);
    };
    let empty = git::empty_tree(root)?;
    for (id, parents) in &own {
        let [ours, theirs] = &**parents else {
            return Ok(None);
        };
        let tree = git::tree_of(root, id)?;
        let made = objects.join_parents(&empty, [ours, theirs]);
        if !matches!(made, Ok(TreeJoin::Tree(made)) if made == tree) {
            return Ok(None);
        }
    }
    Ok(Some(name))
}

/// A round counts for the diff that starts at `start` and ends in the tree of `head`. A clean one also counts when it holds there.
pub(crate) fn stored(root: &Path, start: &str, head: &str) -> Result<Stored, String> {
    let records = match records(root).map_err(|Refusal(why)| why)? {
        Ok(records) => records,
        Err(damaged) => return Ok(Stored::Unreadable(damaged)),
    };
    let fault = |error: git::GitError| error.0;
    let tree = git::tree_of(root, head).map_err(fault)?;
    let own = git::commits_outside(root, start, &[head]).map_err(fault)?;
    let stands_here = |branch: &str| {
        git::resolve(root, &format!("refs/heads/{branch}")).is_ok_and(|tip| tip == head)
    };
    let (mut clean, mut open, mut outdated) = (false, None, None::<(&String, &Round, usize)>);
    let (mut read_before, mut is_own_open) = (Vec::new(), false);
    for Record { branch, lives, .. } in &records {
        for (place, life) in lives.iter().enumerate() {
            let Some(round) = life.rounds.last() else {
                continue;
            };
            let Round {
                head: read,
                start: from,
                ..
            } = round;
            let is_same = from == start
                && (read == head || git::tree_of(root, read).is_ok_and(|read| read == tree));
            if is_same {
                match open_points(life)? {
                    0 => clean = true,
                    points if stands_here(branch) => {
                        return Ok(Stored::Open {
                            branch: branch.clone(),
                            points,
                        });
                    }
                    points => open = Some((branch, points)),
                }
            } else {
                let is_own = own.contains(read) || stands_here(branch);
                if !is_own && from != start {
                    continue;
                }
                let points = open_points(life)?;
                if points == 0 && from == start {
                    read_before.push((branch, round, points));
                }
                if !is_own {
                    continue;
                }
                is_own_open |= points > 0
                    && stands_here(branch)
                    && (own.contains(read) || !read_clean_later(&lives[place + 1..], start)?);
                if outdated.is_none_or(|(.., most)| points >= most) {
                    outdated = Some((branch, round, points));
                }
            }
        }
    }
    // Such a round holds for the head, so no open point of another branch on an older commit hides it.
    if !clean && open.is_none() && !is_own_open {
        for found in read_before {
            if is_documents_since(root, &found.1.head, head).map_err(fault)? {
                outdated = Some(found);
                break;
            }
        }
    }
    if !clean
        && open.is_none()
        && outdated.is_none_or(|(.., points)| points == 0)
        && let Some(held) = held(root, &records, start, &tree)?.pop()
    {
        return Ok(match held.points {
            0 => Stored::Clean,
            points => Stored::Open {
                branch: held.branch,
                points,
            },
        });
    }
    if !clean
        && open.is_none()
        && outdated.is_none_or(|(.., points)| points == 0)
        && let Some(branch) = landed(root, start, head).map_err(fault)?
    {
        return Ok(Stored::Landed(branch));
    }
    if !clean
        && open.is_none()
        && !is_own_open
        && outdated.is_none_or(|(.., points)| points == 0)
        && reached(root, &records, start, head)
            .map_err(fault)?
            .contains(&tree)
    {
        return Ok(Stored::Clean);
    }
    Ok(match (clean, open, outdated) {
        (true, ..) => Stored::Clean,
        (_, Some((branch, points)), _) => Stored::Open {
            branch: branch.clone(),
            points,
        },
        (_, _, Some((branch, round, points))) => Stored::Outdated {
            branch: branch.clone(),
            read: round.head.clone(),
            start: round.start.clone(),
            points,
        },
        _ => Stored::Missing,
    })
}

/// Whether a clean round of the same branch came after commits that the branch then rewrote.
fn read_clean_later(later: &[Life], start: &str) -> Result<bool, String> {
    for life in later {
        let last = life.rounds.last();
        if last.is_some_and(|round| round.start == start) && open_points(life)? == 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether HEAD has the files of the read head and only texts for people beside them. HEAD need not
/// hold that commit, and Git can have lost it then.
pub(crate) fn is_documents_since(root: &Path, read: &str, head: &str) -> Result<bool, GitError> {
    if git::tree_of(root, read).is_err() {
        return Ok(false);
    }
    let edits = git::edits_between(root, read, head)?;
    Ok(is_documents(&edits, &parts(root, head, &edits)?))
}

fn open_points(life: &Life) -> Result<usize, String> {
    let history = life.history.clone();
    let files = BTreeMap::new();
    let decided = decide(&Loop { history, files })
        .map_err(|fault| format!("a stored review round cannot be judged: {fault}"))?;
    let points = decided.points.iter().filter(|point| Point::blocks(point));
    Ok(match decided.step {
        Step::Clean => 0,
        _ => points.count().max(1),
    })
}

/// The record of each branch, or each file that is not one.
fn records(root: &Path) -> Result<Result<Vec<Record>, Vec<PathBuf>>, Refusal> {
    let folder = shelf_folder(root)?;
    let unread = |error| Refusal(format!("{} cannot be read: {error}", git::shown(&folder)));
    let entries = match fs::read_dir(&folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Ok(Vec::new())),
        entries => entries.map_err(unread)?,
    };
    let (mut records, mut damaged) = (Vec::new(), Vec::new());
    for entry in entries {
        let file = entry.map_err(unread)?.path();
        if file.extension().is_none_or(|kind| kind != "json") {
            continue;
        }
        let named = |record: &Record| {
            let name = format!("{}.json", sha256_hex(record.branch.as_bytes()));
            file.file_name().is_some_and(|own| own == name.as_str())
        };
        let record = fs::read(&file).ok().and_then(|bytes| Record::read(&bytes));
        match record.filter(named) {
            Some(record) => records.push(record),
            None => damaged.push(file),
        }
    }
    if !damaged.is_empty() {
        damaged.sort();
        return Ok(Err(damaged));
    }
    records.sort_by(|left, right| left.branch.cmp(&right.branch));
    Ok(Ok(records))
}
