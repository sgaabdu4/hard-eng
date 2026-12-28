//! The findings of the pinned React Doctor. It judges a package only when its `package.json` names `react`.

use crate::fallow::{Mark, Marked, add};
use crate::git::{self, Change};
use crate::graph;
use crate::graph::DEPENDENCY_SECTIONS;
use crate::work::{CheckError, TempFolder, has_dot_folder, has_modules_folder, io};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Command, Output};

pub const VERSION: &str = "0.9.23";
pub(crate) const TOOL: &str = "react-doctor";
/// The part of React Doctor that asks for the scores of the packages.
const SCORES: &str = "socket";
const LAUNCHER: &str = include_str!("react_doctor.mjs");
const MANIFEST: &str = "package.json";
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
const LINTED: [&str; 7] = [".html", ".js", ".jsx", ".mjs", ".mts", ".ts", ".tsx"];
/// Files that a tool wrote. The lint of React Doctor leaves them out by these names.
const PACKED: [&str; 4] = [".global", ".iife", ".min", ".umd"];
const WRITTEN_FOLDER: &str = "__generated__";
const SCRIPTS: [&str; 6] = [".js", ".jsx", ".mjs", ".mts", ".ts", ".tsx"];
/// A file that more files import is one of the basic parts of a project, and all of them are not read for it.
const MOST_IMPORTERS: usize = 50;
/// A larger file that is no code, such as a film, gets only a link in the copy.
const COPIED_BYTES: u64 = 1 << 20;
/// The search for copied markup, and how its report starts when a file or the project is too large for it.
const COPIES: &str = "dead-code";
/// The rule of this search, and the words before the place of the markup in its component.
const COPY_RULE: &str = "duplicate-jsx-subtree";
const COPY_PLACE: &str = "Composition path: ";
const TOO_LARGE: &str = "Maintainability analysis was incomplete: ";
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
    #[serde(default)]
    skipped_check_reasons: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Finding {
    file_path: String,
    plugin: String,
    rule: String,
    message: String,
    line: u32,
    #[serde(default)]
    related_locations: Vec<Related>,
}

/// Another copy of the same markup.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Related {
    file_path: String,
    line: u32,
    message: String,
}

/// The two scans. The lint takes the changed files alone, and the security rules read the whole package.
/// Only the lint searches for copied markup: it names the copies in the files that it takes. The other
/// scan would name the first copy, also when the change only takes one away.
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
        DEPENDENCY_SECTIONS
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

/// Whether the lint of React Doctor reads the file when it is named.
fn is_linted(file: &str) -> bool {
    let Some(stem) = LINTED.iter().find_map(|ending| file.strip_suffix(ending)) else {
        return false;
    };
    let is_packed = [".js", ".mjs"].iter().any(|ending| file.ends_with(ending)) && {
        let stem = stem.to_ascii_lowercase();
        PACKED.iter().any(|ending| stem.ends_with(ending))
    };
    let mut folders = file.split('/').rev().skip(1);
    !is_packed && !folders.any(|folder| folder == WRITTEN_FOLDER)
}

fn script_name(file: &str) -> Option<&str> {
    let name = file.rsplit('/').next()?;
    SCRIPTS.iter().find_map(|ending| name.strip_suffix(ending))
}

/// The files that a change can make faulty without a touch: the ones that import a changed file, and
/// the pages below a changed layout. Only a package that the change touches has them.
pub(crate) fn near(root: &Path, listed: &BTreeSet<String>, changes: &[Change]) -> BTreeSet<String> {
    let packages = packages(root, listed.iter());
    let changed: BTreeSet<&str> = changes.iter().map(|one| one.path.as_str()).collect();
    let touched: BTreeSet<&String> = changes
        .iter()
        .filter(|change| script_name(&change.path).is_some())
        .filter_map(|change| judged_by(&packages, change))
        .collect();
    let is_inside = |file: &String| {
        !has_modules_folder(file)
            && graph::owner(packages.iter(), file).is_some_and(|package| touched.contains(package))
    };
    let files: BTreeSet<String> = listed
        .iter()
        .filter(|file| is_inside(file))
        .cloned()
        .collect();
    if files.is_empty() {
        return files;
    }
    let layouts: Vec<&str> = changed
        .iter()
        .filter(|file| script_name(file) == Some("layout"))
        .map(|file| file.rsplit_once('/').map_or("", |(folder, _)| folder))
        .collect();
    let is_below = |file: &str| {
        script_name(file) == Some("page")
            && layouts
                .iter()
                .any(|folder| above(file).any(|one| one == *folder))
    };
    let mut importers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (from, to) in graph::script_imports_of(root, &files, &changed) {
        importers.entry(to).or_default().insert(from);
    }
    let few = importers
        .into_values()
        .filter(|all| all.len() <= MOST_IMPORTERS);
    let near = few
        .flatten()
        .chain(files.iter().filter(|file| is_below(file)).cloned());
    near.filter(|file| !changed.contains(file.as_str()) && is_linted(file))
        .collect()
}

/// React Doctor changes the comments of other linters in the files that it reads, and puts them back at
/// its end. So it reads a copy, and a run that is stopped leaves the project as it was.
fn copy(
    root: &Path,
    to: &Path,
    files: &BTreeSet<String>,
    packages: &BTreeSet<String>,
) -> Result<(), CheckError> {
    // React Doctor looks for settings above a package up to the folder of a repository.
    for folder in [".git/objects", ".git/refs"] {
        fs::create_dir_all(to.join(folder)).map_err(io)?;
    }
    fs::write(to.join(".git/HEAD"), "ref: refs/heads/main\n").map_err(io)?;
    let mut made = BTreeSet::new();
    for file in files.iter().filter(|file| !has_modules_folder(file)) {
        let (from, target) = (root.join(file), to.join(file));
        // A file that is listed can be gone from the disk.
        let Ok(kind) = fs::symlink_metadata(&from) else {
            continue;
        };
        if let Some(folder) = target.parent()
            && made.insert(folder.to_owned())
        {
            fs::create_dir_all(folder).map_err(io)?;
        }
        if kind.is_symlink() {
            symlink(fs::read_link(&from).map_err(io)?, &target).map_err(io)?;
        } else if kind.is_file() && (is_linted(file) || kind.len() <= COPIED_BYTES) {
            fs::copy(&from, &target).map_err(io)?;
        } else if kind.is_file() {
            symlink(&from, &target).map_err(io)?;
        }
    }
    for package in packages.iter().flat_map(|package| above(package)) {
        let modules = graph::join(package, "node_modules");
        if to.join(package).is_dir() {
            crate::dead_code::link_modules(&root.join(&modules), &to.join(&modules))?;
        }
    }
    Ok(())
}

fn above(package: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(package), |folder| {
        (!folder.is_empty()).then(|| folder.rsplit_once('/').map_or("", |(above, _)| above))
    })
}

/// The settings that a `package.json` holds.
fn manifest_settings(text: Option<Vec<u8>>) -> Option<serde_json::Value> {
    let manifest: serde_json::Value = serde_json::from_slice(&text?).ok()?;
    manifest.get("reactDoctor").cloned()
}

/// The settings files that the change also changes.
pub(crate) fn changed_settings(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Vec<String>, CheckError> {
    let mut changed = Vec::new();
    for Change { path, .. } in changes {
        if has_modules_folder(path) {
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        let is_changed = SETTINGS.contains(&name)
            || name == MANIFEST
                && manifest_settings(git::read_project_file(root, path))
                    != manifest_settings(git::file_at(root, base, path)?);
        if is_changed {
            changed.push(path.clone());
        }
    }
    Ok(changed)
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

/// The findings that the changed files can have, each package in its own runs. `left` gets what is too large
/// for the search for copied markup, and `compiled` keeps the compiled tool for the next run.
pub(crate) fn marked(
    (bun, program, compiled): (&Path, &Path, Option<&Path>),
    root: &Path,
    (changes, near): (&[Change], &BTreeSet<String>),
    files: &BTreeSet<String>,
    (generated, left): (&BTreeSet<String>, &mut Vec<String>),
    output: impl Fn(Command) -> std::io::Result<Output> + Sync,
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
    let copied = TempFolder::create("hard-eng-react-copy")?;
    let mut is_copied = false;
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
        let near = near.iter().map(String::as_str);
        let near = near.filter(|file| graph::owner(packages.iter(), file) == Some(package));
        let linted: BTreeSet<String> = changed
            .iter()
            .copied()
            .chain(near)
            .filter(|file| is_linted(file))
            .filter(|file| files.contains(*file) && git::is_project_file(root, file))
            .map(inside)
            .collect();
        let has_new_packages = changed
            .iter()
            .any(|file| file.rsplit('/').next() == Some(MANIFEST));
        let mut due = Vec::new();
        for scan in [Scan::Lint, Scan::Security] {
            if scan == Scan::Lint && linted.is_empty() {
                continue;
            }
            let place = match scan {
                Scan::Lint => copied.path(),
                Scan::Security => root,
            };
            if scan == Scan::Lint && !is_copied {
                copy(root, place, files, &packages)?;
                is_copied = true;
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
                Scan::Security => {
                    args.extend(["--no-lint", "--no-dead-code", "--scope", "full"].map(Into::into));
                }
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
            let mut command = crate::packages::tool(bun, &place.join(package), &args);
            // One worker lints as fast here, with the threads of the machine, and takes half the memory.
            command
                .env("HOME", own.path())
                .env("TMPDIR", own.path())
                .env("REACT_DOCTOR_PARALLEL", "1");
            // Both hold the compiled form of the tool's own files, named by their content.
            if let Some(folder) = compiled {
                command
                    .env("BUN_RUNTIME_TRANSPILER_CACHE_PATH", folder.join("bun"))
                    .env("HARD_ENG_KEPT_MODULES", folder.join("node"));
            }
            due.push((scan, report, command, own));
        }
        // Each scan has one thread and folders of its own, so both run at once.
        let run = |(scan, report, command, own)| {
            let done = output(command);
            (scan, report, done, own)
        };
        let ended: Vec<_> = std::thread::scope(|scope| {
            let started: Vec<_> = due
                .into_iter()
                .map(|one| {
                    scope.spawn({
                        let run = &run;
                        move || run(one)
                    })
                })
                .collect();
            started.into_iter().map(|one| one.join()).collect()
        });
        for one in ended {
            let stopped = |_| CheckError(format!("a scan of {TOOL} stopped"));
            let (scan, report, done, _own) = one.map_err(stopped)?;
            let done = done.map_err(io)?;
            let found = match read(&report, &done, (scan, &linted)) {
                Ok((found, large)) => {
                    let shown = |why: String| format!("{} ({why})", graph::shown(package));
                    left.extend(large.into_iter().map(shown));
                    found
                }
                Err(why) => return Ok(Err(why)),
            };
            for one in found.into_iter().flat_map(|one| each_copy(one, &linted)) {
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

/// React Doctor names the first copy of a markup and tells the other ones beside it. Each copy in a file that
/// was asked for counts for itself, so a new one is new beside an old one, and one that goes makes no other new.
fn each_copy(mut one: Finding, asked: &BTreeSet<String>) -> Vec<Finding> {
    let related = std::mem::take(&mut one.related_locations);
    if one.rule != COPY_RULE {
        return vec![one];
    }
    let about = one.message.split(COPY_PLACE).next().unwrap_or_default();
    let others = related
        .into_iter()
        .filter(|other| asked.contains(&other.file_path));
    let others: Vec<Finding> = others
        .map(|other| {
            let place = other.message.split_once(" at ").map(|(_, place)| place);
            Finding {
                file_path: other.file_path,
                plugin: one.plugin.clone(),
                rule: one.rule.clone(),
                message: format!("{about}{COPY_PLACE}{}", place.unwrap_or(&other.message)),
                line: other.line,
                related_locations: Vec::new(),
            }
        })
        .collect();
    std::iter::once(one).chain(others).collect()
}

/// The part of the words that the same fault has on another day. The score of a package can move, so only its name counts.
fn stays(finding: &Finding) -> String {
    if finding.plugin == SCORES {
        let name = finding.message.split('`').nth(1);
        return name.unwrap_or(&finding.message).to_owned();
    }
    if finding.rule == COPY_RULE {
        // The copies of one file are counted by the element that they start with. A new name of the component,
        // one more element around it and the number of the other copies make no copy new.
        let element = finding.message.rsplit(" > ").next();
        return element.unwrap_or_default().trim_end_matches('.').to_owned();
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
) -> Result<(Vec<Finding>, Vec<String>), String> {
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
    let mut large = Vec::new();
    for one in &report.projects {
        for name in &one.skipped_checks {
            let why = one.skipped_check_reasons.get(name);
            let why = why.and_then(|why| why.strip_prefix(TOO_LARGE));
            match why {
                Some(why) if name == COPIES => large.push(why.trim_end_matches('.').to_owned()),
                _ => return Err(format!("{TOOL} left out its check {name}")),
            }
        }
    }
    if report.projects.is_empty() {
        return Err(format!("{TOOL} judged no package"));
    }
    if scan == Scan::Lint {
        let is_judged = |file: &&String| {
            let mut projects = report.projects.iter();
            projects.any(|one| {
                // Any other reason, such as a part of the lint that failed, leaves the file without proof.
                let is_whole = one.complete || one.skipped_check_reasons.keys().eq([COPIES]);
                is_whole && one.analyzed_files.contains(*file)
            })
        };
        if let Some(file) = linted.iter().find(|file| !is_judged(file)) {
            return Err(format!("{TOOL} did not judge {file}"));
        }
    }
    Ok((report.diagnostics, large))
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
            related_locations: Vec::new(),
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
