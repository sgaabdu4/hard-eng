use crate::dart_jobs::DATA;
use crate::git::{self, Added};
use crate::report::{self, LcovError, Location, Outcome};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::{Parser, Tree};

mod arms;
mod reach;

use reach::{Listed, Reach, UNCOVERED};

const NOT_LOADED: &str = "the coverage report does not list this file: a test must import it by its package: name. If one does, run the tests again, because Dart can keep an old compile for one run after an import changed";
const UNREAD: &str = "the program cannot read the syntax of this file, and the coverage report does not list this line";
const OUTSIDE: &str = "coverage lists only files under lib/, so no test can show this file";
const UNKNOWN: &str = "git cannot show the changed lines of this file";
const UNREADABLE: &str = "the program cannot read this file as text";
const HIDDEN: &str = "a coverage:ignore comment hides lines from the coverage report";
/// The tool of Dart runs `hook/` before each test, and its coverage lists no line of it.
const TEST_FOLDERS: [&str; 4] = ["test/", "integration_test/", "test_driver/", "hook/"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    pub uncovered: BTreeMap<String, Vec<u32>>,
    pub absent: BTreeSet<String>,
    pub outcome: Outcome,
}

fn in_package<'a>(packages: &BTreeSet<String>, path: &'a str) -> Option<&'a str> {
    packages
        .iter()
        .filter_map(|folder| {
            if folder.is_empty() {
                Some(path)
            } else {
                path.strip_prefix(folder.as_str())?.strip_prefix('/')
            }
        })
        .min_by_key(|rest| rest.len())
}

/// A package in a folder of test data only helps tests, and no report lists it.
fn is_helper(path: &str, rest: &str) -> bool {
    let dir = path.strip_suffix(rest).unwrap_or_default();
    dir.split('/').any(|part| DATA.contains(&part))
}

pub fn counted(packages: &BTreeSet<String>, path: &str) -> bool {
    path.ends_with(".dart")
        && in_package(packages, path).is_some_and(|rest| {
            !is_helper(path, rest) && !TEST_FOLDERS.iter().any(|folder| rest.starts_with(folder))
        })
}

pub fn judge(
    root: &Path,
    packages: &BTreeSet<String>,
    added: &Added,
    reports: &[(&str, &[u8])],
) -> Coverage {
    judge_beside(root, packages, added, &BTreeMap::new(), reports)
}

/// The lines of `quiet` owe nothing while no test loads their file.
pub(crate) fn judge_beside(
    root: &Path,
    packages: &BTreeSet<String>,
    added: &Added,
    quiet: &BTreeMap<String, BTreeSet<u32>>,
    reports: &[(&str, &[u8])],
) -> Coverage {
    let mut changed: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for line in &added.lines {
        if counted(packages, &line.path) {
            changed.entry(&line.path).or_default().push(line.line);
        }
    }
    let unknown: BTreeSet<&str> = added
        .unknown
        .iter()
        .map(String::as_str)
        .filter(|path| counted(packages, path))
        .collect();
    let mut coverage = Coverage {
        uncovered: BTreeMap::new(),
        absent: BTreeSet::new(),
        outcome: Outcome::Pass,
    };
    if changed.is_empty() && unknown.is_empty() {
        return coverage;
    }
    let expected = changed.keys().map(|path| (*path).to_owned()).collect();
    let listed = match listed(root, reports, &expected) {
        Ok(listed) => listed,
        Err(why) => {
            coverage.outcome = Outcome::Invalid(why);
            return coverage;
        }
    };
    let nothing = Listed::default();
    let mut findings = Vec::new();
    let mut find = |file: &str, line: u32, rule: &str| {
        findings.push(Location {
            file: file.to_owned(),
            line: Some(line),
            rule: Some(rule.to_owned()),
            message: None,
        });
    };
    for path in unknown {
        find(path, 1, UNKNOWN);
    }
    for (path, mut lines) in changed {
        let source = git::read_project_file(root, path)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .and_then(|text| parse(&text).map(|tree| (text, tree)));
        let Some((text, tree)) = source else {
            find(path, 1, UNREADABLE);
            continue;
        };
        for (number, _) in (1..)
            .zip(text.lines())
            .filter(|(_, line)| line.contains("coverage:ignore"))
        {
            find(path, number, HIDDEN);
        }
        let reach = Reach::of(&tree, &text);
        let unread = tree.root_node().has_error();
        let known = listed.get(path);
        if let Some(quiet) = quiet.get(path).filter(|_| known.is_none()) {
            lines.retain(|line| !quiet.contains(line));
            if lines.is_empty() {
                continue;
            }
        }
        let rule = |line: u32| {
            let listed = known.unwrap_or(&nothing);
            match listed.lines.get(&line) {
                Some(count) => (*count == 0).then_some(UNCOVERED),
                None if unread => reach.has_words(line).then_some(UNREAD),
                None => reach.unlisted(line, listed),
            }
        };
        let in_lib = in_package(packages, path).is_some_and(|rest| rest.starts_with("lib/"));
        let missed: Vec<(u32, &str)> = lines
            .iter()
            .filter_map(|line| Some((*line, rule(*line)?)))
            .collect();
        if known.is_none() && (unread || reach.always_listed || !in_lib && !missed.is_empty()) {
            let rule = if in_lib { NOT_LOADED } else { OUTSIDE };
            find(path, lines.first().copied().unwrap_or(1), rule);
            coverage.absent.insert(path.to_owned());
            continue;
        }
        for (line, rule) in &missed {
            find(path, *line, rule);
        }
        if !missed.is_empty() {
            let lines = missed.into_iter().map(|(line, _)| line).collect();
            coverage.uncovered.insert(path.to_owned(), lines);
        }
    }
    if !findings.is_empty() {
        coverage.outcome = Outcome::Findings {
            count: findings.len(),
            locations: findings,
        };
    }
    coverage
}

/// The changed files with a line that no test of these reports reaches, and that another test can reach.
pub(crate) fn lacking(
    root: &Path,
    packages: &BTreeSet<String>,
    (added, quiet): (&Added, &BTreeMap<String, BTreeSet<u32>>),
    reports: &[(&str, &[u8])],
) -> BTreeSet<String> {
    let coverage = judge_beside(root, packages, added, quiet, reports);
    let in_lib =
        |path: &&String| in_package(packages, path).is_some_and(|rest| rest.starts_with("lib/"));
    if matches!(coverage.outcome, Outcome::Invalid(_)) {
        let changed = added.lines.iter().map(|line| &line.path);
        let changed = changed.filter(|path| counted(packages, path));
        return changed.filter(in_lib).cloned().collect();
    }
    let open = coverage.uncovered.keys().chain(&coverage.absent);
    open.filter(in_lib).cloned().collect()
}

fn listed(
    root: &Path,
    reports: &[(&str, &[u8])],
    expected: &BTreeSet<String>,
) -> Result<BTreeMap<String, Listed>, String> {
    let bad = |why: String| format!("the coverage report cannot be trusted: {why}");
    let parts = || {
        reports
            .iter()
            .copied()
            .filter(|(_, bytes)| !bytes.is_empty())
    };
    let records = match report::lcov_files(root, parts(), expected) {
        Ok(records) | Err(LcovError::Missing { records, .. }) => records,
        Err(LcovError::Invalid(why)) => return Err(bad(why)),
    };
    let mut branches = Vec::new();
    for (_, bytes) in parts() {
        let text = std::str::from_utf8(bytes).map_err(|error| bad(error.to_string()))?;
        branches.extend(branch_lines(text).map_err(bad)?);
    }
    let mut listed: BTreeMap<String, Listed> = BTreeMap::new();
    for (record, branches) in records.into_iter().zip(branches) {
        let Some(path) = record.project_path.filter(|_| !record.lines.is_empty()) else {
            continue;
        };
        let slot = listed.entry(path).or_default();
        add(&mut slot.lines, record.lines);
        add(&mut slot.branches, branches);
    }
    Ok(listed)
}

fn add(known: &mut BTreeMap<u32, u64>, more: Vec<(u32, u64)>) {
    for (line, count) in more {
        let slot = known.entry(line).or_default();
        *slot = slot.saturating_add(count);
    }
}

fn branch_lines(text: &str) -> Result<Vec<Vec<(u32, u64)>>, String> {
    let mut records: Vec<Vec<(u32, u64)>> = Vec::new();
    for line in text.lines().map(str::trim_end) {
        if line.starts_with("SF:") {
            records.push(Vec::new());
        } else if let (Some(rest), Some(record)) = (line.strip_prefix("BRDA:"), records.last_mut())
        {
            let bad = || format!("bad BRDA line: {line}");
            let fields: Vec<&str> = rest.split(',').collect();
            let [number, _, _, count] = fields.as_slice() else {
                return Err(bad());
            };
            let count = count.parse().map_err(|_| bad())?;
            record.push((number.parse().map_err(|_| bad())?, count));
        }
    }
    Ok(records)
}

fn parse(text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_dart::LANGUAGE.into())
        .ok()?;
    parser.parse(text, None)
}
