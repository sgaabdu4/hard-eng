use super::joined::reached;
use super::{
    Change, Kind, Life, Loop, Record, Refusal, Round, data, decide, place_word, shelf_folder,
};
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
    let empty = objects.empty_tree().to_owned();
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

pub(super) fn elsewhere(change: &Change) -> Result<Elsewhere, Refusal> {
    elsewhere_at(&change.top, &change.start, &change.head)
}

fn elsewhere_at(top: &Path, start: &str, head: &str) -> Result<Elsewhere, Refusal> {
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
            None => Elsewhere::Parts(reached(top, &records, start, head)?.lives()),
        },
        Stored::Outdated {
            branch,
            read,
            start: from,
            points: 0,
        } if from == start && is_documents_since(top, &read, head)? => {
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
    let mut own = git::commits(root, Some(start), head)?;
    own.retain(|(id, _)| outside.contains(id));
    // A HEAD on the branch itself is no join: a clone can take the branch under review as its default.
    if own.is_empty() || own.iter().any(|(_, parents)| parents.len() != 2) {
        return Ok(None);
    }
    let Ok(objects) = ObjectGit::open(root) else {
        return Ok(None);
    };
    let empty = objects.empty_tree().to_owned();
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
    stored_seen(root, start, head).map(|(found, _)| found)
}

/// What `stored` read on its way, so that no later search reads it again.
#[derive(Default)]
pub(crate) struct Seen {
    records: Vec<Record>,
    tree: String,
    own: BTreeSet<String>,
    /// The rounds of other diffs that settle the head.
    settling: Vec<Life>,
}

pub(crate) fn stored_seen(root: &Path, start: &str, head: &str) -> Result<(Stored, Seen), String> {
    let records = match records(root).map_err(|Refusal(why)| why)? {
        Ok(records) => records,
        Err(damaged) => return Ok((Stored::Unreadable(damaged), Seen::default())),
    };
    let fault = |error: git::GitError| error.0;
    let tree = git::tree_of(root, head).map_err(fault)?;
    let own = git::commits_outside(root, start, &[head]).map_err(fault)?;
    let mut seen = Seen {
        records,
        tree,
        own,
        settling: Vec::new(),
    };
    let found = judged(root, start, head, &mut seen)?;
    Ok((found, seen))
}

fn judged(root: &Path, start: &str, head: &str, seen: &mut Seen) -> Result<Stored, String> {
    let Seen {
        records,
        tree,
        own,
        settling,
    } = seen;
    let fault = |error: git::GitError| error.0;
    let stands_here = |branch: &str| {
        git::resolve(root, &format!("refs/heads/{branch}")).is_ok_and(|tip| tip == head)
    };
    let (mut clean, mut open, mut outdated) = (false, None, None::<(&String, &Round, usize)>);
    let (mut read_before, mut is_own_open) = (Vec::new(), false);
    for Record { branch, lives, .. } in records.iter() {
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
                && (read == head || git::tree_of(root, read).is_ok_and(|read| read == *tree));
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
                    read_before.push(((branch, round, points), life));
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
        for (found, life) in read_before {
            if is_documents_since(root, &found.1.head, head).map_err(fault)? {
                outdated = Some(found);
                settling.push(life.clone());
                break;
            }
        }
    }
    if !clean
        && open.is_none()
        && outdated.is_none_or(|(.., points)| points == 0)
        && let Some(held) = held(root, records, start, tree)?.pop()
    {
        return Ok(match held.points {
            0 => {
                settling.push(held.life);
                Stored::Clean
            }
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
    if !clean && open.is_none() && !is_own_open && outdated.is_none_or(|(.., points)| points == 0) {
        let reached = reached(root, records, start, head).map_err(fault)?;
        if reached.is_whole() {
            settling.extend(reached.lives());
            return Ok(Stored::Clean);
        }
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

pub(super) fn open_points(life: &Life) -> Result<usize, String> {
    let history = life.history.clone();
    let files = BTreeMap::new();
    let decided = decide(&Loop { history, files })
        .map_err(|fault| format!("a stored review round cannot be judged: {fault}"))?;
    Ok(decided.points.iter().filter(|point| point.blocks()).count())
}

/// Such a record can be whole, so nothing asks to remove it.
pub(super) fn unread(file: &Path, error: &std::io::Error) -> Refusal {
    Refusal(format!(
        "the stored review {} cannot be read: {error}. Next step: make the file readable, and then the same command again.",
        git::shown(file)
    ))
}

/// With a damaged record nobody can say what was read, so the list of the parts would ask for all of it again.
pub(super) fn damaged(files: &[PathBuf]) -> Refusal {
    for file in files {
        if let Err(error) = fs::read(file) {
            return unread(file, &error);
        }
    }
    let words: Vec<String> = files.iter().map(|file| git::shell_word(file)).collect();
    let names: Vec<String> = files.iter().map(|file| git::shown(file)).collect();
    Refusal(format!(
        "the stored review {} is damaged, so no stored review counts, and an open point in it is lost. Next step: run `rm {}`, and then the same command again.",
        names.join(", "),
        words.join(" ")
    ))
}

/// The record of each branch, or each file that is not one.
pub(super) fn records(root: &Path) -> Result<Result<Vec<Record>, Vec<PathBuf>>, Refusal> {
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

/// Each must-fix point of this change that a reason settled and no repair, for the person who merges.
pub(crate) fn declined(root: &Path, seen: &Seen) -> Result<Vec<String>, String> {
    let declined = |life: &Life| -> Vec<String> {
        let declines = life.history.declines().into_iter();
        declines
            .filter(|(finding, _)| finding.kind() == Kind::MustFix)
            .map(|(finding, decline)| {
                let [claim, reason] = [finding.claim(), decline.reason()].map(data);
                format!(
                    "{} \"{claim}\", declined with \"{reason}\"",
                    place_word(finding)
                )
            })
            .collect()
    };
    let lives = seen.records.iter().flat_map(|record| &record.lives);
    let lives: Vec<&Life> = lives.filter(|life| !declined(life).is_empty()).collect();
    // A round of another commit with the same files counts too. One start of Git names all their trees.
    let heads = lives.iter().flat_map(|life| &life.rounds);
    let others: BTreeSet<&str> = heads
        .map(|round| round.head.as_str())
        .filter(|head| !seen.own.contains(*head))
        .collect();
    let others = Vec::from_iter(others);
    let trees = git::trees_named(root, &others).map_err(|error| error.0)?;
    let same: BTreeSet<&str> = others
        .into_iter()
        .zip(trees)
        .filter_map(|(head, tree)| (tree.as_ref() == Some(&seen.tree)).then_some(head))
        .collect();
    let mine = lives.into_iter().filter(|life| {
        life.rounds
            .iter()
            .any(|round| seen.own.contains(&round.head) || same.contains(round.head.as_str()))
    });
    let mut told: Vec<String> = mine.chain(&seen.settling).flat_map(declined).collect();
    told.sort();
    told.dedup();
    Ok(told)
}
