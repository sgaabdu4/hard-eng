//! An added line that a merge left unsolved, in any text file of the project.

use crate::git::{self, AddedLine, GitError};
use crate::{foreign, work};
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::Path;

const MARKERS: [&str; 2] = ["<<<<<<< ", ">>>>>>> "];
/// A test can hold a marker on purpose.
const DATA: [&str; 2] = ["fixtures", "__fixtures__"];
const MARKDOWN: [&str; 3] = [".md", ".markdown", ".mdx"];

pub(crate) fn left_over<'l>(root: &Path, added: &'l [AddedLine]) -> Vec<&'l AddedLine> {
    let mut fenced: BTreeMap<&str, Vec<RangeInclusive<usize>>> = BTreeMap::new();
    added
        .iter()
        .filter(|line| is_marker(&line.text))
        .filter(|line| {
            let path = line.path.as_str();
            let is_data = path.split('/').rev().skip(1).any(|one| DATA.contains(&one));
            !is_data && !work::has_modules_folder(path) && !foreign::is_foreign(root, path)
        })
        .filter(|line| {
            let path = line.path.as_str();
            let lower = path.to_ascii_lowercase();
            if !MARKDOWN.iter().any(|end| lower.ends_with(end)) {
                return true;
            }
            let blocks = fenced.entry(path).or_insert_with(|| blocks(root, path));
            let at = usize::try_from(line.line).unwrap_or(usize::MAX);
            !blocks.iter().any(|block| block.contains(&at))
        })
        .collect()
}

/// The added markers of files that have no added lines, because they are not UTF-8.
pub(crate) fn in_bytes(
    root: &Path,
    base: &str,
    unread: &[String],
) -> Result<Vec<AddedLine>, GitError> {
    let mut lines = Vec::new();
    for path in unread {
        let Some(now) = git::read_project_file(root, path) else {
            continue;
        };
        let before = git::file_at(root, base, path)?.unwrap_or_default();
        let before = decoded(&before);
        let mut old: Vec<&str> = before.lines().filter(|line| is_marker(line)).collect();
        for (number, text) in (1..).zip(decoded(&now).lines()) {
            if !is_marker(text) {
                continue;
            }
            if let Some(at) = old.iter().position(|one| *one == text) {
                old.swap_remove(at);
                continue;
            }
            lines.push(AddedLine {
                path: path.clone(),
                line: number,
                text: text.to_owned(),
            });
        }
    }
    Ok(left_over(root, &lines).into_iter().cloned().collect())
}

fn is_marker(line: &str) -> bool {
    MARKERS.iter().any(|mark| line.starts_with(mark))
}

/// The markers are ASCII, so bytes that are no UTF-8 are read one to one.
fn decoded(bytes: &[u8]) -> String {
    let wide = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units = rest.as_chunks().0.iter().copied().map(unit);
        char::decode_utf16(units)
            .map(|found| found.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    };
    let single = |_| bytes.iter().copied().map(char::from).collect();
    match bytes {
        [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes),
        _ => std::str::from_utf8(bytes).map_or_else(single, str::to_owned),
    }
}

/// The lines of each fenced code block of a Markdown file.
fn blocks(root: &Path, path: &str) -> Vec<RangeInclusive<usize>> {
    let text = git::read_project_file(root, path).map(|bytes| decoded(&bytes));
    let Some(text) = text else {
        return Vec::new();
    };
    let line = |at: usize| {
        let before = text.as_bytes().iter().take(at);
        before.filter(|byte| **byte == b'\n').count() + 1
    };
    Parser::new(&text)
        .into_offset_iter()
        .filter(|(event, _)| {
            matches!(
                event,
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_)))
            )
        })
        .map(|(_, range)| line(range.start)..=line(range.end.saturating_sub(1)))
        .collect()
}
