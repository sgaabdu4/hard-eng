use super::packages::{Packages, there};
use crate::git;
use crate::report::Outcome;
use crate::work::{CheckError, Job, describe};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Dart names only some endings as generated. For the rest it says that the file is not there.
const LOST: [&str; 2] = ["uri_has_not_been_generated", "uri_does_not_exist"];

/// The missing file that each finding of the report names, by the place of the finding in the list.
fn lost(root: &Path, top: &Path, report: &[u8]) -> Option<BTreeMap<usize, PathBuf>> {
    let report: serde_json::Value = serde_json::from_slice(report).ok()?;
    let packages = Packages::read(root, top).ok();
    let mut found = BTreeMap::new();
    for (at, item) in report["diagnostics"].as_array()?.iter().enumerate() {
        if !LOST.iter().any(|code| item["code"] == *code) {
            continue;
        }
        let place = &item["location"];
        let target = place["file"].as_str().and_then(|file| {
            let file = Path::new(file);
            let edge = |name: &str| place["range"][name]["offset"].as_u64()?.try_into().ok();
            let (start, end): (usize, usize) = (edge("start")?, edge("end")?);
            let text: Vec<u16> = fs::read_to_string(file).ok()?.encode_utf16().collect();
            let word = String::from_utf16(text.get(start..end)?).ok()?;
            let uri = crate::graph::literal(&word)?;
            match &packages {
                Some(packages) => packages.resolve(file, uri),
                None => (!uri.contains([':', '/'])).then(|| file.with_file_name(uri)),
            }
        });
        if let Some(target) = target.filter(|path| {
            let stem = path.file_stem().map(Path::new);
            path.starts_with(top)
                && path.extension().is_some_and(|end| end == "dart")
                && stem.is_some_and(|stem| stem.extension().is_some())
                && !there(path)
        }) {
            found.insert(at, target);
        }
    }
    Some(found)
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

/// One line for the lost files that Git ignores, in place of all that follows from them.
pub(super) fn lines(root: &Path, job: &Job) -> Result<Vec<String>, CheckError> {
    let all = describe(job);
    let Outcome::Findings { count, locations } = &job.outcome else {
        return Ok(all);
    };
    let top = git::repository(root)?;
    let report = fs::read(&job.evidence).map_err(crate::work::io)?;
    let lost = lost(root, &top, &report).unwrap_or_default();
    let targets: BTreeSet<&PathBuf> = lost.values().collect();
    let ignored = git_ignored(&top, &targets);
    let Some(first) = ignored.first() else {
        return Ok(all);
    };
    let shown = |path: &Path| match path.strip_prefix(&top) {
        Ok(rest) if rest.as_os_str().is_empty() => "the root folder".to_owned(),
        Ok(rest) => git::shown(rest),
        Err(_) => git::shown(path),
    };
    let folder = first
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(&top))
        .find(|dir| there(&dir.join("pubspec.yaml")))
        .unwrap_or(root);
    let manifest = folder.join("pubspec.yaml");
    let step = if names(&manifest, "build_runner") {
        format!(
            "Run `dart run build_runner build` in {}, then check again.",
            shown(folder)
        )
    } else {
        format!(
            "{} names no build_runner, so run the generator that the project uses, then check again.",
            shown(&manifest)
        )
    };
    let word = if ignored.len() == 1 {
        "generated file that Git ignores is"
    } else {
        "generated files that Git ignores are"
    };
    let mut lines = vec![format!(
        "{}: {} {word} missing, the first is {}. {step} {count} findings are not listed until then, see {}",
        job.name,
        ignored.len(),
        shown(first),
        git::shown(&job.evidence)
    )];
    let kept = lost
        .iter()
        .filter(|(_, target)| !ignored.contains(*target))
        .filter_map(|(at, _)| locations.get(*at));
    let kept = Outcome::Findings {
        count: 0,
        locations: kept.cloned().collect(),
    };
    lines.extend(describe(&Job {
        name: job.name,
        inputs: String::new(),
        evidence: job.evidence.clone(),
        outcome: kept,
        skipped: false,
    }));
    Ok(lines)
}
