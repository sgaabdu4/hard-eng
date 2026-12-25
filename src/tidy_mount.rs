//! What is mounted in a worktree. Git would empty it together with the worktree.
use crate::git;
use crate::plain::one_line;
use crate::tidy_work::{Why, unread, why};
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// Where Linux tells what is mounted.
pub(crate) const TABLE: &str = "/proc/self/mountinfo";

/// A path of the table, which writes a space and the like as a backslash and three octal digits.
fn unescaped(word: &[u8]) -> PathBuf {
    let mut bytes = Vec::new();
    let mut rest = word;
    while let Some((first, more)) = rest.split_first() {
        let coded = more
            .get(..3)
            .filter(|_| *first == b'\\')
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 8).ok());
        bytes.push(coded.unwrap_or(*first));
        rest = more
            .get(if coded.is_some() { 3 } else { 0 }..)
            .unwrap_or_default();
    }
    PathBuf::from(OsString::from_vec(bytes))
}

/// The first folder or file at or below `tree` on which something is mounted.
fn mounted_in(table: &Path, tree: &Path) -> Result<Option<PathBuf>, String> {
    let told = fs::read(table)
        .map_err(|error| format!("this system does not tell what is mounted ({error})"))?;
    let points = told
        .split(|byte| *byte == b'\n')
        .filter_map(|line| line.split(|byte| *byte == b' ').nth(4));
    Ok(points.map(unescaped).find(|point| point.starts_with(tree)))
}

/// Only Linux has the table, and only there does `tidy` remove a worktree.
pub(crate) fn refuse_mount(table: &Path, tree: &Path) -> Result<(), Why> {
    if !cfg!(target_os = "linux") {
        return Ok(());
    }
    let Some(point) = mounted_in(table, tree).map_err(unread)? else {
        return Ok(());
    };
    let inside = point.strip_prefix(tree).ok();
    let name = inside
        .filter(|one| !one.as_os_str().is_empty())
        .map_or_else(|| "it".to_owned(), |one| one_line(&git::shown(one)));
    Err(why(
        format!("something is mounted at {name}"),
        "unmount it with `umount`, then run `hard-eng tidy` again",
    ))
}
