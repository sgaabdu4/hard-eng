use super::{Change, Life, Refusal, Round, escaped};
use crate::delicate::is_delicate;
use crate::git::{self, GitError, ObjectGit, TreeJoin};
use crate::tools::sha256_hex;

/// The most bytes of a brief that holds its diff. A client was seen to cut a prompt at 191,586 bytes with no word.
pub(super) const MOST_SHOWN: usize = 150_000;
/// More new files than this are not named a second time beside the list of changed files.
const MOST_NAMED: usize = 500;

/// What the next reviewer has to read of a change.
pub(super) enum Part {
    Whole {
        why: String,
    },
    /// The rest of the change was read in the round before this one.
    New {
        why: String,
        /// The head that the last round read.
        read: String,
        /// The commit or the tree that holds what was read, on the present start of the diff.
        from: String,
        patch: Vec<u8>,
    },
}

impl Part {
    /// The text that a reply repeats, so that it counts for the lines that its brief showed.
    pub(super) fn key(&self, change: &Change) -> String {
        match self {
            Part::Whole { .. } => change.diff(),
            Part::New { read, .. } => format!("{} after {read}", change.diff()),
        }
    }

    /// A text that only the end of the brief shows, so that a reply made from its first part does not count.
    pub(super) fn end_mark(&self, change: &Change) -> String {
        let mark = sha256_hex(format!("end of {}", self.key(change)).as_bytes());
        mark.chars().take(12).collect()
    }

    pub(super) fn after(self) -> Option<String> {
        match self {
            Part::Whole { .. } => None,
            Part::New { read, .. } => Some(read),
        }
    }
}

/// What the last round read, on the present start of the diff.
pub(super) enum Read {
    /// The commit or the tree that holds it, and how the branch moved since then.
    At { from: String, moved: Option<String> },
    /// It cannot be put there, for this reason.
    Lost(String),
}

pub(super) fn read_on_start(
    change: &Change,
    objects: &ObjectGit,
    newest: &Round,
) -> Result<Read, Refusal> {
    let Change {
        top, head, start, ..
    } = change;
    let read = &newest.head;
    let holds = |tip: &str, commit: &str| {
        git::commits_outside(top, tip, &[commit]).map(|outside| !outside.contains(commit))
    };
    let moved = if !holds(head, read)? {
        if holds(read, head)? {
            return Ok(Read::Lost(format!(
                "HEAD went back to a commit before the last read head {read}, so read the whole diff.\n\n"
            )));
        }
        format!(
            "HEAD does not hold the last read head {read}, as after a rebase, an amend or a reset"
        )
    } else if newest.start == *start {
        return Ok(Read::At {
            from: read.clone(),
            moved: None,
        });
    } else if holds(read, start)? {
        return Ok(Read::Lost(format!(
            "The last round read a diff for another base, from {}, so read the whole diff.\n\n",
            newest.start
        )));
    } else {
        format!("The branch was joined with the base since the last read head {read}")
    };
    // An attribute of the project could hide a conflict.
    let empty = objects.empty_tree().to_owned();
    Ok(
        match objects.join_read(&empty, [&newest.start, start, read]) {
            Ok(TreeJoin::Tree(from)) => Read::At {
                from,
                moved: Some(moved),
            },
            Ok(TreeJoin::Conflict) => Read::Lost(format!(
                "{moved}, and Git cannot put the read change on the present base with no conflict, so read the whole diff.\n\n"
            )),
            Err(GitError(why)) => {
                Read::Lost(format!("{moved}, and {why}. Read the whole diff.\n\n"))
            }
        },
    )
}

/// Each line that is not in the new part was read by the last round, or is on the base.
pub(super) fn part(
    change: &Change,
    objects: &ObjectGit,
    life: Option<&Life>,
) -> Result<Part, Refusal> {
    let Change { head, start, .. } = change;
    let whole = |why: String| Ok(Part::Whole { why });
    let Some(newest) = life.and_then(|life| life.rounds.last()) else {
        return whole(String::new());
    };
    let read = &newest.head;
    let (from, moved) = match read_on_start(change, objects, newest)? {
        Read::At { from, moved } => (from, moved),
        Read::Lost(why) => return whole(why),
    };
    let paths = objects.paths_between(&from, head)?;
    let mut why = match &moved {
        None => {
            format!("Focus on the commits since the last read head, {read}..{head}. They change:\n")
        }
        Some(moved) if paths.is_empty() => {
            return whole(format!("{moved}, so read the whole diff.\n\n"));
        }
        Some(moved) => format!(
            "{moved}. Focus on what HEAD has over the read change on the present base, {from}..{head}. It changes:\n"
        ),
    };
    if paths.is_empty() {
        why.push_str("  no file\n\n");
        return whole(why);
    }
    if paths.len() > MOST_NAMED {
        why.push_str(&format!("  {} files, too many to name here\n", paths.len()));
    } else {
        for path in &paths {
            why.push_str(&format!("  {path}\n"));
        }
    }
    why.push('\n');
    let delicate: Vec<&str> = paths
        .iter()
        .map(String::as_str)
        .filter(|path| is_delicate(path))
        .collect();
    if !delicate.is_empty() {
        why.push_str(&format!(
            "Read the whole diff again, because the new lines are in a file with rights, payments or data: {}.\n\n",
            delicate.join(", ")
        ));
        return whole(why);
    }
    if objects.lacks(&from, head)?.is_some() {
        return whole(why);
    }
    let patch = objects.patch(&from, head)?;
    // A file that was binary at the read head shows no content in the new diff alone.
    let binaries = objects.binaries(start, head)?;
    let hidden = objects.binaries(&from, head)?;
    let is_shown = hidden.iter().all(|path| binaries.contains(path));
    if !is_shown
        || escaped(&patch).len() > MOST_SHOWN
        || patch.len() >= objects.patch(start, head)?.len()
    {
        return whole(why);
    }
    Ok(Part::New {
        why,
        read: read.clone(),
        from,
        patch,
    })
}
