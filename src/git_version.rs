use crate::booking;
use crate::git::GitError;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// The oldest Git that joins a read change on a given base as review needs: older Git reads renames there all the
/// same, and takes no tree as the base.
const NEEDED: (u32, u32) = (2, 45);

static FOUND: OnceLock<Option<(u32, u32)>> = OnceLock::new();
static TOLD: OnceLock<()> = OnceLock::new();

/// Refuses a join on a given base with a Git older than 2.45, or one whose version cannot be read, and says so once.
pub(crate) fn joins(program: &Path) -> Result<(), GitError> {
    let found = *FOUND.get_or_init(|| read(program));
    let told = match found {
        Some(version) if version >= NEEDED => return Ok(()),
        Some((major, minor)) => format!("this Git is {major}.{minor}"),
        None => "the version of this Git cannot be read".to_owned(),
    };
    let why = format!(
        "{told}, and Git 2.45 or newer is needed to carry a read change onto another base. Next step: install Git 2.45 or newer"
    );
    TOLD.get_or_init(|| eprintln!("hard-eng: {why}"));
    Err(GitError(why))
}

fn read(program: &Path) -> Option<(u32, u32)> {
    let mut command = Command::new(program);
    command.arg("--version").env_clear();
    let output = booking::output(&mut command, Stdio::null()).ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let number = text
        .strip_prefix("git version ")?
        .split_whitespace()
        .next()?;
    let mut parts = number.split('.').map(str::parse::<u32>);
    Some((parts.next()?.ok()?, parts.next()?.ok()?))
}
