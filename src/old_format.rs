//! A changed file that had no good format on the base commit: only the lines of the change count.
use crate::git::{self, Change};
use crate::jobs;
use crate::old_lines::Before;
use crate::reformatted::Texts;
use crate::report::Location;
use crate::work::CheckError;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What parts the old files from the report of the format tool.
const OLD: &str = "\n\nleft as they were on the base commit:\n";
const NAMED: usize = 3;

/// Of the files that the format tool names, those whose lines of another format all were so on the
/// base commit, on the same line. `tidy` gives texts as the tool writes them.
pub(crate) fn old_files(
    root: &Path,
    base: &str,
    changes: &[Change],
    found: &[Location],
    tidy: impl Fn(&Texts) -> Result<Texts, CheckError>,
) -> Result<BTreeSet<String>, CheckError> {
    let Some(before) = Before::of(root, base, changes, found, &BTreeMap::new())? else {
        return Ok(BTreeSet::new());
    };
    let of = |is_now: bool| -> Texts {
        let one = |(file, was, now): (&String, &str, &str)| {
            let text = if is_now { now } else { was };
            (file.clone(), text.as_bytes().to_vec())
        };
        before.texts().map(one).collect()
    };
    let was = tidy(&of(false))?;
    // A file that had the format gets each fault from the change, so the present one is not asked.
    let had_none =
        |file: &String, text: &str| was.get(file).is_some_and(|tidy| tidy != text.as_bytes());
    let mut now = of(true);
    now.retain(|file, _| {
        before
            .texts()
            .any(|(name, text, _)| name == file && had_none(file, text))
    });
    let now = tidy(&now)?;
    let count = |text: &str| u32::try_from(text.split_inclusive('\n').count()).unwrap_or(u32::MAX);
    let is_old = |file: &str, text: &str, present: &str| -> Option<bool> {
        let form = |of: &Texts| String::from_utf8(of.get(file)?.clone()).ok();
        let (was, now) = (form(&was)?, form(&now)?);
        let (mut lines, gaps) = git::other_lines(present, &now);
        let (mut had, old_gaps) = git::other_lines(text, &was);
        // A line that the format misses is a matter of the two lines on its sides. When these two
        // stood so on the base commit, the change has no part in it.
        let of_change = gaps.iter().filter(|gap| !before.has_pair(file, **gap));
        lines.extend(of_change.flat_map(|gap| [*gap, gap + 1]));
        had.extend(old_gaps.iter().flat_map(|gap| [*gap, gap + 1]));
        lines.retain(|line| (1..=count(present)).contains(line));
        let has_new_ends = present.contains("\r\n") && !text.contains("\r\n");
        // The tool can stop at a file that it cannot read, and then it gives the same text back.
        let is_read = now != present;
        Some(is_read && !has_new_ends && before.new_lines(file, &lines, &had).is_empty())
    };
    let old = before
        .texts()
        .filter(|(file, text, present)| is_old(file, text, present) == Some(true));
    Ok(old.map(|(file, ..)| file.clone()).collect())
}

/// The report of the format tool without these files, which come after it by name.
pub(crate) fn without(report: &str, old: &BTreeSet<String>, all: usize) -> String {
    let lines: Vec<&str> = report.lines().collect();
    let files = lines.split_last().map_or(&[][..], |(_, files)| files);
    let left: Vec<&str> = files
        .iter()
        .copied()
        .filter(|file| !old.contains(*file))
        .collect();
    let mut text: String = left.iter().map(|file| format!("{file}\n")).collect();
    text.push_str(&crate::report::format_summary(left.len(), all));
    text.push_str(OLD);
    text.extend(old.iter().map(|file| format!("{file}\n")));
    text
}

/// What the tool said, without the old files.
pub(crate) fn of_tool(report: &str) -> &str {
    report.split_once(OLD).map_or(report, |(said, _)| said)
}

pub(crate) fn note(report: &Path) -> Option<String> {
    let text = std::fs::read_to_string(report).ok()?;
    let files: Vec<&str> = text.split_once(OLD)?.1.lines().collect();
    let more = files.len().saturating_sub(NAMED);
    let named: Vec<&str> = files.iter().copied().take(NAMED).collect();
    let count = u64::try_from(files.len()).unwrap_or(u64::MAX);
    Some(crate::plain::one_line(&format!(
        "{}: {} without the standard format on the base commit, and the lines of this change have it: {}{}",
        jobs::FORMAT,
        crate::whole::some(count, "file"),
        named.join(", "),
        if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        }
    )))
}
