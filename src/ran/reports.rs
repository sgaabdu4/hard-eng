//! The reports of a start of the tests, taken apart by test file and put together again.

use crate::covered;
use crate::report;
use crate::verify::Start;
use crate::work::{CheckError, io};
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;

const SUITE: &str = "testsuite";

#[derive(Default)]
pub(super) struct Report {
    /// The outer suites, one for each test file.
    pub(super) suites: Vec<String>,
    /// How often each line of each file ran.
    pub(super) lines: BTreeMap<String, BTreeMap<u32, u64>>,
    /// The records of files outside of the project.
    others: Vec<(String, Vec<(u32, u64)>)>,
}

/// Lines such as `4-5,9`.
pub(super) fn ranges(said: &str) -> Option<BTreeSet<u32>> {
    let mut found = BTreeSet::new();
    for range in said
        .split(',')
        .map(str::trim)
        .filter(|range| !range.is_empty())
    {
        let (first, last) = range.split_once('-').unwrap_or((range, range));
        found.extend(first.parse::<u32>().ok()?..=last.parse().ok()?);
    }
    Some(found)
}

fn text_of(path: &std::path::Path) -> Result<Option<String>, CheckError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io(error)),
    }
}

/// The outer suites of a report as they stand in it.
fn suites(text: &str) -> Result<Vec<String>, String> {
    let mut reader = Reader::from_str(text);
    let (mut found, mut depth, mut start) = (Vec::new(), 0_usize, 0);
    loop {
        let from = reader.buffer_position();
        let event = reader.read_event().map_err(|why| why.to_string())?;
        let to = reader.buffer_position();
        let is_over = match &event {
            Event::Eof => return Ok(found),
            Event::Start(one) if one.name().as_ref() == SUITE => {
                if depth == 0 {
                    start = from;
                }
                depth += 1;
                false
            }
            Event::Empty(one) if one.name().as_ref() == SUITE && depth == 0 => {
                start = from;
                true
            }
            Event::End(one) if one.name().as_ref() == SUITE => {
                depth = depth.saturating_sub(1);
                depth == 0
            }
            _ => false,
        };
        if is_over {
            let range = usize::try_from(start).ok().zip(usize::try_from(to).ok());
            let suite = range.and_then(|(start, to)| text.get(start..to));
            found.push(suite.ok_or("a suite has no place")?.to_owned());
        }
    }
}

/// The test file of a suite in which each case passed.
pub(super) fn passed(suite: &str) -> Option<String> {
    let mut reader = Reader::from_str(suite);
    let (Event::Start(first) | Event::Empty(first)) = reader.read_event().ok()? else {
        return None;
    };
    let value = |name: &str| {
        let found = first.try_get_attribute(name).ok()??;
        Some(
            found
                .normalized_value(XmlVersion::Implicit1_0)
                .ok()?
                .into_owned(),
        )
    };
    let is_clean = ["failures", "errors"]
        .iter()
        .all(|name| value(name).is_none_or(|count| count == "0"));
    let cases = report::junit_cases(suite).ok()?;
    let is_clean = is_clean
        && !cases.is_empty()
        && !cases
            .iter()
            .any(|(_, end)| matches!(end, report::CaseEnd::Failed(_)));
    value("file").filter(|_| is_clean)
}

impl Report {
    /// `left` names a file that is no code of the project.
    pub(super) fn read(start: &Start, left: &str) -> Result<Report, CheckError> {
        let mut report = Report::default();
        if let Some(text) = text_of(&start.junit)? {
            report.suites = suites(&text).map_err(CheckError)?;
        }
        let Some(text) = text_of(&start.lcov)? else {
            return Ok(report);
        };
        let parts = [("", text.as_bytes())];
        let none = BTreeSet::new();
        // The folder of the start is no part of the names here.
        let files = report::lcov_files(std::path::Path::new(""), parts, &none)
            .map_err(|_| CheckError("the coverage report cannot be read".to_owned()))?;
        for one in files {
            if one.file.ends_with(left) {
                continue;
            }
            match covered::project_path(&start.folder, &one.file) {
                Some(file) => {
                    let all = report.lines.entry(file).or_default();
                    for (line, hits) in one.lines {
                        *all.entry(line).or_default() += hits;
                    }
                }
                None => report.others.push((one.file, one.lines)),
            }
        }
        Ok(report)
    }

    pub(super) fn write(&self, start: &Start) -> Result<(), CheckError> {
        let suites = self.suites.concat();
        let text = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"bun test\">{suites}</testsuites>\n"
        );
        fs::write(&start.junit, text).map_err(io)?;
        let mut text = String::new();
        let mut record = |file: &str, lines: &mut dyn Iterator<Item = (u32, u64)>| {
            let (mut found, mut hit) = (0, 0);
            let _ = writeln!(text, "TN:\nSF:{file}");
            for (line, hits) in lines {
                found += 1;
                hit += usize::from(hits > 0);
                let _ = writeln!(text, "DA:{line},{hits}");
            }
            let _ = writeln!(text, "LF:{found}\nLH:{hit}\nend_of_record");
        };
        for (file, lines) in &self.lines {
            let name = from_folder(&start.folder, file);
            record(&name, &mut lines.iter().map(|(line, hits)| (*line, *hits)));
        }
        for (file, lines) in &self.others {
            record(file, &mut lines.iter().copied());
        }
        // Bun writes none when the tests loaded no file.
        if text.is_empty() {
            return match fs::remove_file(&start.lcov) {
                Err(error) if error.kind() != ErrorKind::NotFound => Err(io(error)),
                _ => Ok(()),
            };
        }
        if let Some(folder) = start.lcov.parent() {
            fs::create_dir_all(folder).map_err(io)?;
        }
        fs::write(&start.lcov, text).map_err(io)
    }
}

/// The path of a file of the project as a start in the folder names it.
fn from_folder(folder: &str, file: &str) -> String {
    let mut folder = folder.split('/').filter(|part| !part.is_empty()).peekable();
    let mut file = file.split('/').peekable();
    while folder.peek().is_some() && folder.peek() == file.peek() {
        folder.next();
        file.next();
    }
    let up = folder.map(|_| "..");
    up.chain(file).collect::<Vec<_>>().join("/")
}
