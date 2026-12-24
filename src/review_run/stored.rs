use super::{Life, Loop, Point, Record, Refusal, Round, Step, decide, shelf_folder};
use crate::git;
use crate::tools::sha256_hex;
use std::collections::BTreeMap;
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
        points: usize,
    },
    Missing,
    Unreadable(Vec<PathBuf>),
}

/// A round counts for the diff that starts at `start` and ends in the tree of `head`.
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
    let (mut clean, mut open, mut outdated) = (false, None, None::<(&String, &String, usize)>);
    for Record { branch, lives, .. } in &records {
        for life in lives {
            let Some(Round {
                head: read,
                start: from,
                ..
            }) = life.rounds.last()
            else {
                continue;
            };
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
            } else if own.contains(read) || stands_here(branch) {
                let points = open_points(life)?;
                if outdated.is_none_or(|(.., most)| points >= most) {
                    outdated = Some((branch, read, points));
                }
            }
        }
    }
    Ok(match (clean, open, outdated) {
        (true, ..) => Stored::Clean,
        (_, Some((branch, points)), _) => Stored::Open {
            branch: branch.clone(),
            points,
        },
        (_, _, Some((branch, read, points))) => Stored::Outdated {
            branch: branch.clone(),
            read: read.clone(),
            points,
        },
        _ => Stored::Missing,
    })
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
