use super::{Change, LAST_ROUND, Life, Refusal, data, line, stored, told_blocking};
use crate::git;

/// What the rounds of other branches give to a branch that has none.
#[derive(Default)]
pub(super) struct Other {
    /// The rounds that go on under this branch name.
    pub life: Option<Life>,
    /// Why none go on.
    pub why: String,
    /// The open must-fix points of rounds that do not go on.
    pub open: String,
}

/// Whether a refusal of a large change made this branch name, or `hard-eng push` proposed it. Its rounds read a part.
pub(super) fn is_part(branch: &str) -> bool {
    branch.rsplit_once("-part-").is_some_and(|(_, number)| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    })
}

impl Life {
    /// These rounds are a copy of the others with what came after it.
    fn goes_on_from(&self, other: &Life) -> bool {
        self.rounds.starts_with(&other.rounds) && self.history.goes_on_from(&other.history)
    }
}

/// The rounds of the one other branch whose last read head HEAD holds, for a diff with the same start, and the
/// open must-fix points of each other branch that ran out of rounds on files that this change writes too.
pub(super) fn other(change: &Change) -> Result<Other, Refusal> {
    let mut other = goes_on(change)?;
    other.open.push_str(&ran_out(change)?);
    Ok(other)
}

/// A branch that starts again after the last round, under another name or the same, keeps the open points of the old
/// one in sight, until the base holds what the old rounds read.
fn ran_out(change: &Change) -> Result<String, Refusal> {
    let Change {
        top,
        branch,
        base,
        head,
        start,
        ..
    } = change;
    if is_part(branch) {
        return Ok(String::new());
    }
    let records = stored::records(top)?.unwrap_or_default();
    let candidates: Vec<(&str, &Life, Vec<String>)> = records
        .iter()
        .flat_map(|record| {
            record
                .lives
                .iter()
                .map(move |life| (record.branch.as_str(), life))
        })
        .filter(|(_, life)| life.history.blocked_rounds() >= LAST_ROUND)
        .map(|(name, life)| {
            let points = life.blocking();
            let files = crate::review::blocking_files(&points);
            (
                name,
                life,
                files.into_iter().map(str::to_owned).collect::<Vec<_>>(),
            )
        })
        .filter(|(_, _, files)| !files.is_empty())
        .collect();
    if candidates.is_empty() {
        return Ok(String::new());
    }
    let paths: Vec<String> = git::paths_between(top, start, head)?
        .iter()
        .map(|path| git::plain_path(path.as_bytes()))
        .collect();
    let own = git::commits_outside(top, start, &[head])?;
    let mut open = String::new();
    for (name, life, files) in candidates {
        let Some(round) = life.rounds.last() else {
            continue;
        };
        if !files
            .iter()
            .any(|file| paths.iter().any(|path| path == file))
        {
            continue;
        }
        let read = &round.head;
        // A read head that Git no longer has can never land, so its points end with it.
        let is_landed = git::commits_outside(top, base, &[read])
            .map_or(true, |outside| !outside.contains(read));
        if is_landed || own.contains(read) {
            continue;
        }
        let text = format!(
            "The branch {} ran out of rounds with an open must-fix point in a file that this change writes too.",
            data(name)
        );
        line(&mut open, &text);
        told_blocking(&mut open, life);
    }
    Ok(open)
}

fn goes_on(change: &Change) -> Result<Other, Refusal> {
    let Change {
        top,
        branch,
        head,
        start,
        ..
    } = change;
    if is_part(branch) {
        return Ok(Other::default());
    }
    let records = stored::records(top)?.unwrap_or_default();
    let of_others = records
        .into_iter()
        .filter(|record| record.branch != *branch);
    let mut found: Vec<(String, Life)> = of_others
        .flat_map(|record| {
            let lives = record.lives.into_iter();
            lives.map(move |life| (record.branch.clone(), life))
        })
        .filter(|(_, life)| life.starts_at(start))
        .collect();
    if found.is_empty() {
        return Ok(Other::default());
    }
    let own = git::commits_outside(top, start, &[head])?;
    found.retain(|(_, life)| {
        life.rounds
            .last()
            .is_some_and(|round| own.contains(&round.head))
    });
    // A part can be read under any name, and the reviews of parts count together in their own way.
    if found.iter().any(|(branch, _)| is_part(branch)) {
        return Ok(Other::default());
    }
    // The rounds of a branch that went on from another one stand for both.
    found.sort_by_key(|(_, life)| {
        std::cmp::Reverse((
            life.rounds.len(),
            life.history.declines().len(),
            life.cases.len(),
        ))
    });
    let mut fitting: Vec<(String, Life)> = Vec::new();
    for (branch, life) in found {
        if !fitting.iter().any(|(_, more)| more.goes_on_from(&life)) {
            fitting.push((branch, life));
        }
    }
    // The rounds that read HEAD itself are told in another place.
    if fitting.iter().any(|(_, life)| life.has_read(change)) {
        return Ok(Other::default());
    }
    fitting.retain(|(_, life)| change.ended(life, &[]).is_none());
    if fitting.len() > 1 {
        return Ok(several(fitting));
    }
    let life = fitting.pop().map(|(branch, life)| Life {
        from: Some(branch),
        ..life
    });
    Ok(Other {
        life,
        ..Other::default()
    })
}

fn several(mut fitting: Vec<(String, Life)>) -> Other {
    fitting.sort_by(|(one, _), (two, _)| one.cmp(two));
    let mut names: Vec<String> = fitting.iter().map(|(branch, _)| data(branch)).collect();
    names.dedup();
    let who = match &names[..] {
        [one] => format!("The branch {one} has"),
        _ => format!("The branches {} have", names.join(" and ")),
    };
    let mut open = String::new();
    for (branch, life) in &fitting {
        if !life.blocking().is_empty() {
            let text = format!(
                "The rounds of the branch {} have an open must-fix point.",
                data(branch)
            );
            line(&mut open, &text);
            told_blocking(&mut open, life);
        }
    }
    Other {
        life: None,
        why: format!(
            "{who} rounds that read a part of this change, and none of them goes on here, because more than one fits.\n\n"
        ),
        open,
    }
}
