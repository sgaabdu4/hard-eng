use super::packages::{Packages, there};
use super::translations::SLANG;
use crate::git;
use crate::report::Outcome;
use crate::work::{CheckError, Job, describe};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Dart names only some endings as generated. For the rest it says that the file is not there.
const LOST: [&str; 2] = ["uri_has_not_been_generated", "uri_does_not_exist"];

/// Dart says with these that it knows no such name, beside each code that starts with `undefined_`.
const UNKNOWN_NAME: [&str; 7] = [
    "cast_to_non_type",
    "creation_with_non_type",
    "non_type_as_type_argument",
    "non_type_in_catch_clause",
    "redirect_to_non_class",
    "type_test_with_non_type",
    "type_test_with_undefined_name",
];

struct Sources<'a> {
    top: &'a Path,
    packages: Option<Packages>,
}

impl Sources<'_> {
    fn resolve(&self, file: &Path, uri: &str) -> Option<PathBuf> {
        let found = match &self.packages {
            Some(packages) => packages.of(file).resolve(file, uri),
            None => (!uri.contains([':', '/'])).then(|| file.with_file_name(uri)),
        };
        found.filter(|path| path.starts_with(self.top))
    }

    /// The missing file that a finding is about.
    fn lost(&self, item: &Value) -> Option<PathBuf> {
        if !LOST.iter().any(|code| item["code"] == *code) {
            return None;
        }
        let place = &item["location"];
        let file = Path::new(place["file"].as_str()?);
        let edge = |name: &str| place["range"][name]["offset"].as_u64()?.try_into().ok();
        let (start, end): (usize, usize) = (edge("start")?, edge("end")?);
        let text: Vec<u16> = fs::read_to_string(file).ok()?.encode_utf16().collect();
        let word = String::from_utf16(text.get(start..end)?).ok()?;
        self.resolve(file, crate::graph::literal(&word)?)
            .filter(|path| path.extension().is_some_and(|end| end == "dart") && !there(path))
    }

    /// The files that read one of `goals`, by any number of steps. Only these can miss a name because of it.
    fn readers(&self, files: BTreeSet<PathBuf>, goals: BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
        let mut readers: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        let mut seen = files.clone();
        let mut pending: Vec<PathBuf> = files.into_iter().collect();
        while let Some(file) = pending.pop() {
            let source = fs::read_to_string(&file).unwrap_or_default();
            let uris =
                crate::graph::dart_head(&source).or_else(|| crate::graph::dart_uris(&source));
            for uri in uris.unwrap_or_default() {
                let Some(target) = self.resolve(&file, &uri) else {
                    continue;
                };
                if seen.insert(target.clone()) {
                    pending.push(target.clone());
                }
                readers.entry(target).or_default().push(file.clone());
            }
        }
        let mut found = goals.clone();
        let mut pending: Vec<PathBuf> = goals.into_iter().collect();
        while let Some(file) = pending.pop() {
            for reader in readers.remove(&file).unwrap_or_default() {
                if found.insert(reader.clone()) {
                    pending.push(reader);
                }
            }
        }
        found
    }
}

fn file(item: &Value) -> Option<PathBuf> {
    item["location"]["file"].as_str().map(PathBuf::from)
}

fn is_unknown_name(item: &Value) -> bool {
    item["code"]
        .as_str()
        .is_some_and(|code| code.starts_with("undefined_") || UNKNOWN_NAME.contains(&code))
}

pub(super) fn names(manifest: &Path, package: &str) -> bool {
    let settings: Option<yaml_serde::Value> = fs::read(manifest)
        .ok()
        .and_then(|bytes| yaml_serde::from_slice(&bytes).ok());
    settings.is_some_and(|settings| {
        ["dependencies", "dev_dependencies"].iter().any(|part| {
            settings
                .get(part)
                .is_some_and(|part| part.get(package).is_some())
        })
    })
}

fn package<'a>(root: &'a Path, top: &Path, file: &'a Path) -> &'a Path {
    file.ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(top))
        .find(|dir| there(&dir.join("pubspec.yaml")))
        .unwrap_or(root)
}

/// The files that an ignore file of the project hides, in the order of their paths.
fn git_ignored(top: &Path, files: &BTreeSet<&PathBuf>) -> Vec<PathBuf> {
    let asked: Vec<(String, bool)> = files
        .iter()
        .filter_map(|file| file.strip_prefix(top).ok()?.to_str())
        .map(|file| (file.to_owned(), false))
        .collect();
    let hidden = git::ignored(top, &asked);
    let files = asked.into_iter().map(|(file, _)| file);
    files
        .filter(|file| hidden.contains(file))
        .map(|file| top.join(file))
        .collect()
}

fn steps(root: &Path, top: &Path, missing: &[PathBuf], shown: impl Fn(&Path) -> String) -> String {
    let folders: BTreeSet<&Path> = missing
        .iter()
        .map(|file| package(root, top, file))
        .collect();
    let (ready, other): (Vec<&Path>, Vec<&Path>) = folders
        .iter()
        .copied()
        .partition(|dir| names(&dir.join("pubspec.yaml"), "build_runner"));
    let mut steps = Vec::new();
    let writes = |dir: &&&Path| names(&dir.join("pubspec.yaml"), SLANG);
    let words: Vec<String> = folders
        .iter()
        .filter(writes)
        .map(|dir| shown(dir))
        .collect();
    if !words.is_empty() {
        steps.push(format!("Run `dart run slang` in {}.", words.join(", ")));
    }
    if !ready.is_empty() {
        let ready: Vec<String> = ready.into_iter().map(&shown).collect();
        steps.push(format!(
            "Run `dart run build_runner build` in {}.",
            ready.join(", ")
        ));
    }
    if !other.is_empty() {
        let other: Vec<String> = other
            .iter()
            .map(|dir| shown(&dir.join("pubspec.yaml")))
            .collect();
        steps.push(format!(
            "No build_runner in {}: run the generator that the project uses.",
            other.join(", ")
        ));
    }
    steps.join(" ")
}

/// FlutterFire writes a file of this name, and no part of the name says that a tool wrote it.
const FIREBASE: &str = "firebase_options.dart";

/// One line for the lost generated files that Git ignores, in place of the findings that follow from them.
pub(super) fn lines(project: &Path, root: &Path, job: &Job) -> Result<Vec<String>, CheckError> {
    let all = describe(job);
    let Outcome::Findings { count, locations } = &job.outcome else {
        return Ok(all);
    };
    let top = git::repository(root)?;
    let report = fs::read(&job.evidence).map_err(crate::work::io)?;
    let report: Value = serde_json::from_slice(&report).unwrap_or_default();
    let items = report["diagnostics"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let sources = Sources {
        top: &top,
        packages: Packages::read(root, &top).ok(),
    };
    let mut lost: BTreeMap<usize, PathBuf> = items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| Some((at, sources.lost(item)?)))
        .collect();
    let ignored = git_ignored(&top, &lost.values().collect());
    let (missing, unsure): (Vec<PathBuf>, Vec<PathBuf>) = ignored
        .into_iter()
        .partition(|path| crate::rules::has_generated_name(&git::shown(path)));
    let shown = |path: &Path| match path.strip_prefix(&top) {
        Ok(rest) if rest.as_os_str().is_empty() => "the root folder".to_owned(),
        Ok(rest) => git::shown(rest),
        Err(_) => git::shown(path),
    };
    let cause = |file: &Path| {
        lost.iter()
            .find(|(_, target)| *target == file)
            .and_then(|(at, _)| locations.get(*at))
            .map(|place| {
                let line = place.line.unwrap_or(1);
                format!(", named by {}:{line}", shown(&project.join(&place.file)))
            })
            .unwrap_or_default()
    };
    let mut lines: Vec<String> = unsure
        .iter()
        .map(|file| {
            let step = if file.file_name().is_some_and(|name| name == FIREBASE) {
                let folder = shown(package(root, &top, file));
                format!("Keep the file in Git, because it holds no secret, or run `flutterfire configure` in {folder} or the step")
            } else {
                "Run the step".to_owned()
            };
            format!(
                "{}: {} is missing and Git ignores it{}. {step} of the project that writes this file. Then check again.",
                job.name,
                shown(file),
                cause(file)
            )
        })
        .collect();
    let Some(first) = missing.first() else {
        lines.extend(all);
        return Ok(lines);
    };
    let cause = cause(first);
    lost.retain(|_, target| missing.contains(target));
    let at = |at: &usize| items.get(*at).and_then(file);
    let unknown = items.iter().filter(|item| is_unknown_name(item));
    let readers = sources.readers(
        unknown.filter_map(file).collect(),
        lost.keys().filter_map(at).collect(),
    );
    let follows = |at: usize| {
        lost.contains_key(&at)
            || items.get(at).is_some_and(|item| {
                is_unknown_name(item) && file(item).is_some_and(|file| readers.contains(&file))
            })
    };
    let kept: Vec<_> = locations
        .iter()
        .enumerate()
        .filter(|(at, _)| !follows(*at))
        .map(|(_, place)| place.clone())
        .collect();
    let files = match missing.len() {
        1 => "1 generated file that Git ignores is".to_owned(),
        n => format!("{n} generated files that Git ignores are"),
    };
    let left_out = match count - kept.len() {
        1 => "1 finding that follows from this is".to_owned(),
        n => format!("{n} findings that follow from this are"),
    };
    lines.push(format!(
        "{}: {files} missing, the first is {}{cause}. {} Then check again, or remove the reference. {left_out} not listed, see {}",
        job.name,
        shown(first),
        steps(root, &top, &missing, shown),
        git::shown(&job.evidence)
    ));
    lines.extend(describe(&Job {
        name: job.name,
        inputs: String::new(),
        evidence: job.evidence.clone(),
        outcome: Outcome::Findings {
            count: kept.len(),
            locations: kept,
        },
        skipped: false,
    }));
    Ok(lines)
}
