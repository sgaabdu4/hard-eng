//! Flutter can run all test files in one process, which is much faster than one process for each file.
//! A pass of a file counts from there. Each other end is only a reason to run the file again by itself.

use super::{Lines, Package, Run, Verdict};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub(super) const FLAG: &str = "--experimental-faster-testing";
const NAME: &str = "'experimental-faster-testing'";
/// What the compiler writes about code that it cannot read. The run goes on, and a file that uses the code can pass.
const COMPILE_ERROR: &str = ": Error: ";

/// Whether this Flutter knows the way.
pub(crate) fn is_known(flutter: &Path) -> bool {
    let root = flutter.parent().and_then(Path::parent);
    let command = root.map(|root| root.join("packages/flutter_tools/lib/src/commands/test.dart"));
    command
        .and_then(|command| fs::read_to_string(command).ok())
        .is_some_and(|text| text.contains(NAME))
}

/// The files that can share a process. Flutter knows each one there by its path with `_` for each other sign,
/// so of two paths with the same signs it would run one two times and the other one never.
pub(crate) fn joinable(files: &BTreeSet<String>) -> BTreeSet<String> {
    let name = |file: &str| file.replace(|sign: char| !sign.is_ascii_alphanumeric(), "_");
    let mut known: BTreeMap<String, usize> = BTreeMap::new();
    for file in files {
        *known.entry(name(file)).or_default() += 1;
    }
    let is_plain = |file: &str| {
        let is_plain = |sign: char| sign.is_ascii_alphanumeric() || "/_-.".contains(sign);
        file.chars().all(is_plain)
    };
    let alone = |file: &&String| is_plain(file) && known.get(&name(file)) == Some(&1);
    files.iter().filter(alone).cloned().collect()
}

/// The needed files with no clean pass in the report, or why no part of the report counts.
pub(crate) fn unsure(
    root: &Path,
    folder: &str,
    report: &[u8],
    needed: &BTreeSet<String>,
) -> Result<BTreeSet<String>, String> {
    let text = std::str::from_utf8(report).map_err(|_| "the report is not UTF-8 text")?;
    let is_error = |line: &&str| !line.starts_with('{') && line.contains(COMPILE_ERROR);
    if let Some(line) = text.lines().find(is_error) {
        return Err(line.to_owned());
    }
    let run = Run::parse(report, Lines::EventsAndText)?;
    if run.announced != Some(run.suites.len()) || !matches!(run.done, Some(Some(_))) {
        return Err("the report does not hold all test files".into());
    }
    let package = Package {
        dir: root.join(folder),
        folder,
    };
    let mut names = BTreeMap::new();
    for (id, path) in &run.suites {
        names.insert(*id, package.suite(path)?);
    }
    let mut passed = BTreeSet::new();
    let mut others = BTreeSet::new();
    let mut ran: BTreeMap<u64, usize> = BTreeMap::new();
    for entry in run.tests.values() {
        let (Some(end), Some(name)) = (&entry.end, names.get(&entry.test.suite_id)) else {
            continue;
        };
        let is_pass = entry.late.unwrap_or(end.result) == Verdict::Success
            && !end.skipped
            && (entry.error.is_none() || end.retried);
        if !is_pass {
            others.insert(name);
        } else if !end.hidden {
            passed.insert(name);
        }
        if !end.hidden {
            for group in &entry.test.group_ids {
                *ran.entry(*group).or_default() += 1;
            }
        }
    }
    for group in run.groups.values() {
        if ran.get(&group.id).copied().unwrap_or_default() != group.test_count {
            others.extend(names.get(&group.suite_id));
        }
    }
    let is_unsure = |file: &&String| !passed.contains(file) || others.contains(file);
    Ok(needed.iter().filter(is_unsure).cloned().collect())
}

#[cfg(test)]
mod tests {
    use super::joinable;
    use std::collections::BTreeSet;

    #[test]
    fn paths_that_flutter_cannot_tell_apart_never_share_a_process() {
        let all = |files: &[&str]| -> BTreeSet<String> {
            files.iter().map(|file| (*file).to_owned()).collect()
        };
        let files = all(&[
            "test/a/b_test.dart",
            "test/a_b_test.dart",
            "test/c-d_test.dart",
            "test/c_d_test.dart",
            "test/it's_test.dart",
            "test/$x_test.dart",
            "test/e_test.dart",
        ]);
        assert_eq!(joinable(&files), all(&["test/e_test.dart"]));
    }
}
