use super::{Change, data};
use crate::git::{self, Between, GitError};
use std::collections::BTreeMap;

/// Why a first reply with no finding does not show where it walked the questions of the brief.
pub(super) fn fault(change: &Change, checked: &[String]) -> Result<Option<String>, GitError> {
    const RULE: &str = "with no finding, a first round lists in \"checked\" a changed line, as <file>:<line>, for each question of the brief that it walked";
    if checked.is_empty() {
        return Ok(Some(format!("it names no changed line it walked; {RULE}")));
    }
    let Change {
        top, start, head, ..
    } = change;
    let named: Vec<&str> = checked
        .iter()
        .filter_map(|entry| Some(entry.rsplit_once(':')?.0))
        .collect();
    let changed = git::added_between_matching(top, start, head, |path| named.contains(&path))?;
    let is_edit = |file: &&str| {
        matches!(changed.get(*file), Some(Between::Added(lines)) if lines.is_empty())
            || matches!(changed.get(*file), Some(Between::Deleted))
    };
    let cut: Vec<&str> = named.iter().copied().filter(is_edit).collect();
    let removed = if cut.is_empty() {
        BTreeMap::new()
    } else {
        git::removed_between(top, start, head, |path| cut.contains(&path))?
    };
    let mut wrong = Vec::new();
    for entry in checked {
        let walked = entry
            .rsplit_once(':')
            .and_then(|(file, line)| Some((file, changed.get(file)?, line.parse::<u32>().ok()?)))
            .is_some_and(|(file, between, line)| match between {
                Between::Added(lines) if !lines.is_empty() => {
                    lines.iter().any(|(at, _)| *at == line)
                }
                // A text file that lost lines is walked at one of them, by its number at the start.
                _ => match removed.get(file) {
                    Some(Some(lines)) if !lines.is_empty() => lines.contains(&line),
                    _ => line > 0,
                },
            });
        if !walked {
            wrong.push(data(entry));
        }
    }
    if !wrong.is_empty() {
        return Ok(Some(format!(
            "\"checked\" names {}, which is no changed line; a line taken out counts by its number before the change; {RULE}",
            wrong.join(", ")
        )));
    }
    Ok(None)
}
