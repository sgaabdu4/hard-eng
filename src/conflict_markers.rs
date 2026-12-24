//! An added line that a merge left unsolved, in any text file of the project.

use crate::git::{self, AddedLine};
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
        .filter(|line| MARKERS.iter().any(|mark| line.text.starts_with(mark)))
        .filter(|line| {
            let path = line.path.as_str();
            let is_data = path.split('/').rev().skip(1).any(|one| DATA.contains(&one));
            !is_data && !work::has_modules_folder(path) && !foreign::is_foreign(root, path)
        })
        .filter(|line| {
            let path = line.path.as_str();
            if !MARKDOWN.iter().any(|end| path.ends_with(end)) {
                return true;
            }
            let blocks = fenced.entry(path).or_insert_with(|| blocks(root, path));
            let at = usize::try_from(line.line).unwrap_or(usize::MAX);
            !blocks.iter().any(|block| block.contains(&at))
        })
        .collect()
}

/// The lines of each fenced code block of a Markdown file.
fn blocks(root: &Path, path: &str) -> Vec<RangeInclusive<usize>> {
    let text = git::read_project_file(root, path).and_then(|bytes| String::from_utf8(bytes).ok());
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
