//! `check` and `verify` see only the folder that they judge. Started in a folder below the top, they
//! name the changed files beside it, so that their pass is not read as one for those too.

use crate::git::{self, shell_word};
use crate::hook;
use crate::plain;
use crate::whole::some;
use crate::work::{CheckError, Summary, io};
use std::path::Path;

pub(crate) fn told(
    command: &str,
    root: &Path,
    base: &str,
    mut summary: Summary,
) -> Result<Summary, CheckError> {
    // The usual run stands at the top, where Git has nothing to say.
    if root.join(".git").exists() {
        return Ok(summary);
    }
    let folder = git::prefix(root)?;
    if folder.is_empty() {
        return Ok(summary);
    }
    let top = git::repository(root)?;
    let from = git::compared(root, base)?.from;
    let changes = git::changes(&top, &from)?;
    let outside: Vec<&str> = changes
        .iter()
        .map(|change| change.path.as_str())
        .filter(|path| !path.starts_with(&folder))
        .collect();
    let Some(first) = outside.first() else {
        return Ok(summary);
    };
    let root = root.canonicalize().map_err(io)?;
    let above = root.parent().map(hook::project_of).transpose();
    let above = above.map_err(CheckError)?.flatten().unwrap_or(top);
    let count = u64::try_from(outside.len()).unwrap_or(u64::MAX);
    let line = plain::one_line(&format!(
        "not looked at: {} outside {folder}, first {first}. Next step: run the command for their project folder too, such as `hard-eng {command} --base {} --root {}`",
        some(count, "changed file"),
        shell_word(Path::new(base)),
        shell_word(&above)
    ));
    let before_end = summary.lines.len().saturating_sub(1);
    summary.lines.insert(before_end, line);
    Ok(summary)
}
