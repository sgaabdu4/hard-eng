use super::packages::{Packages, there};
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

    /// The missing generated file that a finding is about.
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
            .filter(|path| {
                path.extension().is_some_and(|end| end == "dart")
                    && crate::rules::has_generated_name(&git::shown(path))
                    && !there(path)
            })
    }

    /// The files that read one of `goals`, by any number of steps. Only these can miss a name because of it.
    fn readers(&self, files: BTreeSet<PathBuf>, goals: BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
        let mut readers: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        let mut seen = files.clone();
        let mut pending: Vec<PathBuf> = files.into_iter().collect();
        while let Some(file) = pending.pop() {
            let source = fs::read_to_string(&file).unwrap_or_default();
            for uri in crate::graph::dart_uris(&source).unwrap_or_default() {
                let Some(target) = self.resolve(&file, uri) else {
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

fn names(manifest: &Path, package: &str) -> bool {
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
        .map(|file| {
            file.ancestors()
                .skip(1)
                .take_while(|dir| dir.starts_with(top))
                .find(|dir| there(&dir.join("pubspec.yaml")))
                .unwrap_or(root)
        })
        .collect();
    let (ready, other): (Vec<&Path>, Vec<&Path>) = folders
        .into_iter()
        .partition(|dir| names(&dir.join("pubspec.yaml"), "build_runner"));
    let mut steps = Vec::new();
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

/// One line for the lost generated files that Git ignores, in place of the findings that follow from them.
pub(super) fn lines(root: &Path, job: &Job) -> Result<Vec<String>, CheckError> {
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
    let missing = git_ignored(&top, &lost.values().collect());
    lost.retain(|_, target| missing.contains(target));
    let Some(first) = missing.first() else {
        return Ok(all);
    };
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
    let shown = |path: &Path| match path.strip_prefix(&top) {
        Ok(rest) if rest.as_os_str().is_empty() => "the root folder".to_owned(),
        Ok(rest) => git::shown(rest),
        Err(_) => git::shown(path),
    };
    let cause = lost
        .iter()
        .find(|(_, target)| *target == first)
        .and_then(|(at, _)| locations.get(*at))
        .map(|place| {
            let line = place.line.unwrap_or(1);
            format!(", named by {}:{line}", shown(&root.join(&place.file)))
        })
        .unwrap_or_default();
    let files = match missing.len() {
        1 => "1 generated file that Git ignores is".to_owned(),
        n => format!("{n} generated files that Git ignores are"),
    };
    let left_out = match count - kept.len() {
        1 => "1 finding that follows from this is".to_owned(),
        n => format!("{n} findings that follow from this are"),
    };
    let mut lines = vec![format!(
        "{}: {files} missing, the first is {}{cause}. {} Then check again, or remove the reference. {left_out} not listed, see {}",
        job.name,
        shown(first),
        steps(root, &top, &missing, shown),
        git::shown(&job.evidence)
    )];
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
