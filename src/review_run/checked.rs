use super::{Change, data};
use crate::git::{self, Between, GitError};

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
    let mut wrong = Vec::new();
    for entry in checked {
        let walked = entry
            .rsplit_once(':')
            .and_then(|(file, line)| Some((changed.get(file)?, line.parse::<u32>().ok()?)))
            .is_some_and(|(between, line)| match between {
                Between::Added(lines) if !lines.is_empty() => {
                    lines.iter().any(|(at, _)| *at == line)
                }
                _ => line > 0,
            });
        if !walked {
            wrong.push(data(entry));
        }
    }
    if !wrong.is_empty() {
        return Ok(Some(format!(
            "\"checked\" names {}, which is no changed line; {RULE}",
            wrong.join(", ")
        )));
    }
    Ok(None)
}
