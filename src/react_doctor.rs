//! The findings of the pinned React Doctor. It judges a package only when its `package.json` names `react`.

use crate::fallow::{Mark, Marked, add};
use crate::git::{self, Change};
use crate::graph;
use crate::work::{CheckError, TempFolder, has_dot_folder, has_modules_folder, io};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

pub const VERSION: &str = "0.9.23";
pub(crate) const TOOL: &str = "react-doctor";
/// The part of React Doctor that asks for the scores of the packages.
const SCORES: &str = "socket";
const LAUNCHER: &str = include_str!("react_doctor.mjs");
const MANIFEST: &str = "package.json";
const TABLES: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "peerDependencies",
    "optionalDependencies",
];
/// The settings files, in the order in which React Doctor takes the first one.
const SETTINGS: [&str; 3] = [
    "doctor.config.json",
    "doctor.config.jsonc",
    "react-doctor.config.json",
];
/// A settings file that is a program would run code of the project in `check`.
const PROGRAMS: [&str; 6] = [
    "doctor.config.ts",
    "doctor.config.mts",
    "doctor.config.cts",
    "doctor.config.js",
    "doctor.config.mjs",
    "doctor.config.cjs",
];
/// What the lint of React Doctor reads. The other scan reads each file of the package.
const LINTED: [&str; 9] = [
    ".cjs", ".cts", ".html", ".js", ".jsx", ".mjs", ".mts", ".ts", ".tsx",
];
/// Files that change no finding.
const UNREAD: [&str; 4] = [".md", ".mdx", ".dart", ".py"];
const TEST_FOLDERS: [&str; 5] = ["__fixtures__", "__tests__", "fixtures", "test", "tests"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    schema_version: u32,
    version: String,
    ok: bool,
    error: Option<serde_json::Value>,
    projects: Vec<Project>,
    diagnostics: Vec<Finding>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    complete: bool,
    analyzed_files: BTreeSet<String>,
    skipped_checks: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Finding {
    file_path: String,
    plugin: String,
    rule: String,
    message: String,
    line: u32,
}

/// The two scans. The lint takes the changed files alone, and the security rules read the whole package.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scan {
    Lint,
    Security,
}

fn names_react(root: &Path, package: &str) -> bool {
    let manifest = git::read_project_file(root, &graph::join(package, MANIFEST));
    let manifest: Option<serde_json::Value> =
        manifest.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    manifest.is_some_and(|manifest| {
        TABLES
            .iter()
            .any(|table| manifest[*table].get("react").is_some())
    })
}

/// The folders of the packages that name `react`. A package that only tests read is none.
pub(crate) fn packages<'a>(
    root: &Path,
    files: impl Iterator<Item = &'a String>,
) -> BTreeSet<String> {
    files
        .filter(|file| file.rsplit('/').next() == Some(MANIFEST))
        .filter(|file| !has_modules_folder(file) && !has_dot_folder("", file))
        .map(|file| file.rsplit_once('/').map_or("", |(folder, _)| folder))
        .filter(|dir| !dir.split('/').any(|part| TEST_FOLDERS.contains(&part)))
        .filter(|dir| names_react(root, dir))
        .map(str::to_owned)
        .collect()
}

/// The package that a changed file belongs to, when a scan can find something new because of it.
fn judged_by<'a>(packages: &'a BTreeSet<String>, change: &Change) -> Option<&'a String> {
    let is_read = !has_modules_folder(&change.path)
        && !UNREAD.iter().any(|ending| change.path.ends_with(ending));
    is_read
        .then(|| graph::owner(packages.iter(), &change.path))
        .flatten()
}

pub(crate) fn reads(changes: &[Change], packages: &BTreeSet<String>) -> bool {
    changes
        .iter()
        .any(|change| judged_by(packages, change).is_some())
}

fn above(package: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(package), |folder| {
        (!folder.is_empty()).then(|| folder.rsplit_once('/').map_or("", |(above, _)| above))
    })
}

/// The settings files that the change also changes.
pub(crate) fn changed_settings(changes: &[Change]) -> Vec<String> {
    let is_settings = |file: &str| {
        let name = file.rsplit('/').next();
        name.is_some_and(|name| SETTINGS.contains(&name)) && !has_modules_folder(file)
    };
    changes
        .iter()
        .filter(|change| is_settings(&change.path))
        .map(|change| change.path.clone())
        .collect()
}

/// The settings that the packages take, each with its text.
pub(crate) fn settings(root: &Path, packages: &BTreeSet<String>) -> BTreeMap<String, Vec<u8>> {
    let folders: BTreeSet<&str> = packages.iter().flat_map(|dir| above(dir)).collect();
    folders
        .iter()
        .flat_map(|dir| SETTINGS.map(|name| graph::join(dir, name)))
        .filter_map(|file| Some((file.clone(), git::read_project_file(root, &file)?)))
        .collect()
}

/// The base is judged by the present settings too, so a stricter setting stops no old finding.
pub(crate) fn copy_settings(
    from: &Path,
    to: &Path,
    packages: &BTreeSet<String>,
) -> Result<(), CheckError> {
    let folders: BTreeSet<&str> = packages.iter().flat_map(|dir| above(dir)).collect();
    for dir in &folders {
        for name in SETTINGS.iter().chain(&PROGRAMS) {
            let file = to.join(dir).join(name);
            if fs::symlink_metadata(&file).is_ok() {
                fs::remove_file(&file).map_err(io)?;
            }
        }
    }
    for (file, text) in settings(from, packages) {
        let target = to.join(file);
        if target.parent().is_some_and(Path::is_dir) {
            fs::write(target, text).map_err(io)?;
        }
    }
    Ok(())
}

/// The findings that the changed files can have, each package in its own runs.
pub(crate) fn marked(
    (bun, program): (&Path, &Path),
    root: &Path,
    changes: &[Change],
    files: &BTreeSet<String>,
    generated: &BTreeSet<String>,
    mut output: impl FnMut(Command) -> std::io::Result<Output>,
) -> Result<Result<Marked, String>, CheckError> {
    let packages = packages(root, files.iter());
    let mut touched: BTreeMap<&String, Vec<&str>> = BTreeMap::new();
    for change in changes {
        if let Some(package) = judged_by(&packages, change) {
            touched.entry(package).or_default().push(&change.path);
        }
    }
    let program = fs::canonicalize(program).map_err(io)?;
    let mut marked = Marked::new();
    for (package, changed) in touched {
        let programs = above(package).flat_map(|dir| PROGRAMS.map(|name| graph::join(dir, name)));
        if let Some(file) = { programs }.find(|file| root.join(file).exists()) {
            return Ok(Err(format!(
                "{file} is a program, and check runs no code of the project. Next step: write these settings as doctor.config.json"
            )));
        }
        let inside = |file: &str| {
            let rest = file.strip_prefix(package.as_str()).unwrap_or(file);
            rest.trim_start_matches('/').to_owned()
        };
        let linted: BTreeSet<String> = changed
            .iter()
            .filter(|file| LINTED.iter().any(|ending| file.ends_with(ending)))
            .filter(|file| files.contains(**file) && git::is_project_file(root, file))
            .map(|file| inside(file))
            .collect();
        let has_new_packages = changed
            .iter()
            .any(|file| file.rsplit('/').next() == Some(MANIFEST));
        for scan in [Scan::Lint, Scan::Security] {
            if scan == Scan::Lint && linted.is_empty() {
                continue;
            }
            let own = TempFolder::create("hard-eng-react-doctor")?;
            let launcher = own.path().join("start.mjs");
            fs::write(&launcher, LAUNCHER).map_err(io)?;
            let report = own.path().join("report.json");
            let mut args: Vec<OsString> = vec!["--config=/dev/null".into()];
            args.extend([launcher.into(), program.clone().into()]);
            match scan {
                // The dot keeps a name that starts with a dash a path.
                Scan::Lint => args.extend(linted.iter().map(|file| format!("./{file}").into())),
                Scan::Security => args.extend(["--no-lint", "--scope", "full"].map(Into::into)),
            }
            // The score of a package comes from the network, so only a change of the packages asks for it.
            if scan == Scan::Lint || !has_new_packages {
                args.push("--no-supply-chain".into());
            }
            args.extend(
                [
                    "--blocking",
                    "warning",
                    "--no-respect-inline-disables",
                    "--no-telemetry",
                    "--no-cache",
                    "--yes",
                    "--json",
                    "--json-out",
                ]
                .map(Into::into),
            );
            args.push(report.clone().into());
            let mut command = crate::packages::tool(bun, &root.join(package), &args);
            // One worker lints as fast here, with the threads of the machine, and takes half the memory.
            command
                .env("HOME", own.path())
                .env("TMPDIR", own.path())
                .env("REACT_DOCTOR_PARALLEL", "1");
            let done = output(command).map_err(io)?;
            let found = match read(&report, &done, (scan, &linted)) {
                Ok(found) => found,
                Err(why) => return Ok(Err(why)),
            };
            for one in found {
                let file = graph::join(package, &one.file_path);
                if !files.contains(&file) || generated.contains(&file) {
                    continue;
                }
                // The score of a package has no line.
                let line = Some(one.line.max(1));
                let place = (file, line, format!("{}/{}", one.plugin, one.rule));
                let mark = Mark::Said(stays(&one));
                add(&mut marked, place, mark, one.message);
            }
        }
    }
    Ok(Ok(marked))
}

/// The part of the words that the same fault has on another day. The score of a package can move, so only its name counts.
fn stays(finding: &Finding) -> String {
    if finding.plugin == SCORES {
        let name = finding.message.split('`').nth(1);
        return name.unwrap_or(&finding.message).to_owned();
    }
    without_numbers(&finding.message)
}

/// An old finding stays old when a number in its words changes, such as a count of lines.
fn without_numbers(words: &str) -> String {
    let mut plain = String::new();
    for one in words.chars() {
        if !one.is_ascii_digit() {
            plain.push(one);
        } else if !plain.ends_with('0') {
            plain.push('0');
        }
    }
    plain
}

fn read(
    report: &Path,
    done: &Output,
    (scan, linted): (Scan, &BTreeSet<String>),
) -> Result<Vec<Finding>, String> {
    let Ok(text) = fs::read(report) else {
        let said = str::from_utf8(&done.stderr).unwrap_or_default();
        let why = said.lines().find(|line| !line.trim().is_empty());
        return Err(format!(
            "{TOOL} judged nothing: {}",
            why.unwrap_or("it names no reason")
        ));
    };
    let report: Report = serde_json::from_slice(&text)
        .map_err(|error| format!("the report of {TOOL} has not the expected form: {error}"))?;
    if report.schema_version != 3 || report.version != VERSION {
        return Err(format!("the report is not of {TOOL} {VERSION}"));
    }
    if !report.ok || report.error.is_some() {
        let why = report.error.unwrap_or_default();
        return Err(format!("{TOOL} did not end its work: {why}"));
    }
    let skipped = report.projects.iter().flat_map(|one| &one.skipped_checks);
    if let Some(name) = { skipped }.next() {
        return Err(format!("{TOOL} left out its check {name}"));
    }
    if report.projects.is_empty() {
        return Err(format!("{TOOL} judged no package"));
    }
    if scan == Scan::Lint {
        let is_judged = |file: &&String| {
            let mut projects = report.projects.iter();
            projects.any(|one| one.complete && one.analyzed_files.contains(*file))
        };
        if let Some(file) = linted.iter().find(|file| !is_judged(file)) {
            return Err(format!("{TOOL} did not judge {file}"));
        }
    }
    Ok(report.diagnostics)
}

#[test]
fn a_moved_score_of_the_same_package_does_not_make_a_finding_new() {
    let of = |message: &str| {
        stays(&Finding {
            file_path: MANIFEST.to_owned(),
            plugin: SCORES.to_owned(),
            rule: "low-supply-chain-score".to_owned(),
            message: message.to_owned(),
            line: 0,
        })
    };
    let old = of("`one@3.3.6` scored 25/100 on the vulnerability axis (minimum 50)");
    assert_eq!(
        old,
        of("`one@3.3.6` scored 41/100 on the quality axis (minimum 50)")
    );
    assert_ne!(
        old,
        of("`two@3.3.6` scored 25/100 on the vulnerability axis (minimum 50)")
    );
}

#[test]
fn a_number_in_the_words_does_not_make_a_finding_new() {
    let of = |lines: &str| without_numbers(&format!("Card has {lines} lines"));
    assert_eq!(of("310"), of("1299"));
    assert_ne!(without_numbers("Card a"), without_numbers("Card b"));
}
