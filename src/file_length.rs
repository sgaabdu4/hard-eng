//! A file written by hand that a change makes too long to be read whole.

use crate::foreign;
use crate::git::{self, Change};
use crate::own_format::Split;
use crate::reformatted::Reformatted;
use crate::work::{CheckError, has_modules_folder};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) const RULE: &str = "file-length";
const MOST: usize = 1000;
const ENDINGS: [&str; 12] = [
    "bash", "cjs", "cts", "dart", "js", "jsx", "mjs", "mts", "py", "sh", "ts", "tsx",
];

pub(crate) fn is_sized(root: &Path, path: &str) -> bool {
    let ending = path.rsplit_once('.').map_or("", |(_, ending)| ending);
    ENDINGS.contains(&ending) && !has_modules_folder(path) && !foreign::is_foreign(root, path)
}

/// How often the text is longer than the limit. A long file of the base is old, but it cannot grow without end.
fn times(text: &[u8]) -> usize {
    let ends = text.iter().filter(|byte| **byte == b'\n').count();
    let lines = ends + usize::from(text.last().is_some_and(|last| *last != b'\n'));
    lines.saturating_sub(1) / MOST
}

/// Files that a tool writes with no header: the loader of Yarn and the types of a Supabase database.
fn is_known_output(path: &str, text: &[u8]) -> bool {
    let starts = |start: &str| {
        let mut words = text
            .split(u8::is_ascii_whitespace)
            .filter(|it| !it.is_empty());
        start
            .split(' ')
            .all(|word| words.next() == Some(word.as_bytes()))
    };
    let name = path.rsplit('/').next().unwrap_or(path);
    let holds = |part: &[u8]| text.windows(part.len()).any(|one| one == part);
    matches!(name, ".pnp.cjs" | ".pnp.loader.mjs")
        || path.ends_with(".ts")
            && starts("export type Json =")
            && holds(b"export type Database = {")
}

/// Each such file, with the first line over the limit that the base was under.
pub(crate) fn findings(
    root: &Path,
    base: &str,
    changes: &[Change],
    reformatted: &Reformatted<'_>,
) -> Result<Vec<(String, u32)>, CheckError> {
    let long: Vec<(String, usize)> = changes
        .iter()
        .filter(|change| !change.deleted && is_sized(root, &change.path))
        .filter_map(|change| {
            let text = git::read_project_file(root, &change.path)?;
            let times = times(&text);
            (times > 0 && !is_known_output(&change.path, &text))
                .then(|| (change.path.clone(), times))
        })
        .collect();
    if long.is_empty() {
        return Ok(Vec::new());
    }
    let paths: Vec<String> = long.iter().map(|(path, _)| path.clone()).collect();
    let by_hand: BTreeSet<String> = Split::of(root, base, &paths)?.judged.into_iter().collect();
    let names: BTreeSet<&str> = by_hand.iter().map(String::as_str).collect();
    let before = git::before(root, base, &names)?;
    let grown: BTreeMap<&str, usize> = long
        .iter()
        .filter(|(path, now)| {
            let old = before.get(path).and_then(|(_, text)| text.as_ref());
            by_hand.contains(path) && *now > old.map_or(0, |text| times(text.as_bytes()))
        })
        .map(|(path, now)| (path.as_str(), *now))
        .collect();
    let tidied = reformatted.tidied(&grown.keys().copied().collect())?;
    let is_longer = |(path, now): &(&str, usize)| {
        // The format of the program can break a line in two, and that is no work of the change.
        let tidy = tidied.get(*path).map_or(0, |text| times(text.as_bytes()));
        *now > tidy
    };
    let place = |(path, now): (&str, usize)| {
        let line = u32::try_from(now * MOST + 1).unwrap_or(u32::MAX);
        (path.to_owned(), line)
    };
    Ok(grown.into_iter().filter(is_longer).map(place).collect())
}
