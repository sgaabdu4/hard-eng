//! Reads the reports of Xcode, of Swift packages and of the search for copies.

use super::code::runs;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The lowest share of the lines that tests must run, in percent.
const LOWEST: u64 = 70;

/// The lines of one file with code, and those that a test ran.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Lines {
    pub(super) all: u64,
    pub(super) run: u64,
}

impl Lines {
    fn is_low(self) -> bool {
        self.run * 100 < self.all * LOWEST
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tests {
    result: String,
    failed_tests: u64,
    passed_tests: u64,
}

/// Why the tests of an Xcode project are no pass.
pub(super) fn tests_fault(text: &str) -> Option<String> {
    match serde_json::from_str::<Tests>(text) {
        Err(why) => Some(format!("the test report of Xcode cannot be read: {why}")),
        Ok(told) if told.passed_tests == 0 && told.failed_tests == 0 => Some("no test ran".into()),
        Ok(told) if told.result != "Passed" || told.failed_tests > 0 => {
            Some(format!("{} tests failed", told.failed_tests))
        }
        Ok(_) => None,
    }
}

#[derive(Deserialize)]
struct Report {
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    files: Vec<File>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    path: String,
    executable_lines: u64,
    covered_lines: u64,
}

/// The lines of each of these files. A file can stand in more than one target, and the best one counts.
pub(super) fn xcode_lines(
    text: &str,
    root: &Path,
    own: &BTreeSet<String>,
) -> Result<BTreeMap<String, Lines>, String> {
    let report: Report = serde_json::from_str(text)
        .map_err(|why| format!("the coverage report of Xcode cannot be read: {why}"))?;
    let files = report.targets.into_iter().flat_map(|target| target.files);
    let told = files.map(|file| {
        let (all, run) = (file.executable_lines, file.covered_lines);
        (file.path, Lines { all, run })
    });
    Ok(of_project(told, root, own))
}

#[derive(Deserialize)]
struct Export {
    data: Vec<Data>,
}

#[derive(Deserialize)]
struct Data {
    files: Vec<Measured>,
}

#[derive(Deserialize)]
struct Measured {
    filename: String,
    summary: Totals,
}

#[derive(Deserialize)]
struct Totals {
    lines: Counted,
}

#[derive(Deserialize)]
struct Counted {
    count: u64,
    covered: u64,
}

/// The same from the report of `swift test`.
pub(super) fn package_lines(
    text: &str,
    root: &Path,
    own: &BTreeSet<String>,
) -> Result<BTreeMap<String, Lines>, String> {
    let export: Export = serde_json::from_str(text)
        .map_err(|why| format!("the coverage report of `swift test` cannot be read: {why}"))?;
    let files = export.data.into_iter().flat_map(|data| data.files);
    let told = files.map(|file| {
        let lines = file.summary.lines;
        let (all, run) = (lines.count, lines.covered);
        (file.filename, Lines { all, run })
    });
    Ok(of_project(told, root, own))
}

fn of_project(
    told: impl Iterator<Item = (String, Lines)>,
    root: &Path,
    own: &BTreeSet<String>,
) -> BTreeMap<String, Lines> {
    let mut found: BTreeMap<String, Lines> = BTreeMap::new();
    for (path, lines) in told {
        let path = Path::new(&path);
        let real = path.canonicalize();
        let path = real.as_deref().unwrap_or(path);
        let Some(name) = path.strip_prefix(root).ok().and_then(Path::to_str) else {
            continue;
        };
        if own.contains(name) {
            let best = found.entry(name.to_owned()).or_default();
            if (lines.all, lines.run) > (best.all, best.run) {
                *best = lines;
            }
        }
    }
    found
}

/// What the coverage says about one folder.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Judged {
    pub(super) findings: Vec<String>,
    pub(super) told: Vec<String>,
}

pub(super) struct Coverage<'a> {
    pub(super) root: &'a Path,
    pub(super) folder: &'a str,
    pub(super) own: &'a BTreeSet<String>,
    pub(super) changed: &'a BTreeSet<String>,
    /// Whether each file belongs to the program under test, as in an app.
    pub(super) is_whole: bool,
}

/// Tests must run most lines of the folder. What the change did not touch is told and stops nothing.
pub(super) fn coverage(asked: &Coverage<'_>, lines: &BTreeMap<String, Lines>) -> Judged {
    let mut judged = Judged::default();
    let (all, run) = lines
        .values()
        .fold((0, 0), |(all, run), one| (all + one.all, run + one.run));
    let folder = asked.folder;
    let sum = Lines { all, run };
    judged
        .told
        .push(format!("{folder}: the tests run {run} of {all} lines"));
    if all == 0 && asked.own.iter().any(|path| is_run(asked.root, path)) {
        judged.findings.push(format!(
            "{folder}: the coverage report names no line of this code, so no test is known to run it. Next step: let the tests load the code"
        ));
    }
    if sum.is_low() {
        let low = |path: &&String| lines.get(*path).is_some_and(|one| one.is_low());
        let files: Vec<&String> = asked.changed.iter().filter(low).collect();
        for path in &files {
            let one = lines.get(*path).copied().unwrap_or_default();
            judged.findings.push(format!(
                "{path}: the tests run {} of its {} lines, and in {folder} fewer than {LOWEST}% of all lines run. Next step: add tests for this file",
                one.run, one.all
            ));
        }
        if files.is_empty() {
            judged.told.push(format!(
                "{folder}: fewer than {LOWEST}% of the lines run, in files that this change does not touch"
            ));
        }
    }
    let missing = asked.own.iter().filter(|path| !lines.contains_key(*path));
    let missing: Vec<&String> = missing.filter(|path| is_run(asked.root, path)).collect();
    for path in missing {
        let line = format!("{path}: no test loads this file");
        if asked.is_whole && asked.changed.contains(path) {
            judged.findings.push(format!(
                "{line}. Next step: add it to the target of the app that the tests load, and test it"
            ));
        } else {
            judged.told.push(line);
        }
    }
    judged
}

fn is_run(root: &Path, path: &str) -> bool {
    std::fs::read_to_string(root.join(path)).is_ok_and(|text| runs(&text))
}

#[derive(Deserialize)]
struct Simulators {
    devices: BTreeMap<String, Vec<Simulator>>,
}

#[derive(Deserialize)]
struct Simulator {
    name: String,
    udid: String,
    state: String,
}

/// An iPhone that runs already, else the last one of the newest iOS.
pub(super) fn simulator(text: &str) -> Result<String, String> {
    let told: Simulators = serde_json::from_str(text)
        .map_err(|why| format!("the list of simulators cannot be read: {why}"))?;
    let version = |runtime: &str| -> Vec<u32> {
        let parts = runtime.split(|c: char| !c.is_ascii_digit());
        parts.filter_map(|part| part.parse().ok()).collect()
    };
    let mut phones: Vec<(bool, Vec<u32>, Simulator)> = Vec::new();
    for (runtime, devices) in told.devices {
        for device in devices {
            if runtime.contains("iOS") && device.name.starts_with("iPhone") {
                phones.push((device.state == "Booted", version(&runtime), device));
            }
        }
    }
    let newest = phones
        .into_iter()
        .max_by(|one, other| (one.0, &one.1).cmp(&(other.0, &other.1)));
    newest.map(|(_, _, device)| device.udid).ok_or_else(|| {
        "this Mac has no simulator of an iPhone. Next step: run `xcodebuild -downloadPlatform iOS` there".to_owned()
    })
}

/// How many tests ran, by the JUnit reports of `swift test`.
pub(super) fn count_cases(texts: &[String]) -> usize {
    texts
        .iter()
        .flat_map(|text| text.split("<testcase").skip(1))
        .filter(|case| !case.contains("<skipped"))
        .count()
}

#[derive(Deserialize)]
struct Copies {
    duplicates: Vec<Copy>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Copy {
    lines: u64,
    first_file: Part,
    second_file: Part,
}

#[derive(Deserialize)]
struct Part {
    name: String,
    start: u64,
}

/// Each copy with an end in a changed file.
pub(super) fn copies(
    text: &str,
    root: &Path,
    changed: &BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let report: Copies = serde_json::from_str(text)
        .map_err(|why| format!("the report of copied code cannot be read: {why}"))?;
    let name = |part: &Part| {
        let path = Path::new(&part.name);
        let below = path.strip_prefix(root).unwrap_or(path);
        below.to_str().unwrap_or(&part.name).to_owned()
    };
    let is_changed = |part: &Part| changed.contains(&name(part));
    let new = report
        .duplicates
        .iter()
        .filter(|one| is_changed(&one.first_file) || is_changed(&one.second_file));
    let line = |one: &Copy| {
        format!(
            "{}:{} holds the same {} lines as {}:{}. Next step: keep them in one place",
            name(&one.first_file),
            one.first_file.start,
            one.lines,
            name(&one.second_file),
            one.second_file.start
        )
    };
    Ok(new.map(line).collect())
}

#[cfg(test)]
mod tests {
    use super::{Coverage, Lines, copies, coverage, package_lines, simulator};
    use std::collections::{BTreeMap, BTreeSet};
    use std::error::Error;
    use std::path::Path;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_copy_stops_only_a_change_of_one_of_its_two_files() -> Result<(), Box<dyn Error>> {
        let text = r#"{"duplicates":[{"lines":20,"firstFile":{"name":"/p/ios/a.swift","start":1},"secondFile":{"name":"/p/ios/b.swift","start":7}}]}"#;
        let found = |changed| copies(text, Path::new("/p"), &set(changed));
        let told = found(&["ios/b.swift"])?;
        assert_eq!(told.len(), 1);
        assert!(
            told.iter()
                .all(|line| line.contains("20 lines as ios/b.swift:7"))
        );
        assert!(found(&["ios/c.swift"])?.is_empty());
        assert!(copies("{}", Path::new("/p"), &set(&[])).is_err());
        Ok(())
    }

    #[test]
    fn low_coverage_and_a_file_that_no_test_loads_stop_their_own_change()
    -> Result<(), Box<dyn Error>> {
        let folder = crate::work::TempFolder::create("apple-report")?;
        let root = folder.path();
        std::fs::write(root.join("low.swift"), "class A { func b() {} }")?;
        std::fs::write(root.join("lost.swift"), "class C { func d() {} }")?;
        std::fs::write(root.join("types.swift"), "protocol E { func f() }")?;
        let own = set(&["low.swift", "good.swift", "lost.swift", "types.swift"]);
        let lines = |low: u64| {
            BTreeMap::from([
                ("low.swift".to_owned(), Lines { all: 10, run: low }),
                ("good.swift".to_owned(), Lines { all: 10, run: 10 }),
            ])
        };
        let findings = |low, changed: &[&str], is_whole| {
            let asked = Coverage {
                root,
                folder: "ios",
                own: &own,
                changed: &set(changed),
                is_whole,
            };
            coverage(&asked, &lines(low)).findings.len()
        };
        assert_eq!(findings(4, &["low.swift"], true), 0, "14 of 20 is 70%");
        assert_eq!(findings(3, &["low.swift"], true), 1);
        assert_eq!(findings(3, &["good.swift"], true), 0);
        assert_eq!(findings(9, &["lost.swift"], true), 1);
        assert_eq!(findings(9, &["lost.swift"], false), 0);
        assert_eq!(findings(9, &["types.swift"], true), 0);
        Ok(())
    }

    #[test]
    fn the_coverage_of_a_package_counts_its_own_files() -> Result<(), String> {
        let text = r#"{"data":[{"files":[{"filename":"/p/Sources/a.swift","summary":{"lines":{"count":4,"covered":3}}},{"filename":"/p/.build/x.swift","summary":{"lines":{"count":9,"covered":0}}}]}]}"#;
        let found = package_lines(text, Path::new("/p"), &set(&["Sources/a.swift"]))?;
        let wanted = BTreeMap::from([("Sources/a.swift".to_owned(), Lines { all: 4, run: 3 })]);
        assert_eq!(found, wanted);
        Ok(())
    }

    #[test]
    fn a_phone_that_runs_comes_before_the_newest_one() -> Result<(), String> {
        let list = |state: &str| {
            format!(
                r#"{{"devices":{{"x.iOS-9-3":[{{"name":"iPhone 5","udid":"A","state":"{state}"}}],"x.iOS-26-2":[{{"name":"iPhone 17","udid":"B","state":"Shutdown"}}]}}}}"#
            )
        };
        assert_eq!(simulator(&list("Shutdown"))?, "B");
        assert_eq!(simulator(&list("Booted"))?, "A");
        assert!(simulator(r#"{"devices":{}}"#).is_err());
        Ok(())
    }
}
